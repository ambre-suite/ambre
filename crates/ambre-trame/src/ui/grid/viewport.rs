//! TrameUiState: the scroll, the viewport requests and the ingestion of the
//! viewport data, the frozen band and the hidden rows.

use super::*;
use crate::{COL_WIDTH, ROW_HEIGHT};
use ambre_core::StepDirection;
use ambre_core::index::{Delta, Len, Pos, Span};

/// The cells both rectangles cover, or `None` when they share none.
fn intersection(a: CellRect, b: CellRect) -> Option<CellRect> {
    let top = a.top_left.row.max(b.top_left.row);
    let left = a.top_left.col.max(b.top_left.col);
    let bottom = a.bottom_right.row.min(b.bottom_right.row);
    let right = a.bottom_right.col.min(b.bottom_right.col);
    (top <= bottom && left <= right)
        .then(|| CellRect::spanning(CellPos::new(top, left), CellPos::new(bottom, right)))
}

/// The row heights kept once more than this many rows were seen taller than
/// the default. Past it a scroll keeps those of its own window alone. A
/// long sheet of wrapped rows then costs a frame what a short one does
/// (`TRAME-UI-264`).
const KEPT_HEIGHTS: Len<Row> = Len::<Row>::new(2_048);

impl TrameUiState {
    /// Adjust top_row / left_col so that `at` is visible.
    /// Returns true if the scroll position changed.
    pub(super) fn scroll_to_include(&mut self, at: CellPos) -> bool {
        let mut changed = false;
        // A frozen line is always on screen. The scrolled pane holds the
        // slots the frozen band leaves, never fewer than one.
        let rows_shown = self
            .viewport_rows
            .saturating_sub(self.frozen.rows)
            .max(Len::<Row>::ONE);
        let cols_shown = self
            .viewport_cols
            .saturating_sub(self.frozen.cols)
            .max(Len::<Col>::ONE);
        let row_scrolls = at.row >= self.frozen.rows.as_end();
        let col_scrolls = at.col >= self.frozen.cols.as_end();
        if !row_scrolls {
            // A frozen row is on screen whatever the scroll.
        } else if at.row < self.top_row {
            self.top_row = at.row;
            changed = true;
        } else if self.visible_offset(at.row) >= Delta::<Row>::from_len(rows_shown) {
            // `row` sits past the last visible slot: pull the top down so `row`
            // lands on the bottom slot, counting in collapsed (visible) rows.
            let back = rows_shown.saturating_sub(Len::<Row>::ONE);
            self.top_row = self
                .nth_visible_row_back(at.row, back)
                .max(self.frozen.rows.as_end());
            changed = true;
        }
        if row_scrolls {
            changed |= self.show_whole(at.row);
        }
        if !col_scrolls {
            // A frozen column is on screen whatever the scroll.
        } else if at.col < self.left_col {
            self.left_col = at.col;
            changed = true;
        } else if at.col >= self.left_col + cols_shown {
            self.left_col = (at.col - cols_shown).next();
            changed = true;
        }
        changed
    }

    /// Pull the top row down until the bottom of `row` is on screen, or `row`
    /// is the first one. The slots count rows of the default height, and a
    /// tall row between the two pushes `row` under the edge (`TRAME-UI-274`).
    /// Returns `true` when the scroll moved.
    fn show_whole(&mut self, row: Pos<Row>) -> bool {
        let shown = Span::<Row>::new(self.top_row, row.next());
        if !shown.into_iter().any(|r| self.row_heights.contains_key(&r)) {
            return false;
        }
        let room = self.grid_bottom() - self.header_h() - self.frozen_h();
        let mut held = self.row_height_of(row);
        let mut top = row;
        while top > self.top_row
            && let Some(above) = top.prev()
        {
            if !self.is_row_hidden(above) {
                held += self.row_height_of(above);
            }
            if held > room {
                break;
            }
            top = above;
        }
        let top = self.next_visible_row(top);
        std::mem::replace(&mut self.top_row, top) != top
    }

    /// The rows one page moves the row `from` by. It is a screen of rows of the
    /// default height, or fewer when a taller one stands in the way. A page
    /// then skips no row unseen (`TRAME-UI-274`).
    pub fn page_from(&self, from: Pos<Row>, way: StepDirection) -> Len<Row> {
        let step = self.viewport_rows.max(Len::<Row>::ONE);
        let room = self.grid_bottom() - self.header_h();
        let (mut held, mut rows, mut row) = (Px::<Surface>::ZERO, Len::<Row>::ZERO, from);
        while rows < step {
            let next = match way {
                StepDirection::Forward => Some(row.next()),
                StepDirection::Backward => row.prev(),
            };
            let Some(next) = next else { break };
            held += self.row_height_of(next);
            if held > room {
                let tall = from.min(next).through(from.max(next));
                let tall = tall.into_iter().any(|r| self.row_heights.contains_key(&r));
                return if tall {
                    rows.max(Len::<Row>::ONE)
                } else {
                    step
                };
            }
            rows += Len::<Row>::ONE;
            row = next;
        }
        step
    }

    /// Pan the viewport by `dr` rows and `dc` columns *without* moving the
    /// active cell (wheel / touchpad scroll). Clamps the top-left within the
    /// grid. Returns `true` if the scroll position actually changed.
    ///
    /// The whole cells come from the accumulator of model steps alone, so a
    /// distance the grid computed itself does not move it (`KINETIC-001`).
    pub(crate) fn scroll_by(&mut self, dr: Delta<Row>, dc: Delta<Col>) -> bool {
        self.show_from(self.top_row + dr, self.left_col + dc)
    }

    /// Put `top` and `left` at the top-left of the scrolled cells, as a zoom
    /// places them about its anchor. A placement, not a pan: no motion runs
    /// through it (`KINETIC-001`). Clamps the corner within the grid. Returns
    /// `true` if the scroll position actually changed.
    pub(super) fn show_from(&mut self, top: Pos<Row>, left: Pos<Col>) -> bool {
        let new_top = top.min(LAST_ROW).max(self.frozen.rows.as_end());
        let new_left = left.min(LAST_COL).max(self.frozen.cols.as_end());
        // Keep the top edge on a visible row so the collapsed-row slot math stays
        // consistent (`top_row` is slot 0).
        let new_top = self.next_visible_row(new_top);
        if new_top == self.top_row && new_left == self.left_col {
            return false;
        }
        // The reader scrolls: the cell of the last jump is followed no more.
        self.revealed = None;
        self.top_row = new_top;
        self.left_col = new_left;
        true
    }

    /// How many columns from [`left_col`](Self::left_col) start inside the
    /// canvas, walking their real widths. A screen of narrow columns holds more
    /// than the uniform `viewport_cols` counts (`TRAME-UI-144`).
    fn visible_col_span(&self) -> Len<Col> {
        let right = self.canvas_width;
        let mut x = self.header_w() + self.frozen_w();
        let mut col = self.left_col;
        while x < right && col < TOTAL_COLS.as_end() {
            x += self.col_width_of(col);
            col = col.next();
        }
        col.len_from(self.left_col)
    }

    /// How many rows from [`top_row`](Self::top_row) start inside the grid area,
    /// walking their real heights (`TRAME-UI-144`). A row a filter hides counts,
    /// and takes no height.
    fn visible_row_span(&self) -> Len<Row> {
        let bottom = self.grid_bottom();
        let mut y = self.header_h() + self.frozen_h();
        let mut row = self.top_row;
        while y < bottom && row < TOTAL_ROWS.as_end() {
            if !self.is_row_hidden(row) {
                y += self.row_height_of(row);
            }
            row = row.next();
        }
        row.len_from(self.top_row)
    }

    /// Build a `ScrollViewport` command for the current visible area plus padding.
    ///
    /// Evicts cached cells that fall outside the new requested range. Cells
    /// scrolled into view from an un-fetched area then appear grey until the Logic
    /// thread responds. Cells already within the new range stay white, avoiding
    /// flicker on slow continuous scrolling.
    pub fn scroll_viewport_cmd(&mut self) -> TrameCommand {
        // Prefetch one full screen of rows above and below the viewport (with a
        // PADDING_ROWS floor for tiny windows). A Page Up/Down jump moves the
        // viewport by exactly viewport_rows. A smaller fixed margin would land
        // beyond the cache and flash the entering rows grey until the Logic thread
        // responds. Sizing the margin to the viewport keeps a page jump's
        // destination within already-fetched data, eliminating that flash.
        let row_pad = self.viewport_rows.max(PADDING_ROWS);
        let row_start = self.top_row.saturating_sub(row_pad);
        // Extend the fetched window by the hidden rows between the top edge and
        // the bottom padding. After the row axis collapses there are then still
        // enough *visible* rows to fill the screen. A hidden row outside that
        // span takes no slot, so it stretches nothing (`TRAME-UI-004`).
        let reach = self.top_row + (self.viewport_rows + row_pad);
        let hidden_in_window = Len::<Row>::of(
            self.hidden_rows
                .iter()
                .filter(|&&row| row >= self.top_row && row < reach)
                .count(),
        );
        // Every cell the user can see is requested, whatever the sizes on
        // screen (`TRAME-UI-144`). The span is walked from the real metrics,
        // never less than the uniform estimate.
        let rows_shown = self
            .visible_row_span()
            .max(self.viewport_rows + hidden_in_window);
        let row_end = (self.top_row + (rows_shown + row_pad)).min(LAST_ROW);
        let col_start = self.left_col.saturating_sub(PADDING_COLS);
        let cols_shown = self.visible_col_span().max(self.viewport_cols);
        let col_end = (self.left_col + (cols_shown + PADDING_COLS)).min(LAST_COL);

        // Evict cells that are no longer in the requested window.
        let window = CellRect::spanning(
            CellPos::new(row_start, col_start),
            CellPos::new(row_end, col_end),
        );
        self.evict_outside(window);
        if Len::<Row>::of(self.row_heights.len()) > KEPT_HEIGHTS {
            let frozen = self.frozen.rows.span();
            self.row_heights
                .retain(|row, _| window.rows().contains(*row) || frozen.contains(*row));
        }
        // The evicted cells may have carried filter flags; resync the hidden set.
        self.rebuild_hidden_rows();

        let version = self.next_version;
        self.next_version = self.next_version.next();
        self.full_request = Some((version, window));

        TrameCommand::ScrollViewport {
            version,
            row_start,
            row_end,
            col_start,
            col_end,
        }
    }

    /// Drop each cell past the last window asked for: no answer refreshes it.
    pub(super) fn drop_unasked_cells(&mut self) {
        if let Some((_, window)) = self.full_request {
            self.evict_outside(window);
        }
    }

    /// Drop each cell outside `window` and its frozen bands.
    fn evict_outside(&mut self, window: CellRect) {
        let evicted: Vec<CellPos> = self
            .cell_cache
            .keys()
            .copied()
            .filter(|&at| !window.contains(at) && !self.in_frozen_band(window, at))
            .collect();
        for at in evicted {
            self.cell_cache.remove(&at);
        }
    }

    /// The request that re-fetches the cells of `range` the window shows, for
    /// a change the Logic thread made after it answered `served`
    /// (`TRAME-UI-184`). It evicts nothing.
    ///
    /// `None` when the window shows none of `range`, or when a request for
    /// the whole window was sent after `served`. The Logic thread answers that
    /// one after the change, so the answer already shows it.
    pub fn range_viewport_cmd(
        &mut self,
        range: CellRect,
        served: ambre_core::Seq<ambre_bus::ViewportVersion>,
    ) -> Option<TrameCommand> {
        let (asked, window) = self.full_request?;
        if asked > served {
            return None;
        }
        // A change in a frozen band the window does not hold re-fetches the
        // whole window: its answer carries the bands (`TRAME-UI-192`).
        let shown = intersection(window, range).or_else(|| {
            let band = CellRect::spanning(
                CellPos::new(Pos::<Row>::ZERO, Pos::<Col>::ZERO),
                CellPos::new(window.bottom_right.row, window.bottom_right.col),
            );
            let touched = intersection(band, range)?;
            let frozen = CellPos::new(touched.top_left.row, touched.top_left.col);
            (self.in_frozen_band(window, frozen)
                || self.in_frozen_band(window, touched.bottom_right))
            .then_some(window)
        })?;
        let version = self.next_version;
        self.next_version = self.next_version.next();
        Some(TrameCommand::ScrollViewport {
            version,
            row_start: shown.top_left.row,
            row_end: shown.bottom_right.row,
            col_start: shown.top_left.col,
            col_end: shown.bottom_right.col,
        })
    }

    /// Adopt the threads of the active sheet: each cell that holds an open
    /// one takes a mark, and every other cell loses its mark
    /// (`TRAME-UI-221`). A thread without a cell marks nothing.
    pub fn on_sheet_comments(&mut self, threads: &[crate::message::CellThread]) {
        let mut marks: Vec<CellPos> = threads
            .iter()
            .filter(|thread| !thread.state.is_resolved())
            .filter_map(|thread| thread.at)
            .collect();
        marks.sort_unstable_by_key(|at| (at.row, at.col));
        marks.dedup();
        self.comment_marks = marks;
    }

    /// Merge a `ViewportData` batch into the local cache.
    ///
    /// Older responses (stale version) are silently dropped.
    ///
    /// The top row stays where it is, whatever height moved above it. After a
    /// jump alone, the heights of the rows it reached may push its cell under
    /// the edge. The scroll then follows it, and the request to send comes
    /// back (`TRAME-UI-274`).
    pub fn on_viewport_data(&mut self, update: TrameEvent) -> Option<TrameCommand> {
        let TrameEvent::ViewportData {
            version,
            row_start,
            col_start,
            cells,
            col_widths,
            row_heights,
            frozen,
            filtered,
        } = update
        else {
            return None;
        };
        if version < self.accepted_version {
            return None;
        }
        self.accepted_version = version;
        self.adopt_frozen(&frozen);
        self.filtered_col = filtered;
        // Adopt the per-axis metrics for the covered window (absolute keys). Only
        // a non-default entry is stored. A column/row reset to the default drops
        // out of the map, so it falls back to the uniform metric
        // (`trame-resize`).
        for (col, w) in Span::<Col>::from_len(col_start, Len::<Col>::of(col_widths.len()))
            .into_iter()
            .zip(&col_widths)
        {
            if *w != COL_WIDTH {
                self.col_widths.insert(col, *w);
            } else {
                self.col_widths.remove(&col);
            }
        }
        let mut settled = true;
        for (row, h) in Span::<Row>::from_len(row_start, Len::<Row>::of(row_heights.len()))
            .into_iter()
            .zip(&row_heights)
        {
            settled &= !self.adopt_height(row, *h);
        }
        for cell in cells {
            // Authoritative value supersedes the optimistic one: the cell is no
            // longer dirty, and any prior error is resolved unless re-reported.
            let at = CellPos::new(cell.row, cell.col);
            self.dirty_cells.remove(&at);
            self.formula_errors.remove(&at);
            self.cell_cache.insert(at, CellData::from(cell));
        }
        self.rebuild_hidden_rows();
        let revealed = self.revealed?;
        if settled {
            self.revealed = None;
        }
        self.scroll_to_include(revealed)
            .then(|| self.scroll_viewport_cmd())
    }

    /// Keep the height `h` of `row`, or nothing for the default one. Returns
    /// `true` when the row moved.
    fn adopt_height(&mut self, row: Pos<Row>, h: Px<Doc>) -> bool {
        if h == ROW_HEIGHT {
            self.row_heights.remove(&row).is_some()
        } else {
            self.row_heights.insert(row, h) != Some(h)
        }
    }

    /// Adopt the frozen pane an answer carries and the sizes of its frozen
    /// lines. Then move the scroll origin out of the frozen bands
    /// (`TRAME-UI-193`).
    fn adopt_frozen(&mut self, frozen: &crate::message::FrozenView) {
        self.frozen = frozen.pane;
        for (row, h) in
            Span::<Row>::from_len(Pos::<Row>::ZERO, Len::<Row>::of(frozen.row_heights.len()))
                .into_iter()
                .zip(&frozen.row_heights)
        {
            self.adopt_height(row, *h);
        }
        for (col, w) in
            Span::<Col>::from_len(Pos::<Col>::ZERO, Len::<Col>::of(frozen.col_widths.len()))
                .into_iter()
                .zip(&frozen.col_widths)
        {
            if *w != COL_WIDTH {
                self.col_widths.insert(col, *w);
            } else {
                self.col_widths.remove(&col);
            }
        }
        self.top_row = self.top_row.max(self.frozen.rows.as_end());
        self.left_col = self.left_col.max(self.frozen.cols.as_end());
    }

    /// Whether `at` lies in a frozen band of the window `window`. A band is
    /// the frozen rows over its columns, the frozen columns over its rows, or
    /// the corner of both. A scroll keeps such a cell (`TRAME-UI-192`).
    fn in_frozen_band(&self, window: CellRect, at: CellPos) -> bool {
        let row_frozen = at.row < self.frozen.rows.as_end();
        let col_frozen = at.col < self.frozen.cols.as_end();
        let rows = at.row >= window.top_left.row && at.row <= window.bottom_right.row;
        let cols = at.col >= window.top_left.col && at.col <= window.bottom_right.col;
        (row_frozen && (cols || col_frozen)) || (col_frozen && rows)
    }

    /// Recompute [`Self::hidden_rows`] (sorted, deduped) from the `is_filtered`
    /// flag of the cached cells. Called whenever the cache changes (a viewport
    /// batch arrived, or rows were evicted on scroll). The flag is row-level, so
    /// any cached cell of a row is authoritative for it.
    pub(super) fn rebuild_hidden_rows(&mut self) {
        let mut rows: Vec<Pos<Row>> = self
            .cell_cache
            .iter()
            .filter(|(_, c)| c.is_filtered == crate::message::RowFilter::Filtered)
            .map(|(at, _)| at.row)
            .collect();
        rows.sort_unstable();
        rows.dedup();
        self.hidden_rows = rows;
    }

    /// True if `row` is collapsed by the active shared filter.
    pub fn is_row_hidden(&self, row: Pos<Row>) -> bool {
        self.hidden_rows.binary_search(&row).is_ok()
    }

    /// Signed count of *visible* row slots between [`top_row`](Self::top_row) and
    /// `row`. That is the vertical offset (in `ROW_HEIGHT` units) where `row` is
    /// drawn once filtered rows are collapsed out. Mirrors
    /// `GridLayout::visible_offset`.
    pub fn visible_offset(&self, row: Pos<Row>) -> Delta<Row> {
        let (lo, hi) = (row.min(self.top_row), row.max(self.top_row));
        let hidden = self
            .hidden_rows
            .iter()
            .filter(|&&r| r >= lo && r < hi)
            .count();
        let slots = Delta::<Row>::from_len(hi.len_from(lo).saturating_sub(Len::<Row>::of(hidden)));
        if row >= self.top_row {
            slots
        } else {
            slots.reversed()
        }
    }

    /// The absolute grid row drawn at visible slot `slot` from the top of the
    /// viewport (skipping hidden rows). Saturates at the last grid row.
    pub fn row_at_slot(&self, slot: Len<Row>) -> Pos<Row> {
        let mut row = self.top_row;
        let mut seen = Len::<Row>::ZERO;
        while row < TOTAL_ROWS.as_end() {
            if !self.is_row_hidden(row) {
                if seen == slot {
                    return row;
                }
                seen += Len::<Row>::ONE;
            }
            row = row.next();
        }
        LAST_ROW
    }

    /// The next visible row at or after `row` (skips a run of hidden rows). Used
    /// by vertical navigation so the caret never lands on a collapsed row.
    pub fn next_visible_row(&self, row: Pos<Row>) -> Pos<Row> {
        let mut r = row;
        while r < LAST_ROW && self.is_row_hidden(r) {
            r = r.next();
        }
        r
    }

    /// The previous visible row at or before `row` (skips a run of hidden rows).
    pub fn prev_visible_row(&self, row: Pos<Row>) -> Pos<Row> {
        let mut r = row;
        while self.is_row_hidden(r)
            && let Some(prev) = r.prev()
        {
            r = prev;
        }
        r
    }

    /// Walk back from `from` until `n` visible rows have been passed, returning
    /// the resulting row (saturating at 0). Used to place a row on the bottom
    /// viewport slot when scrolling it into view under an active filter.
    fn nth_visible_row_back(&self, from: Pos<Row>, n: Len<Row>) -> Pos<Row> {
        let mut r = from;
        let mut counted = Len::<Row>::ZERO;
        while counted < n
            && let Some(prev) = r.prev()
        {
            r = prev;
            if !self.is_row_hidden(r) {
                counted += Len::<Row>::ONE;
            }
        }
        r
    }
}
