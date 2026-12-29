//! What the page sends for each edit a test makes.
//!
//! A command acts on the selection or on an open edit session, so one edit is
//! two commands: the place, then the act. A test that sends both runs the path
//! the page runs. The module serves the tests, the benches and the fixtures.

use ambre_bus::{CellPos, CellRect, Col, Row, Token};
use ambre_core::Id;
use ambre_core::id::CondFormat;
use ambre_core::index::{Axis, Len, Pos};

use super::{TrameOutcome, TrameState};
use crate::message::{
    ClipboardPayload, FilterKind, HeaderRow, SelectionKind, SortKey, SortOrder, TrameCommand,
    ValidationKind, ValidationOnInvalid,
};

/// The commands of one edit, in their order.
#[derive(Clone, Debug)]
pub struct Gesture(Vec<TrameCommand>);

impl From<TrameCommand> for Gesture {
    fn from(command: TrameCommand) -> Self {
        Self(vec![command])
    }
}

impl From<Vec<TrameCommand>> for Gesture {
    fn from(commands: Vec<TrameCommand>) -> Self {
        Self(commands)
    }
}

impl From<Gesture> for Vec<TrameCommand> {
    fn from(gesture: Gesture) -> Self {
        gesture.0
    }
}

impl IntoIterator for Gesture {
    type Item = TrameCommand;
    type IntoIter = std::vec::IntoIter<TrameCommand>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

/// Select `rect`, its first corner active.
#[must_use]
pub const fn select(rect: CellRect) -> TrameCommand {
    TrameCommand::SetActiveCell {
        row: rect.top_left.row,
        col: rect.top_left.col,
        corner_row: rect.bottom_right.row,
        corner_col: rect.bottom_right.col,
        extra: Vec::new(),
        kind: SelectionKind::Cells,
    }
}

fn over(rect: CellRect, act: TrameCommand) -> Gesture {
    Gesture(vec![select(rect), act])
}

/// Write `text` in the cell at `row`, `col`, as one command and with no
/// editor open.
#[must_use]
pub fn write(row: Pos<Row>, col: Pos<Col>, text: impl Into<String>) -> TrameCommand {
    TrameCommand::SetCellsBatch {
        cells: vec![(CellPos::new(row, col), text.into())],
    }
}

/// Type `text` in the cell at `row`, `col`, and leave it.
#[must_use]
pub fn enter(row: Pos<Row>, col: Pos<Col>, text: impl Into<String>) -> Gesture {
    Gesture(vec![
        TrameCommand::BeginCellEdit {
            session: Token::FIRST,
            row,
            col,
            seen: None,
        },
        TrameCommand::CommitCellEdit {
            session: Token::FIRST,
            text: text.into(),
        },
    ])
}

/// A line of the grid a test inserts or deletes: a row or a column.
pub trait EditedLine: Axis {
    /// Insert one blank line at `at`.
    fn insert(at: Pos<Self>) -> Gesture;
    /// Delete the line at `at`.
    fn delete(at: Pos<Self>) -> Gesture;
}

impl EditedLine for Row {
    fn insert(at: Pos<Self>) -> Gesture {
        over(
            CellRect::cell(CellPos::new(at, Pos::ZERO)),
            TrameCommand::InsertRowAbove,
        )
    }

    fn delete(at: Pos<Self>) -> Gesture {
        over(
            CellRect::cell(CellPos::new(at, Pos::ZERO)),
            TrameCommand::DeleteSelectedRows,
        )
    }
}

impl EditedLine for Col {
    fn insert(at: Pos<Self>) -> Gesture {
        over(
            CellRect::cell(CellPos::new(Pos::ZERO, at)),
            TrameCommand::InsertColLeft,
        )
    }

    fn delete(at: Pos<Self>) -> Gesture {
        over(
            CellRect::cell(CellPos::new(Pos::ZERO, at)),
            TrameCommand::DeleteSelectedCols,
        )
    }
}

/// Insert one blank line at `at`.
#[must_use]
pub fn insert<L: EditedLine>(at: Pos<L>) -> Gesture {
    L::insert(at)
}

/// Delete the line at `at`.
#[must_use]
pub fn delete<L: EditedLine>(at: Pos<L>) -> Gesture {
    L::delete(at)
}

/// Merge the cells of `rect`.
#[must_use]
pub fn merge(rect: CellRect) -> Gesture {
    over(rect, TrameCommand::MergeSelection)
}

/// Split the merge over the cell at `row`, `col`.
#[must_use]
pub fn unmerge(row: Pos<Row>, col: Pos<Col>) -> Gesture {
    over(
        CellRect::cell(CellPos::new(row, col)),
        TrameCommand::UnmergeActive,
    )
}

/// Sort `rect` on its column `col`.
#[must_use]
pub fn sort(rect: CellRect, col: Len<Col>, order: SortOrder, header: HeaderRow) -> Gesture {
    sort_multi(rect, vec![SortKey { col, order }], header)
}

/// Sort `rect` on `sort_keys`.
#[must_use]
pub fn sort_multi(rect: CellRect, sort_keys: Vec<SortKey>, header: HeaderRow) -> Gesture {
    over(rect, TrameCommand::SortSelectionMulti { sort_keys, header })
}

/// Filter the sheet on screen by its column `col`.
#[must_use]
pub fn filter(col: Pos<Col>, kind: FilterKind) -> Gesture {
    over(
        CellRect::cell(CellPos::new(Pos::ZERO, col)),
        TrameCommand::ApplyFilterToActiveColumn { kind },
    )
}

/// Paste the plain `text` with its first field on `target`.
#[must_use]
pub fn paste_text(target: CellPos, text: &str) -> TrameCommand {
    TrameCommand::PasteRange {
        target_row: target.row,
        target_col: target.col,
        payload: ClipboardPayload::of_text(target, text).unwrap_or_default(),
    }
}

impl TrameState {
    /// The rules of the sheet on screen that find numbers in their ranges, each
    /// asked as the next screen asks it (`TRAME-434`).
    #[must_use]
    pub fn read_spreads(&self) -> Vec<Id<CondFormat>> {
        self.cond_formats()
            .into_iter()
            .filter(|rule| self.spread_of(rule).is_some())
            .map(|rule| rule.id)
            .collect()
    }

    /// Run `gesture`, and answer what its act answered.
    pub fn act(&mut self, gesture: impl Into<Gesture>) -> TrameOutcome {
        gesture
            .into()
            .into_iter()
            .fold(TrameOutcome::display_only(Vec::new()), |_, command| {
                self.handle_command(command)
            })
    }

    /// Run [`enter`].
    pub fn enter_text(
        &mut self,
        row: Pos<Row>,
        col: Pos<Col>,
        text: impl Into<String>,
    ) -> TrameOutcome {
        self.act(enter(row, col, text))
    }

    /// Run [`insert`].
    pub fn insert_line<L: EditedLine>(&mut self, at: Pos<L>) -> TrameOutcome {
        self.act(insert(at))
    }

    /// Run [`delete`].
    pub fn delete_line<L: EditedLine>(&mut self, at: Pos<L>) -> TrameOutcome {
        self.act(delete(at))
    }

    /// Run [`merge`].
    pub fn merge_rect(&mut self, rect: CellRect) -> TrameOutcome {
        self.act(merge(rect))
    }

    /// Run [`unmerge`].
    pub fn unmerge_at(&mut self, row: Pos<Row>, col: Pos<Col>) -> TrameOutcome {
        self.act(unmerge(row, col))
    }

    /// Run [`sort`].
    pub fn sort_rect(
        &mut self,
        rect: CellRect,
        col: Len<Col>,
        order: SortOrder,
        header: HeaderRow,
    ) -> TrameOutcome {
        self.act(sort(rect, col, order, header))
    }

    /// Run [`sort_multi`].
    pub fn sort_rect_multi(
        &mut self,
        rect: CellRect,
        sort_keys: Vec<SortKey>,
        header: HeaderRow,
    ) -> TrameOutcome {
        self.act(sort_multi(rect, sort_keys, header))
    }

    /// Run [`filter`].
    pub fn filter_column(&mut self, col: Pos<Col>, kind: FilterKind) -> TrameOutcome {
        self.act(filter(col, kind))
    }

    /// Clear the filter of the sheet on screen.
    pub fn unfilter(&mut self) -> TrameOutcome {
        self.act(TrameCommand::ClearActiveFilter)
    }

    /// Run [`paste_text`] on the active cell.
    pub fn paste_plain(&mut self, text: impl AsRef<str>) -> TrameOutcome {
        self.act(paste_text(self.active, text.as_ref()))
    }

    /// Hold the cells of `range` to a rule, as one step of the history. The
    /// panel writes the kinds its form offers, and an import the others: both
    /// end here.
    pub fn validate(
        &mut self,
        range: CellRect,
        kind: ValidationKind,
        on_invalid: ValidationOnInvalid,
        message: String,
    ) -> TrameOutcome {
        self.seal_history();
        let sheet = self.active_sheet.clone();
        self.add_validation(&sheet, range, kind, on_invalid, message)
    }
}
