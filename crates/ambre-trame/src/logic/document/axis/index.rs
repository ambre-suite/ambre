//! The sheet index: the rows and the columns of one sheet, each deduplicated,
//! and the position-to-uid cache the engine reads (`TRAME-275`).

#[cfg(test)]
use super::generation::{Before, parse_generation_key};
#[cfg(test)]
use crate::logic::document::Element;
use crate::logic::document::sheet_index::{CellKey, LineRead, Uid, parse_cell_key};
use crate::logic::document::{
    AxisChange, AxisOrder, AxisView, ElementId, HiddenEdit, LayoutChange, ListAxis, SlotEdit,
};
use ambre_bus::{CellPos, CellRect, Col, Row};
#[cfg(test)]
use ambre_core::index::Axis;
use ambre_core::index::{IdxVec, Len, Pos};

/// The rows and the columns of one sheet, each deduplicated, and the
/// position <-> uid cache the engine reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetIndex {
    pub(super) rows: AxisView<Row>,
    pub(super) cols: AxisView<Col>,
}

impl Default for SheetIndex {
    fn default() -> Self {
        Self {
            rows: AxisView::empty(),
            cols: AxisView::empty(),
        }
    }
}

impl SheetIndex {
    /// The row view.
    #[must_use]
    pub fn rows(&self) -> &AxisView<Row> {
        &self.rows
    }

    /// The column view.
    #[must_use]
    pub fn cols(&self) -> &AxisView<Col> {
        &self.cols
    }

    /// Take the list diffs of each axis, derived with no read of the lists,
    /// and answer what they changed (`AxisView::plan_diffs`). An axis with no
    /// diff is kept. `None` when only a read can tell. The index is then
    /// left as it was. A plan both axes accepted may still fail to commit,
    /// and leave the index half edited: the caller reads the lists again.
    pub fn apply(
        &mut self,
        rows: &[Vec<SlotEdit>],
        cols: &[Vec<SlotEdit>],
    ) -> Option<LayoutChange> {
        let row_plan = if rows.is_empty() {
            None
        } else {
            Some(self.rows.plan_diffs(rows)?)
        };
        let col_plan = if cols.is_empty() {
            None
        } else {
            Some(self.cols.plan_diffs(cols)?)
        };
        let rows = match row_plan {
            Some(plan) => self.rows.commit_diffs(plan)?,
            None => AxisChange::untouched(),
        };
        let cols = match col_plan {
            Some(plan) => self.cols.commit_diffs(plan)?,
            None => AxisChange::untouched(),
        };
        Some(LayoutChange { rows, cols })
    }

    /// Take the hiding registers a change wrote or deleted, in order, with
    /// no read of the lists. Answer which lines went and came back
    /// (`TRAME-303`).
    pub(crate) fn apply_hidden(&mut self, edits: &[HiddenEdit]) -> LayoutChange {
        let mut change = LayoutChange {
            rows: AxisChange::untouched(),
            cols: AxisChange::untouched(),
        };
        for edit in edits {
            match edit.key.axis {
                ListAxis::Cols => change.cols.fold(self.cols.hidden_edit(edit)),
                ListAxis::Rows | ListAxis::Generations | ListAxis::Hidden => {
                    change.rows.fold(self.rows.hidden_edit(edit));
                }
            }
        }
        change
    }

    /// Whether the cell key `key` would place once every hiding register is
    /// dropped, and a register hides one of its elements. Such a cell is
    /// held, not gone: an undo shows it again. So no walk rewrites it, and no
    /// reseed counts it as a formula that places on no cell (`TRAME-304`).
    /// A register holds the cells of the elements it names, even of one the
    /// list lost since (`TRAME-381`). A key under a removed element that no
    /// register names is gone.
    #[must_use]
    pub fn conceals(&self, key: &str) -> bool {
        if self.rows.concealed.is_empty() && self.cols.concealed.is_empty() {
            return false;
        }
        let Some((row, col)) = parse_cell_key(key) else {
            return false;
        };
        let (row_hidden, col_hidden) = (
            self.rows.concealed.contains_key(&row.id),
            self.cols.concealed.contains_key(&col.id),
        );
        (row_hidden || col_hidden)
            && (row_hidden || self.rows.owner.get(&row.id) == Some(&row.uid))
            && (col_hidden || self.cols.owner.get(&col.id) == Some(&col.uid))
    }

    /// Every element of `axis` a hiding register names. Its cells are held for
    /// an undo and read nowhere meanwhile (`TRAME-304`).
    #[must_use]
    pub(crate) fn held_elements(
        &self,
        axis: crate::logic::document::schema::Axis,
    ) -> Vec<super::Element> {
        let registers = match axis {
            crate::logic::document::schema::Axis::Row => &self.rows.registers,
            crate::logic::document::schema::Axis::Col => &self.cols.registers,
        };
        let mut held = Vec::new();
        for elements in registers.values() {
            held.extend_from_slice(elements);
        }
        held
    }

    /// Whether a hiding register names an element of the line `uid`, on
    /// either axis.
    #[must_use]
    pub fn hides_uid(&self, uid: &Uid) -> bool {
        self.rows
            .registers
            .values()
            .chain(self.cols.registers.values())
            .flatten()
            .any(|e| e.uid == *uid)
    }

    /// Whether the build skipped a line element it could not read
    /// (`SCHEMA-003`).
    #[must_use]
    pub fn read(&self) -> LineRead {
        self.rows.read_state().max(self.cols.read_state())
    }

    /// Number of materialized rows (the used-range high-water mark).
    #[must_use]
    pub fn row_len(&self) -> Len<Row> {
        self.rows.len()
    }

    /// Number of materialized columns.
    #[must_use]
    pub fn col_len(&self) -> Len<Col> {
        self.cols.len()
    }

    /// The rectangle of materialized cells, or `None` while an axis is empty.
    #[must_use]
    pub fn used_range(&self) -> Option<CellRect> {
        let last_row = self.row_len().last()?;
        let last_col = self.col_len().last()?;
        Some(CellRect::spanning(
            CellPos::ORIGIN,
            CellPos::new(last_row, last_col),
        ))
    }

    /// Resolve a grid position to its `(row, col)` uid pair. `None` past the
    /// used range on either axis: a virtual, never-written cell.
    #[must_use]
    pub fn resolve(&self, at: CellPos) -> Option<(Uid, Uid)> {
        Some((self.row_id(at.row)?, self.col_id(at.col)?))
    }

    /// The row at grid position `pos`, if materialized. It needs one axis
    /// alone, so it answers while the other axis is empty.
    #[must_use]
    pub fn row_id(&self, pos: Pos<Row>) -> Option<Uid> {
        self.rows.uid(pos)
    }

    /// The column at grid position `pos`, if materialized.
    #[must_use]
    pub fn col_id(&self, pos: Pos<Col>) -> Option<Uid> {
        self.cols.uid(pos)
    }

    /// The full row order, position 0..hwm.
    #[must_use]
    pub fn row_ids(&self) -> &IdxVec<Row, Uid> {
        self.rows.lines()
    }

    /// Grid position of a row, if it is materialized.
    #[must_use]
    pub fn row_pos(&self, id: &Uid) -> Option<Pos<Row>> {
        self.rows.pos(id)
    }

    /// Grid position of a column, if it is materialized.
    #[must_use]
    pub fn col_pos(&self, id: &Uid) -> Option<Pos<Col>> {
        self.cols.pos(id)
    }

    /// Grid position of a cell keyed by its `(row, col)` uid pair, if both of
    /// its lines are materialized.
    #[must_use]
    pub fn pos_of(&self, row: &Uid, col: &Uid) -> Option<CellPos> {
        Some(CellPos::new(self.row_pos(row)?, self.col_pos(col)?))
    }

    /// The key a write at `at` stores its cell under: the visible element of
    /// each line. `None` past the used range.
    #[must_use]
    pub fn key_at(&self, at: CellPos) -> Option<CellKey> {
        Some(CellKey::of(
            self.rows.element(at.row)?,
            self.cols.element(at.col)?,
        ))
    }

    /// Whether a line of either axis holds a hidden element. With none, a
    /// cell sits under one key alone, the one [`key_at`](Self::key_at) spells.
    #[must_use]
    pub fn holds_hidden(&self) -> bool {
        !self.rows.hidden_of.is_empty() || !self.cols.hidden_of.is_empty()
    }

    /// Every key a cell at `at` may sit under, the one that wins first: each
    /// live element pair of its two lines, by [`CellRank`]. A read takes the
    /// first one the map holds, and a clear deletes them all.
    #[must_use]
    pub fn keys_at(&self, at: CellPos) -> Vec<CellKey> {
        let mut keys = Vec::new();
        for row in self.rows.elements_at(at.row) {
            for col in self.cols.elements_at(at.col) {
                keys.push(CellKey::of(row, col));
            }
        }
        keys
    }

    /// Where a stored cell key reads, and its rank against another key at
    /// the same place. `None` for a key whose element is gone.
    #[must_use]
    pub fn place(&self, key: &str) -> Option<(CellPos, CellRank)> {
        let (row, col) = parse_cell_key(key)?;
        let at = CellPos::new(
            self.rows.pos_of_element(&row)?,
            self.cols.pos_of_element(&col)?,
        );
        Some((
            at,
            CellRank {
                row: row.id,
                col: col.id,
            },
        ))
    }

    /// Whether the row `id` still exists in this sheet (`#REF!` detection).
    #[must_use]
    pub fn contains_row(&self, id: &Uid) -> bool {
        self.rows.pos(id).is_some()
    }

    /// Whether the column `id` still exists in this sheet.
    #[must_use]
    pub fn contains_col(&self, id: &Uid) -> bool {
        self.cols.pos(id).is_some()
    }

    /// The index after the line `uid` of axis `L` is deleted, derived from
    /// this one with no read of the document. `None` when only a read can tell
    /// ([`AxisView::remove_line`]).
    pub(crate) fn without_line<L: AxisOrder>(mut self, uid: &Uid) -> Option<SheetIndex> {
        L::view_mut(&mut self).remove_line(uid)?;
        Some(self)
    }

    /// The index after the minted line `uid` of axis `L` is inserted before
    /// position `at`, derived from this one with no read of the document.
    /// `None` when only a read can tell ([`AxisView::insert_minted`]).
    pub(crate) fn with_line<L: AxisOrder>(mut self, at: Pos<L>, uid: Uid) -> Option<SheetIndex> {
        L::view_mut(&mut self).insert_minted(at, uid)?;
        Some(self)
    }

    /// Record a minted row appended at the end, with no document. Unit tests
    /// of the engine build a sheet with no `LoroDoc` through it.
    #[cfg(test)]
    pub(crate) fn push_row(&mut self, id: Uid) {
        self.rows.pushed(Element::minted(id));
    }

    /// Record a minted column appended at the end, with no document.
    #[cfg(test)]
    pub(crate) fn push_col(&mut self, id: Uid) {
        self.cols.pushed(Element::minted(id));
    }

    /// Mirror an insert of the minted row `id` at `pos`, with no document. A
    /// position past the end inserts nothing, as the list refuses it too.
    #[cfg(test)]
    pub(crate) fn apply_insert_row(&mut self, pos: Pos<Row>, id: Uid) {
        apply_insert(&mut self.rows, pos, id);
    }

    /// Mirror an insert of the minted column `id` at `pos`.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn apply_insert_col(&mut self, pos: Pos<Col>, id: Uid) {
        apply_insert(&mut self.cols, pos, id);
    }

    /// Mirror a delete of the row at `pos`, with no document. Returns the
    /// removed uid, `None` past the end.
    #[cfg(test)]
    pub(crate) fn apply_delete_row(&mut self, pos: Pos<Row>) -> Option<Uid> {
        apply_delete(&mut self.rows, pos)
    }

    /// Mirror a delete of the column at `pos`.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn apply_delete_col(&mut self, pos: Pos<Col>) -> Option<Uid> {
        apply_delete(&mut self.cols, pos)
    }

    /// Mirror a move of the row at `from` to `to`, with no document. A no-op
    /// when either position lies past the end.
    #[cfg(test)]
    pub(crate) fn apply_move_row(&mut self, from: Pos<Row>, to: Pos<Row>) {
        let view = &mut self.rows;
        let (Some(src), Some(dst)) = (view.shown.get(from).copied(), view.shown.get(to).copied())
        else {
            return;
        };
        let mut elements: Vec<Element> = view.elements.as_slice().to_vec();
        let (Some(src), Some(dst)) = (src.to_index(), dst.to_index()) else {
            return;
        };
        let moved = elements.remove(src);
        elements.insert(dst, moved);
        view.elements = elements.into();
        view.rebuilt();
    }
}

/// [`SheetIndex::apply_insert_row`] on one view.
#[cfg(test)]
fn apply_insert<L: Axis>(view: &mut AxisView<L>, pos: Pos<L>, id: Uid) {
    let Some(slot) = view.insert_slot(pos).and_then(Pos::to_index) else {
        return;
    };
    let mut elements: Vec<Element> = view.elements.as_slice().to_vec();
    elements.insert(slot, Element::minted(id));
    view.elements = elements.into();
    view.rebuilt();
}

/// [`SheetIndex::apply_delete_row`] on one view.
#[cfg(test)]
fn apply_delete<L: Axis>(view: &mut AxisView<L>, pos: Pos<L>) -> Option<Uid> {
    let uid = view.uid(pos)?;
    let elements: Vec<Element> = view
        .elements
        .iter()
        .filter(|e| e.uid != uid)
        .copied()
        .collect();
    view.elements = elements.into();
    view.rebuilt();
    Some(uid)
}

/// Which of two keys at one place a reader shows: the smaller rank. The
/// visible element of each line has the smallest id, so the cell written
/// under both visible elements wins (`TRAME-279`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CellRank {
    row: ElementId,
    col: ElementId,
}

/// The list that orders one axis, named by its line marker.
/// The line a generation key names, as the schema reading prints it: a row, a
/// column, or the root of one axis.
#[cfg(test)]
pub(crate) fn generation_owner(index: &SheetIndex, key: &str) -> Option<String> {
    let line = |before: Before| match before {
        Before::Line(uid) => match (index.row_pos(&uid), index.col_pos(&uid)) {
            (Some(row), _) => Some(format!("row {}", row.get() + 1)),
            (_, Some(col)) => Some(format!("column {}", col.get() + 1)),
            _ if index.hides_uid(&uid) => Some("a hidden line".to_owned()),
            _ => None,
        },
        Before::Root => None,
    };
    let (before, generation) = match parse_generation_key::<Row>(key) {
        Some((Before::Root, generation)) => {
            return Some(format!("the row root carries generation {generation}"));
        }
        Some(found) => found,
        None => match parse_generation_key::<Col>(key)? {
            (Before::Root, generation) => {
                return Some(format!("the column root carries generation {generation}"));
            }
            found => found,
        },
    };
    Some(format!("{} carries generation {generation}", line(before)?))
}
