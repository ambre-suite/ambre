// ambre-trame/src/ui/sort_form_state.rs
// ============================================================================
// The form state of the multi-column sort dialog
// (`features/ambre-spec-trame-sort.md` section 4, `CHROME-693`).
//
// The user orders the levels of the sort, the first one deciding first. The
// Logic thread gives the range, and a peer may move its lines while the dialog
// is open. The view is `chrome::sort_dialog`.
// ============================================================================

use ambre_bus::{Col, Row};
use ambre_core::index::{Len, Pos};
use ambre_core::{DebugNames, Seq, SeqKind, StaticKey};

use crate::message::{HeaderRow, LineMoves, SortKey, SortOrder};

/// Open state of the sort dialog: a snapshot of the selection rectangle the sort
/// applies to (`(r1, c1, r2, c2)`, inclusive, corners ordered). `None` means
/// closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SortDialogState {
    pub r1: Pos<Row>,
    pub c1: Pos<Col>,
    pub r2: Pos<Row>,
    pub c2: Pos<Col>,
}

impl SortDialogState {
    /// The range on the lines a peer moved. `None` when it is no longer one
    /// block, or when its columns are not the ones the dialog lists.
    #[must_use]
    pub fn followed(self, rows: &LineMoves<Row>, cols: &LineMoves<Col>) -> Option<Self> {
        let lines = self.c1.through(self.c2);
        let (r1, r2) = rows.block(self.r1.through(self.r2), crate::LAST_ROW)?;
        let (c1, c2) = cols.block(lines, crate::LAST_COL)?;
        let followed = Self { r1, c1, r2, c2 };
        (followed.width() == self.width()).then_some(followed)
    }

    /// The columns of the range past its first one.
    fn width(self) -> Len<Col> {
        self.c2.len_from(self.c1)
    }

    /// The columns the dialog offers: each as its offset in the range, which a
    /// [`SortKey`] holds, and as its place in the sheet.
    pub fn columns(self) -> impl Iterator<Item = (Len<Col>, Pos<Col>)> {
        self.c1
            .through(self.c2)
            .into_iter()
            .map(move |at| (at.len_from(self.c1), at))
    }
}

/// A multi-column sort request. The launcher forwards it as the parameterless
/// [`crate::message::TrameCommand::SortSelectionMulti`] (the Logic thread resolves the
/// range from the tracked selection). `sort_keys` is in decreasing priority
/// (`[primary, secondary, ...]`); each `col` is range-relative (`0` = the
/// selection's left column), matching the snapshot the dialog was opened over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SortApply {
    pub sort_keys: Vec<SortKey>,
    pub header: HeaderRow,
}

/// The marker of the number of a level, one per level the dialog ever added.
pub enum LevelId {}

impl SeqKind for LevelId {
    type IssueRight = ();
    const NAME: StaticKey<DebugNames> = StaticKey::new("LevelId");
}

/// One level of the sort. Its number names it while the others come and go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Level {
    pub id: Seq<LevelId>,
    pub key: SortKey,
}

/// What the dialog decides from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    /// The range the outside last gave, `None` while the dialog is closed.
    range: Option<SortDialogState>,
    /// The levels, in decreasing priority. Never empty.
    levels: Vec<Level>,
    /// The number of the last level added.
    last: Seq<LevelId>,
    header: HeaderRow,
}

/// What happened to the dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Msg {
    /// The outside opened, moved or closed the dialog.
    Placed(Option<SortDialogState>),
    HeaderToggled,
    ColumnPicked(Seq<LevelId>, Len<Col>),
    OrderPicked(Seq<LevelId>, SortOrder),
    AddPressed,
    RemovePressed(Seq<LevelId>),
    SortPressed,
    /// Cancel, the close button, Escape or the backdrop.
    Dismissed,
}

/// What the view does for the dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    Sort(SortApply),
    /// Close the dialog.
    Close,
}

impl Default for State {
    fn default() -> Self {
        let mut state = Self {
            range: None,
            levels: Vec::new(),
            last: Seq::ZERO,
            header: HeaderRow::Absent,
        };
        state.start_again();
        state
    }
}

impl State {
    /// The state of a dialog mounted at `place`.
    #[must_use]
    pub fn placed(place: Option<SortDialogState>) -> Self {
        let mut state = Self::default();
        state.update(Msg::Placed(place));
        state
    }

    pub fn update(&mut self, msg: Msg) -> Vec<Ask> {
        match msg {
            Msg::Placed(range) => {
                // A range of the same width is the same columns, which a peer
                // moved. The levels name them by their offset, so they hold.
                let same =
                    |new: SortDialogState| self.range.is_some_and(|old| old.width() == new.width());
                if range.is_some_and(|new| !same(new)) {
                    self.start_again();
                }
                self.range = range;
            }
            Msg::HeaderToggled => {
                self.header = match self.header {
                    HeaderRow::Absent => HeaderRow::Present,
                    HeaderRow::Present => HeaderRow::Absent,
                };
            }
            Msg::ColumnPicked(id, col) => {
                if self.offers(col)
                    && let Some(level) = self.level_mut(id)
                {
                    level.key.col = col;
                }
            }
            Msg::OrderPicked(id, order) => {
                if let Some(level) = self.level_mut(id) {
                    level.key.order = order;
                }
            }
            Msg::AddPressed => {
                if self.can_add() {
                    let next = self.first_unused();
                    self.add(next);
                }
            }
            Msg::RemovePressed(id) => {
                if self.can_remove() {
                    self.levels.retain(|level| level.id != id);
                }
            }
            Msg::SortPressed => {
                if self.range.is_some() {
                    return vec![Ask::Sort(self.request()), Ask::Close];
                }
            }
            Msg::Dismissed => return vec![Ask::Close],
        }
        Vec::new()
    }

    /// The range the sort applies to, `None` while the dialog is closed.
    #[must_use]
    pub const fn range(&self) -> Option<SortDialogState> {
        self.range
    }

    #[must_use]
    pub fn levels(&self) -> &[Level] {
        &self.levels
    }

    /// The level `id`, `None` once it was removed.
    #[must_use]
    pub fn level(&self, id: Seq<LevelId>) -> Option<Level> {
        self.levels.iter().find(|level| level.id == id).copied()
    }

    #[must_use]
    pub const fn header(&self) -> HeaderRow {
        self.header
    }

    /// Whether a level can go: the dialog holds one at least (`TRAME-UI-150`).
    #[must_use]
    pub const fn can_remove(&self) -> bool {
        self.levels.len() > 1
    }

    /// Whether a level can come: a sort takes no more levels than the range has
    /// columns (`TRAME-UI-150`).
    #[must_use]
    pub fn can_add(&self) -> bool {
        self.range
            .is_some_and(|range| self.levels.len() < range.columns().count())
    }

    /// One ascending level on the first column, and no header row.
    fn start_again(&mut self) {
        self.levels.clear();
        self.header = HeaderRow::Absent;
        self.add(Len::ZERO);
    }

    fn add(&mut self, col: Len<Col>) {
        self.last = self.last.next();
        self.levels.push(Level {
            id: self.last,
            key: SortKey {
                col,
                order: SortOrder::Ascending,
            },
        });
    }

    fn level_mut(&mut self, id: Seq<LevelId>) -> Option<&mut Level> {
        self.levels.iter_mut().find(|level| level.id == id)
    }

    fn offers(&self, col: Len<Col>) -> bool {
        self.range
            .is_some_and(|range| range.columns().any(|(offset, _)| offset == col))
    }

    /// The first column no level names, else the first of the range.
    fn first_unused(&self) -> Len<Col> {
        self.range
            .into_iter()
            .flat_map(SortDialogState::columns)
            .map(|(offset, _)| offset)
            .find(|offset| self.levels.iter().all(|level| level.key.col != *offset))
            .unwrap_or(Len::ZERO)
    }

    /// The sort the dialog shows. A column named twice decides at its first
    /// level alone, so the later ones are left out.
    fn request(&self) -> SortApply {
        let mut sort_keys: Vec<SortKey> = Vec::with_capacity(self.levels.len());
        for level in &self.levels {
            if sort_keys.iter().all(|key| key.col != level.key.col) {
                sort_keys.push(level.key);
            }
        }
        SortApply {
            sort_keys,
            header: self.header,
        }
    }
}

#[cfg(test)]
#[path = "sort_form_state_tests.rs"]
mod tests;
