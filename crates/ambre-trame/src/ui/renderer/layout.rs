//! The screen layout of the grid, and the cells a repaint strip covers.

use crate::render::GridLayout;
use crate::ui::TrameUiState;
use crate::ui::grid::{COL_WIDTH, ROW_HEIGHT};
use crate::{CellPos, Col, LAST_COL, LAST_ROW, Row, TOTAL_COLS, TOTAL_ROWS};
use ambre_core::index::Span;
use ambre_core::{Px, Surface};
use ambre_draw::Rect;

/// Build the shared [`GridLayout`] for the current screen viewport. Carries the
/// per-axis width/height maps (`trame-resize`) so resized axes reflow; the
/// cell-aligned scroll position is the layout origin.
pub(super) fn screen_layout(state: &TrameUiState) -> GridLayout<'_> {
    GridLayout {
        // Collapse the row axis over filter-hidden rows (`trame-shared-filter`).
        hidden_rows: &state.hidden_rows,
        // Header strips zoom with the grid: pass the already-scaled sizes (the
        // layout multiplies only the content-area metrics by `zoom`).
        header_width: state.header_w(),
        header_height: state.header_h(),
        top: ambre_core::Px::<ambre_core::Surface>::ZERO,
        col_width: COL_WIDTH,
        row_height: ROW_HEIGHT,
        col_widths: &state.col_widths,
        row_heights: &state.row_heights,
        origin_col: state.left_col,
        origin_row: state.top_row,
        frozen_rows: state.frozen.rows,
        frozen_cols: state.frozen.cols,
        width: state.canvas_width,
        // The grid stops above the bottom sheet-tab strip (`trame-sheets`).
        height: state.grid_bottom(),
        total_cols: TOTAL_COLS,
        total_rows: TOTAL_ROWS,
        zoom: state.zoom,
    }
}

/// Opacity of the veil painted over a dirty (awaiting-recompute) cell. The
/// content_bg-coloured veil fades the optimistic value toward the background.
pub(super) const DIRTY_VEIL_ALPHA: f32 = 0.5;

/// Leg length, in logical pixels, of the right-triangle error marker drawn in
/// a cell's top-right corner.
pub(super) const ERROR_MARK_SIZE: Px<Surface> = Px::<Surface>::new(7.0);

/// The half-open rows and columns covering a repaint strip. Bundling both
/// spans keeps the per-cell helpers' argument lists short.
#[derive(Clone, Copy)]
pub(super) struct CellSpan {
    rows: Span<Row>,
    cols: Span<Col>,
}

impl CellSpan {
    /// True when `at` falls inside the span.
    pub(super) fn contains(&self, at: CellPos) -> bool {
        self.rows.contains(at.row) && self.cols.contains(at.col)
    }
}

/// Compute the cell-coordinate range that intersects `strip` in the cell area.
pub(super) fn rows_cols_in_strip(state: &TrameUiState, strip: Rect) -> CellSpan {
    let (x0, x1) = (Px::<Surface>::new(strip.x0), Px::<Surface>::new(strip.x1));
    let (y0, y1) = (Px::<Surface>::new(strip.y0), Px::<Surface>::new(strip.y1));
    let cells_top = state.header_h();
    // Walk the variable column widths from the scroll origin: skip columns wholly
    // left of the strip, then extend until the strip's right edge is covered.
    let mut col_start = state.left_col;
    let mut cx = state.header_w();
    while col_start < LAST_COL && cx + state.col_width_of(col_start) <= x0 {
        cx += state.col_width_of(col_start);
        col_start = col_start.next();
    }
    let mut col_end = col_start;
    let mut ex = cx;
    while col_end < TOTAL_COLS.as_end() && ex < x1 {
        ex += state.col_width_of(col_end);
        col_end = col_end.next();
    }
    let col_end = col_end.min(TOTAL_COLS.as_end());

    // Same walk over the *visible* rows' variable heights (hidden rows take no
    // vertical space; the cell iterator skips them too).
    let mut row_start = state.top_row;
    let mut cy = cells_top;
    while row_start < LAST_ROW {
        if state.is_row_hidden(row_start) {
            row_start = row_start.next();
            continue;
        }
        let h = state.row_height_of(row_start);
        if cy + h <= y0 {
            cy += h;
            row_start = row_start.next();
        } else {
            break;
        }
    }
    let mut row_end = row_start;
    let mut ey = cy;
    while row_end < TOTAL_ROWS.as_end() && ey < y1 {
        if !state.is_row_hidden(row_end) {
            ey += state.row_height_of(row_end);
        }
        row_end = row_end.next();
    }
    let row_end = row_end.min(TOTAL_ROWS.as_end());
    CellSpan {
        rows: Span::<Row>::new(row_start, row_end),
        cols: Span::<Col>::new(col_start, col_end),
    }
}
