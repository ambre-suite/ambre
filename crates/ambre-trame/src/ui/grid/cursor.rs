//! TrameUiState: the active cell, the selection and the cursor moves.

use super::*;
use crate::message::{Selected, SelectionKind};
use ambre_commands::SelectionMode;
use ambre_core::index::{Delta, Len, Pos};

impl TrameUiState {
    /// The active cell row (the selection's anchor).
    pub fn active_row(&self) -> Pos<Row> {
        self.selection.anchor.row
    }

    /// The active cell column (the selection's anchor).
    pub fn active_col(&self) -> Pos<Col> {
        self.selection.anchor.col
    }

    /// The active cell (the selection's anchor, `TRAME-UI-030`).
    pub fn active_cell(&self) -> CellPos {
        self.selection.anchor
    }

    /// Collapse the selection to a single cell (`trame-selection`). Used on a
    /// plain pointer hit; no clamping -- callers pass valid grid coords.
    ///
    /// A hit inside a merged block snaps to the block's master, so the merge is
    /// always selected as a whole. Its sub-cells are never individually selectable
    /// (`trame-cell-merges`).
    pub fn select(&mut self, at: CellPos) {
        self.selection = Selection::single(self.snap_to_master(at));
    }

    /// Replace the live selection with `rect`, collapsing the active cell onto
    /// its top-left corner. Used when the Logic thread dictates a selection the
    /// canvas cannot derive locally, such as a
    /// [`SelectRange`](crate::message::TrameEvent::SelectRange) after an unmerge.
    /// The freed cells must stay selected though the span-defining merge is
    /// gone.
    pub fn select_rect(&mut self, rect: CellRect) {
        self.selection = Selection {
            anchor: rect.top_left,
            corner: rect.bottom_right,
            extra: Vec::new(),
            kind: match Selected::new(rect, SelectionKind::Cells) {
                Selected::Cells(_) => SelKind::Cells,
                Selected::Cols(_) | Selected::Sheet => SelKind::Cols,
                Selected::Rows(_) => SelKind::Rows,
            },
            tab_run: None,
        };
    }

    /// Bring `rect` into view, its top-left corner last so it wins over the
    /// far one in a small window. `None` when the view stays.
    pub fn scroll_to_rect(&mut self, rect: CellRect) -> Option<TrameCommand> {
        let far = self.scroll_to_include(rect.bottom_right);
        let near = self.scroll_to_include(rect.top_left);
        (far || near).then(|| self.scroll_viewport_cmd())
    }

    /// Resolve `at` to its merge master when inside a merged block, else
    /// return it unchanged. The single chokepoint that keeps the active cell on a
    /// master rather than a covered sub-cell.
    pub(crate) fn snap_to_master(&self, at: CellPos) -> CellPos {
        self.merge_master_at(at).map_or(at, |block| block.top_left)
    }

    /// Re-home the selection after a merge and return `true` when it changed.
    /// A live rectangle that one merged block covers collapses onto the block
    /// master, so the merge reads as one selected cell. Otherwise an active cell
    /// on a *covered* sub-cell moves onto its master. Covered sub-cells are never
    /// individually selectable (`trame-cell-merges`), so this is a safe
    /// correction.
    ///
    /// Called after a viewport batch so a freshly-created merge
    /// re-homes the cursor on its master (top-left). The editor and range ops
    /// then target the master, not a covered cell that would reject the write as
    /// a merge conflict. A no-op when the active cell is unmerged.
    pub fn snap_active_to_master(&mut self) -> bool {
        let at = self.selection.anchor;
        // A band is whole lines, whatever block lies under its first cell.
        let Selected::Cells(bounds) = self.selection.selected() else {
            return false;
        };
        let Some(block) = self.merge_master_at(at) else {
            return false;
        };
        // A selection spanning more than this block keeps its full extent, for
        // example a fill that produced a grid of merges. The bounds re-expand
        // through `expand_to_merges`, so the render still covers every block.
        let covers_selection = self.selection.extra.is_empty()
            && block.contains(bounds.top_left)
            && block.contains(bounds.bottom_right);
        let single = Selection {
            tab_run: self.selection.tab_run,
            ..Selection::single(block.top_left)
        };
        if covers_selection && self.selection != single {
            self.selection = single;
            true
        } else if !covers_selection && block.top_left != at {
            self.selection.anchor = block.top_left;
            true
        } else {
            false
        }
    }

    /// Extend the live rectangle's far corner to `at`, keeping the anchor and
    /// so the active cell (Shift+click / drag, `TRAME-UI-030`).
    pub fn select_extend(&mut self, at: CellPos) {
        self.selection.extend_to(at);
    }

    /// Commit the live rectangle and start a fresh single-cell range at `at`
    /// (Ctrl+click: disjoint selection).
    pub fn select_disjoint(&mut self, at: CellPos) {
        self.selection.add_disjoint(at);
    }

    /// Move the active cell by `dr` rows and `dc` columns.
    ///
    /// With `extend` (Shift held) the selection's far corner moves and the
    /// anchor, the active cell, stays, growing a range (`TRAME-UI-030`).
    /// Without it the selection collapses onto the new cell. Scrolls the viewport if the new position falls outside the
    /// visible area. Returns `None` if the cursor did not move (clamped at an
    /// edge). Otherwise it returns a [`CursorMove`] carrying the new active
    /// cell, plus an optional `ScrollViewport` to fetch newly exposed cells.
    /// The active cell always travels, so the Logic thread can retarget
    /// formatting.
    pub fn move_cursor(
        &mut self,
        dr: Delta<Row>,
        dc: Delta<Col>,
        extend: SelectionMode,
    ) -> Option<CursorMove> {
        let at = self.selection.lead(extend);
        self.move_to(self.step_from(at, dr, dc), extend)
    }

    /// The cell `dr` rows and `dc` columns from `at`, held to the grid. It
    /// steps past a merged block whole and over the rows a filter hides.
    pub(crate) fn step_from(&self, at: CellPos, dr: Delta<Row>, dc: Delta<Col>) -> CellPos {
        use std::cmp::Ordering;
        // Stepping off a merge master must clear its whole span, else the
        // candidate lands on a covered sub-cell and snaps straight back (cursor
        // trapped). Advance by the span in the travel direction.
        let (mut row, mut col) = (at.row + dr, at.col + dc);
        if let Some(block) = self.merge_master_at(at) {
            match dc.cmp(&Delta::<Col>::ZERO) {
                Ordering::Greater => col = block.bottom_right.col.next(),
                Ordering::Less => col = block.top_left.col - Len::<Col>::ONE,
                Ordering::Equal => {}
            }
            match dr.cmp(&Delta::<Row>::ZERO) {
                Ordering::Greater => row = block.bottom_right.row.next(),
                Ordering::Less => row = block.top_left.row - Len::<Row>::ONE,
                Ordering::Equal => {}
            }
        }
        let (row, col) = (row.min(LAST_ROW), col.min(LAST_COL));
        // A vertical step never lands on a collapsed (filtered) row: skip the run
        // of hidden rows in the travel direction.
        let row = match dr.cmp(&Delta::<Row>::ZERO) {
            Ordering::Greater => self.next_visible_row(row),
            Ordering::Less => self.prev_visible_row(row),
            Ordering::Equal => row,
        };
        CellPos::new(row, col)
    }

    /// Move the active cell to absolute `at`, clamped to the grid.
    ///
    /// Backs the jump-style navigation keys (Home / End / Ctrl+Home / Ctrl+End,
    /// Page Up / Page Down compute their target row first). With `extend` the
    /// range grows to the target (Shift+End, Shift+Ctrl+End...) instead of
    /// collapsing. Same contract as [`move_cursor`](Self::move_cursor): `None`
    /// if the cell did not change, otherwise a [`CursorMove`] with the new
    /// active cell plus an optional `ScrollViewport`.
    pub fn move_to(&mut self, at: CellPos, extend: SelectionMode) -> Option<CursorMove> {
        // Landing on a covered sub-cell snaps to its master, but only when
        // collapsing. An extension keeps its raw corner so the live rectangle
        // can grow cell by cell.
        let clamped = CellPos::new(at.row.min(LAST_ROW), at.col.min(LAST_COL));
        let target = match extend {
            SelectionMode::Extend => clamped,
            SelectionMode::Move => self.snap_to_master(clamped),
        };
        // A jump target (Home/End/PageDown/click-through) may fall on a collapsed
        // row: snap to the nearest visible one so the caret stays on shown data.
        let row = {
            let fwd = self.next_visible_row(target.row);
            if self.is_row_hidden(fwd) {
                self.prev_visible_row(target.row)
            } else {
                fwd
            }
        };
        let target = CellPos::new(row, target.col);

        if target == self.selection.lead(extend) {
            return None;
        }
        match extend {
            // Grow the live rectangle: move the far corner, keep the anchor,
            // which is the active cell, and any committed disjoint rectangles.
            SelectionMode::Extend => self.selection.extend_to(target),
            // Plain navigation collapses the selection onto the new cell.
            SelectionMode::Move => self.selection = Selection::single(target),
        }

        // Scroll the viewport so the moved cell stays visible. When it is still
        // within the cached range, the highlight moves without a Logic
        // round-trip. We still report the whole selection (formatting target).
        let scrolls = self.scroll_to_include(target);
        self.revealed = scrolls.then_some(target);
        let scroll = scrolls.then(|| self.scroll_viewport_cmd());
        Some(CursorMove {
            active: self.selection.report(),
            scroll,
        })
    }

    /// Rightmost cached non-empty column in `row`, or `None` if the row has no
    /// cached content. Backs the End key: the UI thread has no used-range model.
    /// The local cell cache is the only view of content available
    /// (`trame-grid-viewport`), making this a best-effort jump to the end of the
    /// visible data.
    pub fn last_content_col(&self, row: Pos<Row>) -> Option<Pos<Col>> {
        self.cell_cache
            .iter()
            .filter(|(at, d)| at.row == row && !d.text.is_empty())
            .map(|(at, _)| at.col)
            .max()
    }

    /// Bottom-right cached non-empty cell, or `None` if the cache
    /// holds no content. Backs Ctrl+End (same cache-only caveat as
    /// [`last_content_col`](Self::last_content_col)).
    pub fn last_content_cell(&self) -> Option<CellPos> {
        self.cell_cache
            .iter()
            .filter(|(_, d)| !d.text.is_empty())
            .map(|(&pos, _)| pos)
            .max()
    }
}
