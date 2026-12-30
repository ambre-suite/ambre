//! The commands that name a position, read on the lines their author saw
//! (`TRAME-UI-282`, `TRAME-UI-283`). The match is exhaustive: a new command
//! does not build until it says which lines it names.

use super::layouts::{Held, Named};
use super::order::OrderNow;
use crate::logic::{TrameOutcome, TrameState};
use crate::message::{
    Filled, FloatingWrite, PivotPlace, PivotWrite, ProtectionWrite, TidyAsk, TrameCommand,
    TrameEvent, ViewCriterion,
};
use ambre_bus::{CellPos, CellRect, Col, Row};
use ambre_core::id::{Id, Sheet};
use ambre_core::index::{Len, Pos};

/// The lines of an earlier order, read on the document of now.
struct Then<'a> {
    /// `None` when nobody can tell the lines any more.
    order: Option<OrderNow<'a>>,
    sheet: &'a Id<Sheet>,
    held: Held,
}

impl Then<'_> {
    fn row(&self, row: &mut Pos<Row>) -> Option<()> {
        *row = self.order.as_ref()?.rows.line(*row)?;
        Some(())
    }

    fn col(&self, col: &mut Pos<Col>) -> Option<()> {
        *col = self.order.as_ref()?.cols.line(*col)?;
        Some(())
    }

    fn cell(&self, at: &mut CellPos) -> Option<()> {
        self.row(&mut at.row)?;
        self.col(&mut at.col)
    }

    fn rect(&self, rect: &mut CellRect) -> Option<()> {
        *rect = self.order.as_ref()?.rect(*rect)?;
        Some(())
    }

    /// The rectangle of `rows` by `cols` cells from `(row, col)` on, which a
    /// paste covers. Its corner takes the place of the lines of now.
    fn block(
        &self,
        row: &mut Pos<Row>,
        col: &mut Pos<Col>,
        (rows, cols): (Len<Row>, Len<Col>),
    ) -> Option<()> {
        let first = CellPos::new(*row, *col);
        let end = CellPos::new(
            (*row + rows).prev().unwrap_or(*row).max(*row),
            (*col + cols).prev().unwrap_or(*col).max(*col),
        );
        let mut rect = CellRect::spanning(first, end);
        self.rect(&mut rect)?;
        (*row, *col) = (rect.top_left.row, rect.top_left.col);
        Some(())
    }

    /// The selection the command acts on still covers the lines it covered.
    fn selection(&self) -> Option<()> {
        (self.held == Held::Whole).then_some(())
    }

    fn criterion(&self, criterion: &mut ViewCriterion) -> Option<()> {
        self.col(&mut criterion.col)
    }

    /// Whether `sheet` is the one the orders are of. A command on another
    /// sheet names no line the view shows.
    fn here(&self, sheet: &Id<Sheet>) -> bool {
        sheet == self.sheet
    }

    /// Put the positions of `cmd` on the lines of now. `None` when one of its
    /// lines is gone, or when a rectangle is no longer one unbroken run.
    fn place(&self, cmd: &mut TrameCommand) -> Option<()> {
        use TrameCommand as C;
        match cmd {
            C::SetCellsBatch { cells } => cells.iter_mut().try_for_each(|(at, _)| self.cell(at)),
            C::FillCellEdit {
                cells: Filled::These(cells),
                ..
            } => cells.iter_mut().try_for_each(|at| self.cell(at)),
            C::FillCellEdit {
                cells: Filled::Selection,
                ..
            } => self.selection(),
            C::MoveRow { from, to } => {
                let way = (*from).cmp(to);
                self.row(from)?;
                self.row(to)?;
                // The line lands beside `to`, on the side it comes from.
                ((*from).cmp(to) == way).then_some(())
            }
            C::MoveColumn { from, to } => {
                let way = (*from).cmp(to);
                self.col(from)?;
                self.col(to)?;
                ((*from).cmp(to) == way).then_some(())
            }
            C::ResizeCol { sheet_id, col, .. } if self.here(sheet_id) => self.col(col),
            C::ResizeRow { sheet_id, row, .. } | C::FitRow { sheet_id, row }
                if self.here(sheet_id) =>
            {
                self.row(row)
            }
            C::PasteRange {
                target_row,
                target_col,
                payload,
            } => self.block(target_row, target_col, (payload.rows, payload.cols)),
            C::PastePart {
                part,
                target,
                payload,
            } => {
                let extent = match part {
                    ambre_core::CellsPart::Turned => {
                        crate::message::turned_extent(payload.rows, payload.cols)
                    }
                    _ => (payload.rows, payload.cols),
                };
                self.block(&mut target.row, &mut target.col, extent)
            }
            // The Logic thread holds the source by its lines, so the target
            // alone is a position.
            C::PasteCut {
                target, payload, ..
            } => self.block(
                &mut target.row,
                &mut target.col,
                (payload.rows, payload.cols),
            ),
            C::FillRange {
                sheet_id,
                src,
                dest,
                ..
            } if self.here(sheet_id) => {
                self.rect(src)?;
                self.rect(dest)
            }
            C::AddCondFormat {
                sheet_id, range, ..
            }
            | C::UpdateCondFormat {
                sheet_id, range, ..
            }
            | C::RemoveValidation { sheet_id, range }
            | C::Protection(
                ProtectionWrite::Add {
                    sheet_id, range, ..
                }
                | ProtectionWrite::Update {
                    sheet_id, range, ..
                },
            ) if self.here(sheet_id) => self.rect(range),
            C::Floating { sheet_id, write } if self.here(sheet_id) => match write {
                FloatingWrite::AddChart { range, place } => {
                    self.rect(range)?;
                    self.cell(&mut place.cell)
                }
                FloatingWrite::AddPictures { at, .. } | FloatingWrite::PastePicture { at, .. } => {
                    self.cell(&mut at.cell)
                }
                FloatingWrite::Place { place, .. } => self.cell(&mut place.cell),
                FloatingWrite::Paste { at, .. } => self.cell(at),
                FloatingWrite::Source { source, .. } => self.rect(&mut source.range),
                // The rest names the object and its series by their ids.
                _ => Some(()),
            },
            C::Pivot { write } => {
                if let PivotWrite::Make { source, .. } | PivotWrite::Source { source, .. } = write
                    && self.here(&source.sheet)
                {
                    self.rect(&mut source.range)?;
                }
                if let PivotWrite::Make {
                    place: PivotPlace::At(sheet, at),
                    ..
                } = write
                    && self.here(sheet)
                {
                    self.cell(at)?;
                }
                Some(())
            }
            C::TryTidy(
                TidyAsk::Duplicates {
                    range: Some(range), ..
                }
                | TidyAsk::Split {
                    range: Some(range), ..
                },
            ) => self.rect(range),
            C::SaveFilterView {
                sheet_id,
                criterion: Some(criterion),
                ..
            }
            | C::OpenTemporaryView {
                sheet_id,
                criterion,
            } if self.here(sheet_id) => self.criterion(criterion),
            C::RequestColumnContent { col } => self.col(col),
            C::RequestContentEnd { from, .. } => self.cell(from),
            C::GoTo(crate::message::GoTo::Cells(rect)) => self.rect(rect),
            // They act on the selection the Logic thread tracks.
            C::ClearSelection
            | C::SetCellStyle { .. }
            | C::ToggleCellStyle { .. }
            | C::SetCellLink { .. }
            | C::InsertRowAbove
            | C::InsertRowBelow
            | C::InsertColLeft
            | C::InsertColRight
            | C::DeleteSelectedRows
            | C::DeleteSelectedCols
            | C::MergeSelection
            | C::MergeSelectionLines { .. }
            | C::SizeSelection { .. }
            | C::UnmergeActive
            | C::SortSelectionAsc
            | C::SortSelectionDesc
            | C::SortSheetAsc
            | C::SortSheetDesc
            | C::SortSelectionMulti { .. }
            | C::ApplyFilterToActiveColumn { .. }
            | C::ReplaceOne { .. }
            | C::Freeze(_)
            | C::WriteValidation { .. }
            | C::AddComment { .. }
            | C::CopyRange(_)
            | C::CutRange(_) => self.selection(),
            // The rest names no line of the sheet on screen, or reads alone
            // and is asked again with the selection.
            C::ScrollViewport { .. }
            | C::SetActiveCell { .. }
            | C::Shows { .. }
            | C::BeginCellEdit { .. }
            | C::CommitCellEdit { .. }
            | C::EndCellEdit { .. }
            | C::CommitEdit
            | C::ResizeCol { .. }
            | C::ResizeRow { .. }
            | C::FitRow { .. }
            | C::FillRange { .. }
            | C::ClearActiveFilter
            | C::AddCondFormat { .. }
            | C::UpdateCondFormat { .. }
            | C::MoveCondFormat { .. }
            | C::RemoveCondFormat { .. }
            | C::RemoveValidation { .. }
            | C::Protection(_)
            | C::Floating { .. }
            | C::InsertPictures(_)
            | C::CopyChart(..)
            | C::SaveFilterView { .. }
            | C::OpenTemporaryView { .. }
            | C::ActivateFilterView { .. }
            | C::LeaveFilterView { .. }
            | C::RenameFilterView { .. }
            | C::DeleteFilterView { .. }
            | C::RequestFilterViews { .. }
            | C::RequestActiveColumnValues
            | C::RequestSelectionStats
            | C::RequestSortRange
            // The answer it names is compared with the one of now.
            | C::Tidy { .. }
            | C::TryTidy(_)
            | C::RequestPivotSource
            | C::RequestPivotLabels { .. }
            | C::WantPictures(_)
            | C::RequestUsedRange
            | C::RequestDataRules { .. }
            | C::RequestCellList
            | C::FindNext { .. }
            | C::ReplaceAll { .. }
            | C::Undo
            | C::Redo
            | C::DefineName { .. }
            | C::RenameName { .. }
            | C::DeleteName { .. }
            | C::CountNameUses { .. }
            | C::TryPattern { .. }
            | C::GoTo(crate::message::GoTo::Name(_))
            | C::ActivateSheet { .. }
            | C::CreateSheet { .. }
            | C::RenameSheet { .. }
            | C::MoveSheet { .. }
            | C::DeleteSheet { .. }
            | C::SetSheetVisibility { .. }
            | C::SetDocumentLocale { .. }
            | C::SeedDocumentLocale { .. }
            | C::SetReaderLocale { .. }
            | C::SetLanguage { .. }
            | C::SetPageSetup { .. }
            | C::Interop(_)
            | C::ReplyComment { .. }
            | C::EditReply { .. }
            | C::SetCommentState { .. }
            | C::DeleteComment { .. } => Some(()),
        }
    }
}

impl TrameState {
    /// `cmd` with its positions on the lines its author saw, or the refusal
    /// that answers it. A refused command writes nothing (`TRAME-UI-283`).
    pub(in crate::logic) fn on_shown_lines(
        &mut self,
        mut cmd: TrameCommand,
    ) -> Result<TrameCommand, TrameOutcome> {
        let Some(shown) = self
            .shown_lines
            .as_ref()
            .filter(|s| s.shown != s.current && s.sheet == self.active_sheet)
        else {
            return Ok(cmd);
        };
        let then = Then {
            order: match shown.named() {
                Named::Then(order) => Some(order.on(&self.index)),
                Named::Now | Named::Lost => None,
            },
            sheet: &self.active_sheet,
            held: shown.held,
        };
        match &mut cmd {
            // The session opens on no cell, and its commit gives the text back.
            TrameCommand::BeginCellEdit {
                session, row, col, ..
            } => {
                if then.row(row).and_then(|()| then.col(col)).is_none() {
                    let session = *session;
                    self.edit_anchor = None;
                    return Err(TrameOutcome::display_only(vec![
                        TrameEvent::EditTargetGone {
                            session,
                            text: None,
                        },
                    ]));
                }
                Ok(cmd)
            }
            // The text goes back to its author. A session of another sheet
            // reads its cells on the order that sheet had.
            TrameCommand::FillCellEdit { session, text, .. } => {
                let (session, text) = (*session, text.clone());
                if self.fills_another_sheet(session) || then.place(&mut cmd).is_some() {
                    return Ok(cmd);
                }
                Err(self.give_text_back(session, text))
            }
            _ => match then.place(&mut cmd) {
                Some(()) => Ok(cmd),
                None => Err(self.refuse(&cmd)),
            },
        }
    }
}

/// Whether what its author sent after `cmd` counts on it. An insert, a delete,
/// a move and a sort change which line each position names. What follows a
/// paste was meant for the cells it fills.
pub(super) const fn others_count_on(cmd: &TrameCommand) -> bool {
    use TrameCommand as C;
    matches!(
        cmd,
        C::InsertRowAbove
            | C::InsertRowBelow
            | C::InsertColLeft
            | C::InsertColRight
            | C::DeleteSelectedRows
            | C::DeleteSelectedCols
            | C::MoveRow { .. }
            | C::MoveColumn { .. }
            | C::SortSelectionAsc
            | C::SortSelectionDesc
            | C::SortSheetAsc
            | C::SortSheetDesc
            | C::SortSelectionMulti { .. }
            | C::PasteRange { .. }
            | C::PastePart { .. }
            | C::PasteCut { .. }
    )
}
