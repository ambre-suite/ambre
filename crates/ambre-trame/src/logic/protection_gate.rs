//! What a protection refuses (`trame-cell-editing`, section 3).
//!
//! A command that writes cell by cell leaves the closed cells and writes the
//! others: the gate of the validations judges each cell. A command that moves
//! or joins cells changes all of them or none, so [`TrameState::shut_out`]
//! refuses it whole before it runs.

use super::protections::Protected;
use super::repaint::Repaint;
use super::*;
use crate::message::TidyView;
use ambre_core::index::{Len, Pos, Span};
use ambre_core::{Cells, Count};

/// The cells a command changes together.
enum Together {
    /// Nothing a protection covers, or cells its own path judges one by one.
    EachAlone,
    Cells(CellRect),
    /// Whole rows, every cell of each.
    Rows(Span<Row>),
    Cols(Span<Col>),
    /// New rows between the row before this position and the row at it.
    RowsBefore(Pos<Row>),
    ColsBefore(Pos<Col>),
    /// The first row, taken from its place and put at the second.
    RowMoved(Pos<Row>, Pos<Row>),
    ColMoved(Pos<Col>, Pos<Col>),
    /// Every cell of a sheet.
    Sheet(Id<Sheet>),
}

impl TrameState {
    /// The answer to `cmd` when it would change a range closed to this user,
    /// and nothing is written (`TRAME-FEAT-048`).
    pub(super) fn shut_out(&self, cmd: &TrameCommand) -> Option<TrameOutcome> {
        let together = self.together(cmd);
        let closed = match &together {
            Together::EachAlone => return None,
            Together::Sheet(sheet) => self
                .sheet_lines()
                .of(sheet, None)
                .map_or_else(Vec::new, |index| self.closed_to_me(sheet, index)),
            _ => self.closed_to_me(&self.active_sheet, &self.index),
        };
        let by = closed.iter().find(|p| meets(&together, p.rect))?;
        // The view drew nothing ahead, or draws it back from the document.
        Some(TrameOutcome::display_only(vec![
            TrameEvent::DataReset,
            self.denied(by.rect.top_left, by, Count::ZERO),
        ]))
    }

    /// The cells `cmd` changes together. The match is exhaustive, so a new
    /// command does not build until someone says what it changes.
    fn together(&self, cmd: &TrameCommand) -> Together {
        use TrameCommand as C;
        match cmd {
            C::DeleteSelectedRows => Together::Rows(self.selection_bounds().rows()),
            C::DeleteSelectedCols => Together::Cols(self.selection_bounds().cols()),
            C::InsertRowAbove => Together::RowsBefore(self.lines_beside::<Row>().start),
            C::InsertRowBelow => Together::RowsBefore(self.lines_beside::<Row>().end),
            C::InsertColLeft => Together::ColsBefore(self.lines_beside::<Col>().start),
            C::InsertColRight => Together::ColsBefore(self.lines_beside::<Col>().end),
            C::MoveRow { from, to } => Together::RowMoved(*from, *to),
            C::MoveColumn { from, to } => Together::ColMoved(*from, *to),
            // A sort takes each row whole along.
            C::SortSelectionAsc | C::SortSelectionDesc | C::SortSelectionMulti { .. } => {
                Together::Rows(self.selection_bounds().rows())
            }
            C::SortSheetAsc | C::SortSheetDesc => self
                .index
                .used_range()
                .map_or(Together::EachAlone, |used| Together::Rows(used.rows())),
            C::MergeSelection | C::MergeSelectionLines { .. } => Together::Cells(self.selected_in_use()),
            C::UnmergeActive => Together::Cells(self.selection_bounds()),
            C::SetCellLink { .. } => {
                Together::Cells(CellRect::cell(self.merge_master(self.active)))
            }
            C::Tidy { seen } => match &**seen {
                TidyView::Duplicates(view) => {
                    view.closing().map_or(Together::EachAlone, Together::Cells)
                }
                // The split judges each cell, and refuses them all for one.
                TidyView::Split(_) => Together::EachAlone,
            },
            C::DeleteSheet { sheet_id } => Together::Sheet(sheet_id.clone()),
            // Each path judges its own cells, a cut both of its blocks.
            C::CommitCellEdit { .. }
            | C::FillCellEdit { .. }
            | C::SetCellsBatch { .. }
            | C::ClearSelection
            | C::SetCellStyle { .. }
            | C::ToggleCellStyle { .. }
            | C::PasteRange { .. }
            | C::PastePart { .. }
            | C::PasteCut { .. }
            | C::FillRange { .. }
            | C::ReplaceAll { .. }
            | C::ReplaceOne { .. }
            | C::Interop(_)
            // The write of a protection judges its author.
            | C::Protection(_)
            // A user takes back their own writes alone.
            | C::Undo
            | C::Redo
            // None of these changes what a cell holds or how it looks for
            // every reader.
            | C::ScrollViewport { .. }
            | C::Floating { .. }
            | C::InsertPictures(_)
            // It writes settings, and no cell.
            | C::Pivot { .. }
            | C::TryTidy(_)
            | C::RequestPivotSource
            | C::RequestPivotLabels { .. }
            | C::SetActiveCell { .. }
            | C::Shows { .. }
            | C::BeginCellEdit { .. }
            | C::EndCellEdit { .. }
            | C::CommitEdit
            | C::ResizeCol { .. }
            | C::ResizeRow { .. }
            | C::FitRow { .. }
            | C::SizeSelection { .. }
            | C::RequestActiveColumnValues
            | C::RequestSelectionStats
            | C::RequestSortRange
            | C::RequestUsedRange
            | C::RequestContentEnd { .. }
            | C::RequestColumnContent { .. }
            | C::WantPictures(_)
            | C::RequestDataRules { .. }
            | C::RequestCellList
            | C::RequestFilterViews { .. }
            | C::CopyRange(_)
            | C::CopyChart(..)
            | C::CutRange(_)
            | C::FindNext { .. }
            | C::ActivateSheet { .. }
            | C::CreateSheet { .. }
            | C::RenameSheet { .. }
            | C::MoveSheet { .. }
            | C::SetSheetVisibility { .. }
            | C::SetDocumentLocale { .. }
            | C::SeedDocumentLocale { .. }
            | C::SetReaderLocale { .. }
            | C::SetLanguage { .. }
            | C::SetPageSetup { .. }
            | C::Freeze(_)
            | C::DefineName { .. }
            | C::RenameName { .. }
            | C::DeleteName { .. }
            | C::CountNameUses { .. }
            | C::TryPattern { .. }
            | C::GoTo(_)
            | C::AddComment { .. }
            | C::ReplyComment { .. }
            | C::EditReply { .. }
            | C::SetCommentState { .. }
            | C::DeleteComment { .. }
            // A rule and a filter say how the cells read, and write none.
            | C::ApplyFilterToActiveColumn { .. }
            | C::ClearActiveFilter
            | C::SaveFilterView { .. }
            | C::ActivateFilterView { .. }
            | C::OpenTemporaryView { .. }
            | C::LeaveFilterView { .. }
            | C::RenameFilterView { .. }
            | C::DeleteFilterView { .. }
            | C::AddCondFormat { .. }
            | C::UpdateCondFormat { .. }
            | C::MoveCondFormat { .. }
            | C::RemoveCondFormat { .. }
            | C::WriteValidation { .. }
            | C::RemoveValidation { .. } => Together::EachAlone,
        }
    }

    /// The refusal `by` answers for the cell `at`, with the count of the cells
    /// the rest of the batch left.
    pub(super) fn denied(&self, at: CellPos, by: &Protected, left: Count<Cells>) -> TrameEvent {
        TrameEvent::ProtectionDenied {
            version: self.served_version,
            row: at.row,
            col: at.col,
            range: by.rect,
            left,
            author: self
                .members
                .iter()
                .find(|member| member.user_id == by.author)
                .map(|member| member.name.clone()),
            description: by.terms.description.clone(),
        }
    }

    /// The refusal of the one cell `at`, whose text the view drew at once: it
    /// is drawn back from the document.
    pub(super) fn deny_write(&self, at: CellPos, by: &Protected) -> TrameOutcome {
        let mut display: Vec<TrameEvent> = self
            .repaint_event(Repaint::Cells(None).with(at))
            .into_iter()
            .collect();
        display.push(self.denied(at, by, Count::ZERO));
        TrameOutcome::display_only(display)
    }
}

/// Whether `together` changes a cell of `rect`, or tears its lines apart.
fn meets(together: &Together, rect: CellRect) -> bool {
    match together {
        Together::EachAlone => false,
        Together::Sheet(_) => true,
        Together::Cells(cells) => cells.overlaps(rect),
        Together::Rows(rows) => crosses(*rows, rect.rows()),
        Together::Cols(cols) => crosses(*cols, rect.cols()),
        Together::RowsBefore(at) => splits(*at, rect.rows()),
        Together::ColsBefore(at) => splits(*at, rect.cols()),
        Together::RowMoved(from, to) => moves_through(*from, *to, rect.rows()),
        Together::ColMoved(from, to) => moves_through(*from, *to, rect.cols()),
    }
}

/// Whether the two runs of lines share one.
fn crosses<L: ambre_core::index::Axis>(a: Span<L>, b: Span<L>) -> bool {
    a.start < b.end && b.start < a.end
}

/// Whether a line put before `at` parts the lines of `held`.
fn splits<L: ambre_core::index::Axis>(at: Pos<L>, held: Span<L>) -> bool {
    held.start < at && at < held.end
}

/// Whether a line taken at `from` and put at `to` leaves `held` or parts it.
fn moves_through<L: ambre_core::index::Axis>(from: Pos<L>, to: Pos<L>, held: Span<L>) -> bool {
    // A line that goes down lands after the one that stood at `to`.
    let before = if to > from { to + Len::ONE } else { to };
    held.contains(from) || splits(before, held)
}
