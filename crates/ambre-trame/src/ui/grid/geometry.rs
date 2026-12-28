// ambre-trame/src/ui/grid/geometry.rs
// TrameUiState: pixel/axis geometry, hit-testing, merge and fill-handle rectangles.

use super::*;
use crate::logic::formula::text::CellText;
use crate::message::Selected;
use crate::{COL_WIDTH, ROW_HEIGHT};
use ambre_core::index::{Pos, Span};
use ambre_core::{Doc, Point, Px, Surface, View};

use super::{in_view, on_grid};
use ambre_core::Flag as _;
use ambre_draw::HitTest;
use ambre_draw::kinetic::EdgeSpeed;

/// The cell under a canvas point (`UI-THREAD-001`): the grid's geometry
/// answers, through [`TrameUiState::cell_at`].
impl HitTest for TrameUiState {
    type Target = CellPos;

    fn hit_test(&self, at: Point<Px<View>>) -> Option<CellPos> {
        self.cell_at(at)
    }
}

impl TrameUiState {
    /// Record a formula evaluation failure for `at`. The cell renders with a
    /// corner error marker until a valid `ViewportData` value clears it.
    pub fn set_formula_error(&mut self, at: CellPos) {
        self.dirty_cells.remove(&at);
        self.formula_errors.insert(at);
    }

    /// Optimistically set a cell's text after a local edit commit, preserving
    /// its formatting. Keeps the local view in sync without a Logic round-trip
    /// (the CRDT echo would only re-confirm what we already show).
    pub fn set_cell_text(&mut self, at: CellPos, text: String) {
        let entry = self.cell_cache.entry(at).or_default();
        // `text` here is the raw buffer. For a formula we cannot evaluate it on
        // the UI thread, so the displayed result stays blank until the next
        // ViewportData carries the computed value. Never echo the formula
        // source as its own result. For a plain literal, raw == display.
        let is_formula = text.starts_with('=');
        entry.raw = CellText::<DisplayForm>::new(text.clone());
        // A literal the engine would read as a number aligns as one until the
        // pack confirms it.
        let is_number = !is_formula && crate::logic::formula::types::finite_number(&text).is_some();
        entry.numeric = crate::message::CellValueKind::from_bool(is_number);
        // The text is the one typed, with no format on it, so it narrows as
        // a number in General does.
        entry.overwide = if is_number {
            crate::message::Overwide::Round
        } else {
            crate::message::Overwide::Cut
        };
        entry.text = if is_formula { String::new() } else { text };
        // The shown value is now optimistic: a formula awaits recompute, and a
        // literal awaits the CRDT echo. Either way the prior error is stale.
        self.formula_errors.remove(&at);
        self.dirty_cells.insert(at);
    }

    /// Mint the next monotonic command version (shared with the viewport
    /// request). Used by commands that carry a `version` for echo ordering, for example
    /// [`TrameCommand::ResizeCol`].
    pub fn bump_version(&mut self) -> ambre_core::Seq<ambre_bus::ViewportVersion> {
        let v = self.next_version;
        self.next_version = self.next_version.next();
        v
    }

    /// The document length `len` on the grid surface, scaled by the current
    /// [`zoom`](Self::zoom).
    pub fn scaled(&self, len: Px<Doc>) -> Px<Surface> {
        Px::<Surface>::new(f64::from(len.get()) * self.zoom.get())
    }

    /// The document length that `len` on the grid surface shows at the
    /// current [`zoom`](Self::zoom): the inverse of [`scaled`](Self::scaled).
    pub fn unscaled(&self, len: Px<Surface>) -> Px<Doc> {
        Px::<Doc>::new((len.get() / self.zoom.get()) as f32)
    }

    /// Width (logical px) of column `col`: its resized entry, else [`COL_WIDTH`].
    pub fn col_width_of(&self, col: Pos<Col>) -> Px<Surface> {
        self.scaled(self.col_widths.get(&col).copied().unwrap_or(COL_WIDTH))
    }

    /// Height (logical px) of row `row`: its resized entry, else [`ROW_HEIGHT`].
    pub fn row_height_of(&self, row: Pos<Row>) -> Px<Surface> {
        self.scaled(self.row_heights.get(&row).copied().unwrap_or(ROW_HEIGHT))
    }

    /// Width (logical px) of the fixed row-number strip on the left, scaled by
    /// the current [`zoom`](Self::zoom). The header strips zoom with the grid.
    /// The strip fits the number of the lowest row it shows, and never takes
    /// less than [`HEADER_WIDTH`] (`TRAME-UI-198`). A hidden strip takes no
    /// width (`CHROME-276`).
    pub fn header_w(&self) -> Px<Surface> {
        match self.headers {
            HeaderStrips::Shown => (self.scaled(crate::HEADER_DIGIT)
                * crate::logic::document::columns::row_label(self.lowest_shown_row()).len() as f64
                + self.scaled(HEADER_PAD_X) * 2.0)
                .max(HEADER_WIDTH * self.zoom.get()),
            HeaderStrips::Hidden => Px::<Surface>::ZERO,
        }
    }

    /// The lowest row whose band starts above the bottom of the grid: the
    /// frozen rows, then the rows from the scroll origin, hidden rows skipped.
    /// Mirrors the walk of [`row_at_y`](Self::row_at_y).
    fn lowest_shown_row(&self) -> Pos<Row> {
        let bottom = self.grid_bottom();
        let frozen = self.frozen.rows.span();
        let scrolled = Span::<Row>::new(self.top_row, TOTAL_ROWS.as_end());
        let mut top = self.header_h();
        let mut lowest = self.top_row;
        for row in frozen
            .into_iter()
            .chain(scrolled)
            .filter(|r| !self.is_row_hidden(*r))
        {
            if top >= bottom {
                break;
            }
            lowest = row;
            top += self.row_height_of(row);
        }
        lowest
    }

    /// Height (logical px) of the fixed column-letter strip on top, scaled by
    /// the current [`zoom`](Self::zoom).
    /// A hidden strip takes no height (`CHROME-276`).
    pub fn header_h(&self) -> Px<Surface> {
        match self.headers {
            HeaderStrips::Shown => HEADER_HEIGHT * self.zoom.get(),
            HeaderStrips::Hidden => Px::<Surface>::ZERO,
        }
    }

    /// Width of the frozen columns, drawn right of the row strip whatever the
    /// scroll (`TRAME-UI-192`).
    pub fn frozen_w(&self) -> Px<Surface> {
        self.frozen
            .cols
            .span()
            .into_iter()
            .map(|c| self.col_width_of(c))
            .sum()
    }

    /// Height of the frozen rows a filter leaves shown, drawn under the
    /// column strip whatever the scroll (`TRAME-UI-192`).
    pub fn frozen_h(&self) -> Px<Surface> {
        self.frozen
            .rows
            .span()
            .into_iter()
            .filter(|&r| !self.is_row_hidden(r))
            .map(|r| self.row_height_of(r))
            .sum()
    }

    /// X of column `col`'s left edge relative to the canvas. A frozen column
    /// sums the widths from the first column. Any other sums them from
    /// [`left_col`](Self::left_col), right of the frozen band. So a column
    /// scrolled under the band yields a value left of its edge (callers clip).
    pub fn col_x(&self, col: Pos<Col>) -> Px<Surface> {
        if col < self.frozen.cols.as_end() {
            return Span::<Col>::new(Pos::<Col>::ZERO, col)
                .into_iter()
                .fold(self.header_w(), |x, c| x + self.col_width_of(c));
        }
        let mut x = self.header_w() + self.frozen_w();
        if col >= self.left_col {
            for c in Span::<Col>::new(self.left_col, col) {
                x += self.col_width_of(c);
            }
        } else {
            for c in Span::<Col>::new(col, self.left_col) {
                x -= self.col_width_of(c);
            }
        }
        x
    }

    /// Y of row `row`'s top edge relative to the canvas, summing the *visible*
    /// rows' variable heights (collapsing hidden rows, `trame-shared-filter`).
    /// A frozen row sums them from the first row, any other from
    /// [`top_row`](Self::top_row), under the frozen band. Mirrors
    /// `GridLayout::row_top`.
    pub fn row_y(&self, row: Pos<Row>) -> Px<Surface> {
        let shown = |r: &Pos<Row>| !self.is_row_hidden(*r);
        if row < self.frozen.rows.as_end() {
            return Span::<Row>::new(Pos::<Row>::ZERO, row)
                .into_iter()
                .filter(shown)
                .fold(self.header_h(), |y, r| y + self.row_height_of(r));
        }
        let mut y = self.header_h() + self.frozen_h();
        if row >= self.top_row {
            for r in Span::<Row>::new(self.top_row, row)
                .into_iter()
                .filter(shown)
            {
                y += self.row_height_of(r);
            }
        } else {
            for r in Span::<Row>::new(row, self.top_row)
                .into_iter()
                .filter(shown)
            {
                y -= self.row_height_of(r);
            }
        }
        y
    }

    /// Absolute grid column whose band contains logical `x` (>= the row
    /// header strip), walking the frozen columns, then the variable widths
    /// from the scroll origin. Used by a whole-axis drag, where the pointer
    /// may be below the header strip. `None` left of the grid.
    pub fn col_at_x(&self, x: Px<View>) -> Option<Pos<Col>> {
        let px = on_grid(x);
        if px < self.header_w() {
            return None;
        }
        let frozen = self.frozen.cols.span();
        let scrolled = Span::<Col>::new(self.left_col, TOTAL_COLS.as_end());
        let mut cx = self.header_w();
        for col in frozen.into_iter().chain(scrolled) {
            let w = self.col_width_of(col);
            if px < cx + w {
                return Some(col);
            }
            cx += w;
        }
        None
    }

    /// Insertion slot for a column reorder drop at logical `x`: the column
    /// index the grabbed column would land *before*. It snaps to the nearer
    /// vertical boundary: the left edge of the column under the cursor, or the
    /// next one past its midpoint. That last option keeps the final position
    /// reachable. `None` left of the grid. The returned index may equal the
    /// column count (drop at the end).
    pub fn col_drop_slot(&self, x: Px<View>) -> Option<Pos<Col>> {
        let col = self.col_at_x(x)?;
        let px = on_grid(x);
        let mid = self.col_x(col) + self.col_width_of(col) / 2.0;
        Some(if px >= mid { col.next() } else { col })
    }

    /// Insertion slot for a row reorder drop at logical `y`: the row index
    /// the grabbed row would land *above*. It snaps to the nearer horizontal
    /// boundary. Row analogue of [`col_drop_slot`](Self::col_drop_slot).
    pub fn row_drop_slot(&self, y: Px<View>) -> Option<Pos<Row>> {
        let row = self.row_at_y(y)?;
        let py = on_grid(y);
        let mid = self.row_y(row) + self.row_height_of(row) / 2.0;
        Some(if py >= mid { row.next() } else { row })
    }

    /// Absolute *visible* grid row whose band contains logical `y` (>= the
    /// column header strip). It walks the frozen rows, then the variable
    /// heights from the scroll origin, and skips hidden rows. `None` above
    /// the grid.
    pub fn row_at_y(&self, y: Px<View>) -> Option<Pos<Row>> {
        let py = on_grid(y);
        if py < self.header_h() {
            return None;
        }
        let frozen = self.frozen.rows.span();
        let scrolled = Span::<Row>::new(self.top_row, TOTAL_ROWS.as_end());
        let mut cy = self.header_h();
        for row in frozen.into_iter().chain(scrolled) {
            if !self.is_row_hidden(row) {
                let h = self.row_height_of(row);
                if py < cy + h {
                    return Some(row);
                }
                cy += h;
            }
        }
        None
    }

    /// The cell a held drag points at: the cell under `at`, or the
    /// nearest edge cell when the pointer has left the cell area. A drag past
    /// an edge keeps reaching the cells the scroll brings in.
    pub fn drag_cell_at(&self, at: Point<Px<View>>) -> Option<CellPos> {
        let last_pixel = Px::<Surface>::new(1.0);
        let x = on_grid(at.x).clamp(
            self.header_w(),
            (self.canvas_width - last_pixel).max(self.header_w()),
        );
        let y = on_grid(at.y).clamp(
            self.header_h(),
            (self.grid_bottom() - last_pixel).max(self.header_h()),
        );
        self.cell_at(Point::new(in_view(x), in_view(y)))
    }

    /// The speed a drag held at `at` scrolls the grid at, in logical
    /// pixels per millisecond on each axis (`KINETIC-007`). Each edge is the
    /// cell area's, past the header strips; zero away from them.
    pub fn edge_scroll_speed(&self, at: Point<Px<View>>) -> (EdgeSpeed, EdgeSpeed) {
        let (x, y) = (on_grid(at.x), on_grid(at.y));
        let (left, top) = (self.header_w(), self.header_h());
        // Both are measured from the cell area's corner, inside one view.
        let at = |offset: Px<Surface>, extent: Px<Surface>| {
            EdgeSpeed::at(
                offset.in_view(Px::<Surface>::ZERO),
                extent.in_view(Px::<Surface>::ZERO),
            )
        };
        (
            at(x - left, self.canvas_width - left),
            at(y - top, self.grid_bottom() - top),
        )
    }

    /// The cell at logical pixel `at`, or `None` if the point is in a
    /// header strip or past the grid bounds. Inverse of `cell_pixel_rect`.
    pub fn cell_at(&self, at: Point<Px<View>>) -> Option<CellPos> {
        let (x, y) = (on_grid(at.x), on_grid(at.y));
        let cells_top = self.header_h();
        if x < self.header_w() || y < cells_top {
            return None;
        }
        if x >= self.canvas_width || y >= self.grid_bottom() {
            return None;
        }
        // Walk the frozen band, then the variable sizes from the scroll
        // origin, skipping the rows a filter hides (`TRAME-UI-192`).
        let col = self.col_at_x(at.x)?;
        let row = self.row_at_y(at.y)?;
        Some(CellPos::new(row, col))
    }

    /// Resolve a pointer at logical `at` to a header zone
    /// (`trame-headers`), or `None` when the point is over the grid body (not a
    /// header strip). The resize bands (a +/- [`RESIZE_BAND`] zone around a
    /// boundary) take priority over the body so a grab on the edge resizes rather
    /// than selects. Variable-metric aware (walks the per-axis widths/heights).
    pub fn header_hit(&self, at: Point<Px<View>>) -> Option<HeaderHit> {
        let (x, y) = (on_grid(at.x), on_grid(at.y));
        let in_col_strip = (Px::<Surface>::ZERO..self.header_h()).contains(&y);
        let in_row_strip = (Px::<Surface>::ZERO..self.header_w()).contains(&x);
        // Top-left corner -> select-all.
        if in_col_strip && in_row_strip {
            return Some(HeaderHit::Corner);
        }
        // Column header strip (top): resolve the column under x, with its right
        // border arming a resize.
        if in_col_strip && x >= self.header_w() && x < self.canvas_width {
            let mut cx = self.header_w();
            for col in Span::<Col>::new(self.left_col, TOTAL_COLS.as_end()) {
                let right = cx + self.col_width_of(col);
                // Boundary band: the top sliver hosts the inline "+" insert
                // (insert left of the next column); the rest arms a resize.
                if (x - right).abs() <= RESIZE_BAND {
                    return Some(if y < self.header_h() * 0.5 {
                        HeaderHit::ColInsert(col.next())
                    } else {
                        HeaderHit::ColBorder(col)
                    });
                }
                if x < right {
                    return Some(HeaderHit::ColBody(col));
                }
                cx = right;
            }
            return None;
        }
        // Row header strip (left): resolve the visible row under y, with its
        // bottom border arming a resize.
        if in_row_strip && y >= self.header_h() && y < self.grid_bottom() {
            let mut cy = self.header_h();
            for row in Span::<Row>::new(self.top_row, TOTAL_ROWS.as_end()) {
                if self.is_row_hidden(row) {
                    continue;
                }
                let bottom = cy + self.row_height_of(row);
                if (y - bottom).abs() <= RESIZE_BAND {
                    return Some(if x < self.header_w() * 0.5 {
                        HeaderHit::RowInsert(row.next())
                    } else {
                        HeaderHit::RowBorder(row)
                    });
                }
                if y < bottom {
                    return Some(HeaderHit::RowBody(row));
                }
                cy = bottom;
            }
            return None;
        }
        None
    }

    /// The merged block `at` falls inside, its master at the top-left.
    ///
    /// A covered cell carries no back-reference to its master, so this scans the
    /// cached merge masters. The cache is bounded to the viewport + padding, so
    /// the scan is cheap. The master itself resolves to its own block.
    pub fn merge_master_at(&self, at: CellPos) -> Option<CellRect> {
        self.cell_cache.iter().find_map(|(&master, c)| {
            let block = c.merge_span?.block_at(master);
            block.contains(at).then_some(block)
        })
    }

    /// Screen pixel rect of the merged block the active cell belongs
    /// to. `None` when the active cell is not merged (or scrolled out). Lets the
    /// overlay draw the active-cell border around the whole merge.
    pub fn active_merge_rect(&self) -> Option<ambre_draw::Rect> {
        self.range_pixel_rect(self.merge_master_at(self.active_cell())?)
    }

    /// The left and top edges of the pane that draws `at`. A frozen line
    /// starts at the header strip, and a line that scrolls at the far edge
    /// of the frozen band. Nothing of `at` is drawn before them.
    fn pane_edges(&self, at: CellPos) -> (Px<Surface>, Px<Surface>) {
        let left = if at.col < self.frozen.cols.as_end() {
            self.header_w()
        } else {
            self.header_w() + self.frozen_w()
        };
        let top = if at.row < self.frozen.rows.as_end() {
            self.header_h()
        } else {
            self.header_h() + self.frozen_h()
        };
        (left, top)
    }

    /// Screen pixel rect of cell `at` relative to the top-left
    /// corner of the canvas. `None` if the cell is outside the visible area.
    pub fn cell_pixel_rect(&self, at: CellPos) -> Option<ambre_draw::Rect> {
        let CellPos { row, col } = at;
        // A collapsed (filtered) row is not drawn at all.
        if self.is_row_hidden(row) {
            return None;
        }
        // Variable-metric edges; the helpers handle a cell left/above the
        // viewport (negative offset) and collapse over hidden rows.
        let (left, cells_top) = self.pane_edges(at);
        let x = self.col_x(col);
        let y = self.row_y(row);
        let cw = self.col_width_of(col);
        let rh = self.row_height_of(row);

        if x + cw <= left || x >= self.canvas_width {
            return None;
        }
        if y + rh <= cells_top || y >= self.grid_bottom() {
            return None;
        }
        // A cell scrolled partly under a frozen band shows its part past the
        // band alone (`TRAME-UI-192`).
        Some(ambre_draw::Rect::new(
            x.max(left).get(),
            y.max(cells_top).get(),
            (x + cw).get(),
            (y + rh).get(),
        ))
    }

    /// Screen pixel rect covering the cells of `rect`, clipped to
    /// the scrollable grid area. The clip never reaches under a header strip or
    /// the tab strip. Returns `None` if the range is entirely outside the
    /// visible area. Used to fill / outline a multi-cell selection.
    pub fn range_pixel_rect(&self, rect: CellRect) -> Option<ambre_draw::Rect> {
        let (first, last) = (rect.top_left, rect.bottom_right);
        let (left, cells_top) = self.pane_edges(first);
        // Unclipped edges (signed: the range may start left/above the viewport).
        // Row edges are in collapsed (visible-row) space. The top is the first
        // row's slot; the bottom is one slot past the last *visible* row of the
        // range. A range straddling hidden rows therefore shrinks to its visible
        // height.
        let x_left = self.col_x(first.col);
        let x_right = self.col_x(last.col) + self.col_width_of(last.col);
        let y_top = self.row_y(first.row);
        // Bottom edge: just below the last row if it is visible, else its own
        // top (its successors have already collapsed up onto it).
        let y_bot = self.row_y(last.row)
            + if self.is_row_hidden(last.row) {
                Px::<Surface>::ZERO
            } else {
                self.row_height_of(last.row)
            };

        // Clip to the visible cell area.
        let cx1 = x_left.max(left);
        let cx2 = x_right.min(self.canvas_width);
        let cy1 = y_top.max(cells_top);
        let cy2 = y_bot.min(self.grid_bottom());
        if cx2 <= cx1 || cy2 <= cy1 {
            return None;
        }
        Some(ambre_draw::Rect::new(
            cx1.get(),
            cy1.get(),
            cx2.get(),
            cy2.get(),
        ))
    }

    /// Grow `rect` so it fully contains every merged block it intersects. A merge
    /// is one logical cell (`trame-cell-merges`), so a selection touching part of
    /// a block must cover the whole block. That holds for drawing: the drag reads
    /// as selecting the merge at once, not cell by cell. It holds for the
    /// autofill handle too, which is anchored on the block's extent corner.
    /// Iterates to a fixpoint because expanding onto one merge can bring a
    /// neighbouring one into range. Scans the cached merge masters (bounded to
    /// the viewport, so it is cheap).
    pub fn expand_to_merges(&self, rect: CellRect) -> CellRect {
        let mut rect = rect;
        loop {
            let mut grew = false;
            for (&master, data) in &self.cell_cache {
                let Some(span) = data.merge_span else {
                    continue;
                };
                let block = span.block_at(master);
                if block.overlaps(rect) {
                    let grown = rect.union(block);
                    if grown != rect {
                        rect = grown;
                        grew = true;
                    }
                }
            }
            if !grew {
                return rect;
            }
        }
    }

    /// The fill granularity of an autofill source `bounds` (`trame-autofill`).
    /// When the source is tiled by equal merged blocks (one block or a uniform
    /// grid of identically sized merges), returns the span. The drag then snaps
    /// block by block and the release re-merges each tile (Excel behaviour).
    /// Otherwise [`MergeSpan::CELL`] keeps the plain per-cell fill. A source
    /// that mixes merges of different sizes or a merge with extra cells is not
    /// block-aligned and falls back to [`MergeSpan::CELL`].
    pub fn fill_source_block(&self, bounds: CellRect) -> MergeSpan {
        let rect = self.expand_to_merges(bounds);
        let Some(block) = self
            .cell_cache
            .get(&rect.top_left)
            .and_then(|d| d.merge_span)
        else {
            return MergeSpan::CELL;
        };
        let (rows, cols) = (block.rows.get().max(1), block.cols.get().max(1));
        if !rect.row_count().get().is_multiple_of(rows)
            || !rect.col_count().get().is_multiple_of(cols)
        {
            return MergeSpan::CELL;
        }
        for top in rect.rows().into_iter().step_by(rows as usize) {
            for left in rect.cols().into_iter().step_by(cols as usize) {
                let span = self
                    .cell_cache
                    .get(&CellPos::new(top, left))
                    .and_then(|d| d.merge_span);
                if span != Some(block) {
                    return MergeSpan::CELL;
                }
            }
        }
        block
    }

    /// The selection rectangles to draw/operate on, each expanded to whole
    /// merges (see [`expand_to_merges`](Self::expand_to_merges)). Mirrors
    /// [`Selection::rects`] but merge-aware.
    pub fn selection_rects(&self) -> Vec<CellRect> {
        self.selection
            .rects()
            .map(|r| self.expand_to_merges(r))
            .collect()
    }

    /// Screen pixel rect of the autofill handle: a small square
    /// centred on the bottom-right corner of the selection (`trame-autofill`).
    /// When the selection's corner falls in a merge, the handle anchors on the
    /// block's extent corner so it hugs the whole block. `None` when that corner
    /// cell is scrolled out of view.
    pub fn fill_handle_rect(&self) -> Option<ambre_draw::Rect> {
        // Whole lines have no far corner to drag (`TRAME-UI-340`).
        let Selected::Cells(live) = self.selection.selected() else {
            return None;
        };
        let corner = self.expand_to_merges(live).bottom_right;
        let cell = self.cell_pixel_rect(corner)?;
        let s = FILL_HANDLE_SIZE.get();
        let (x0, y0) = (cell.x1 - s / 2.0, cell.y1 - s / 2.0);
        Some(ambre_draw::Rect::new(x0, y0, x0 + s, y0 + s))
    }

    /// True if `at` (logical px) hits the fill handle, with a small tolerance
    /// margin so the ~7px square is easy to grab.
    pub fn fill_handle_at(&self, at: Point<Px<View>>) -> bool {
        let (x, y) = (f64::from(at.x.get()), f64::from(at.y.get()));
        self.fill_handle_rect().is_some_and(|handle| {
            let m = 2.0;
            x >= handle.x0 - m && x <= handle.x1 + m && y >= handle.y0 - m && y <= handle.y1 + m
        })
    }

    /// Excel-style "current region" around the active cell (`trame-shared-filter`):
    /// the contiguous rectangle of non-empty cells. It grows one line at a time
    /// until the bordering row/column is fully empty. Resolved from the viewport
    /// `cell_cache` (cells beyond the cache read as empty -- acceptable for the
    /// always-on autofilter affordance, which only draws on visible cells). Returns
    /// the absolute rectangle; `None` when the active cell is an isolated empty
    /// cell (no block to filter).
    pub fn current_region(&self) -> Option<CellRect> {
        let non_empty = |at: CellPos| self.cell_cache.get(&at).is_some_and(|d| !d.text.is_empty());
        let active = self.active_cell();
        let mut rect = CellRect::cell(active);
        loop {
            let mut grew = false;
            if let Some(above) = rect.top_left.row.prev()
                && rect
                    .cols()
                    .into_iter()
                    .any(|c| non_empty(CellPos::new(above, c)))
            {
                rect.top_left.row = above;
                grew = true;
            }
            let below = rect.bottom_right.row.next();
            if rect
                .cols()
                .into_iter()
                .any(|c| non_empty(CellPos::new(below, c)))
            {
                rect.bottom_right.row = below;
                grew = true;
            }
            if let Some(left) = rect.top_left.col.prev()
                && rect
                    .rows()
                    .into_iter()
                    .any(|r| non_empty(CellPos::new(r, left)))
            {
                rect.top_left.col = left;
                grew = true;
            }
            let right = rect.bottom_right.col.next();
            if rect
                .rows()
                .into_iter()
                .any(|r| non_empty(CellPos::new(r, right)))
            {
                rect.bottom_right.col = right;
                grew = true;
            }
            if !grew {
                break;
            }
        }
        if rect.is_single_cell() && !non_empty(active) {
            return None;
        }
        Some(rect)
    }

    /// The block whose first row carries the filter buttons. It is the data
    /// block around the active cell, while the sheet filters one of its
    /// columns. `None` with no filter, so a sheet nobody filtered draws no
    /// button (`TRAME-FEAT-027`).
    pub fn filter_band(&self) -> Option<CellRect> {
        let col = self.filtered_col?;
        self.current_region()
            .filter(|region| region.cols().into_iter().any(|c| c == col))
    }

    /// Screen pixel rect of the autofilter button of cell `at`, a
    /// cell of the current region's header row (`trame-shared-filter`). It is a
    /// small square hugging the right edge of the cell. `None` when that cell is
    /// hidden or scrolled out of view.
    pub fn filter_button_rect(&self, at: CellPos) -> Option<ambre_draw::Rect> {
        let cell = self.cell_pixel_rect(at)?;
        let (x, y, w, h) = (cell.x0, cell.y0, cell.width(), cell.height());
        // Scale the button with the grid zoom so it tracks the cell (which is
        // already zoom-scaled via `cell_pixel_rect`); clamp to the cell height.
        let s = (FILTER_BUTTON_SIZE.get() * self.zoom.get())
            .min(h - 2.0)
            .max(0.0);
        let bx = x + w - s - 1.0;
        let by = y + (h - s) / 2.0;
        Some(ambre_draw::Rect::new(bx, by, bx + s, by + s))
    }

    /// Hit-test the autofilter button row: returns the header cell of the
    /// button under `at` (logical px), with a small tolerance margin. `None`
    /// when no button is hit (or no current region exists).
    pub fn filter_button_at(&self, at: Point<Px<View>>) -> Option<CellPos> {
        let (x, y) = (f64::from(at.x.get()), f64::from(at.y.get()));
        let region = self.filter_band()?;
        let band_row = region.top_left.row;
        region.cols().into_iter().find_map(|col| {
            let at = CellPos::new(band_row, col);
            self.filter_button_rect(at).and_then(|b| {
                let m = 2.0;
                (x >= b.x0 - m && x <= b.x1 + m && y >= b.y0 - m && y <= b.y1 + m).then_some(at)
            })
        })
    }

    /// Screen pixel rect of the arrow of a list cell: the square of a filter
    /// button, at the right edge of the active cell (`TRAME-UI-246`). `None`
    /// when no list rule covers the active cell, or the cell is out of view.
    pub fn list_button_rect(&self) -> Option<ambre_draw::Rect> {
        if self.list_arrow != crate::message::ListArrow::Shown {
            return None;
        }
        self.filter_button_rect(self.active_cell())
    }

    /// Whether `at` (logical px) falls on the arrow of a list cell. The margin
    /// is wider than a filter button's, so a finger finds the arrow.
    pub fn list_button_at(&self, at: Point<Px<View>>) -> bool {
        let (x, y) = (f64::from(at.x.get()), f64::from(at.y.get()));
        self.list_button_rect().is_some_and(|b| {
            let m = 4.0;
            x >= b.x0 - m && x <= b.x1 + m && y >= b.y0 - m && y <= b.y1 + m
        })
    }
}
