//! The insert of one line or of several, in one commit.

use super::super::*;
use crate::logic::formula::identity::LineEdit;
use ambre_core::index::{Len, Pos};

/// The side of the selection an insert lands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::logic) enum InsertSide {
    /// Above the first row, or left of the first column.
    Before,
    /// Below the last row, or right of the last column.
    After,
}

impl TrameState {
    /// Insert as many blank rows or columns as the live rectangle holds, on
    /// one side of it (`TRAME-374`). A disjoint selection counts the rectangle
    /// of the active cell alone, since the lines land in one place.
    pub(in crate::logic) fn insert_beside<L: SheetLine>(
        &mut self,
        side: InsertSide,
    ) -> TrameOutcome {
        let (first, last) = L::bounds(self.live_selection_rect());
        let lines = crate::message::inserted_lines(first.through(last), L::GRID);
        self.insert_lines(
            match side {
                InsertSide::Before => lines.start,
                InsertSide::After => lines.end,
            },
            lines.len(),
        )
    }

    /// Insert `n` blank rows or columns at grid position `at`, shifting later
    /// elements down or right. Each line is one list element, and the cells
    /// follow their own line, so no key changes. The lines share one commit:
    /// one undo step and one delta (`TRAME-375`). A no-op past the used range,
    /// whose lines are blank already and shift nothing.
    pub(in crate::logic) fn insert_lines<L: SheetLine>(
        &mut self,
        at: Pos<L>,
        n: Len<L>,
    ) -> TrameOutcome {
        let len = L::len(&self.index);
        if at > len.as_end() {
            return TrameOutcome::display_only(vec![]);
        }
        // The lines the grid shows, and the lines one write adds, bound the
        // insert (`TRAME-376`).
        if n > L::MATERIALIZE || len + n > L::GRID {
            return TrameOutcome::display_only(vec![TrameEvent::Error {
                refusal: crate::message::TrameRefusal::TooManyLines,
            }]);
        }
        // Each new line carries a freshly minted, move-invariant uid value
        // (`trame-rows-and-columns`), minted before the first write.
        let minted: Option<Vec<Uid>> = (0..n.get()).map(|_| self.mint_uid()).collect();
        let Some(uids) = minted else {
            return TrameOutcome::display_only(vec![super::super::cells::ids_exhausted()]);
        };
        if self.axes().insert(at, &uids).is_none() {
            return TrameOutcome::display_only(vec![]);
        }
        let edit = L::edit(LineEdit::Insert { at, n });
        // One line derives its layout. Several read the lists once, which
        // costs less than one shift of the axis per line.
        let derived = match uids.as_slice() {
            [uid] => Some(*uid),
            _ => None,
        };
        let walk = self.reanchor_formulas(edit, &[], self.next_index(edit, derived));
        self.doc.commit();
        self.after_structural(Some(walk))
    }
}

/// The unit tests of the insert.
#[cfg(test)]
#[path = "insert_tests.rs"]
mod tests;
