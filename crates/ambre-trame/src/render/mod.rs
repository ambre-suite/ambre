// ambre-trame/src/render.rs
// ============================================================================
// Shared, surface-generic rendering primitives for the Trame grid.
//
// These functions are parameterized over the `DrawSurface` trait (defined in
// `ambre-draw`) so the *same* drawing code serves both:
//
//   - the UI thread, via `WgpuSurface` (live GPU rendering), called from
//     `ui::renderer` inside its dirty-rect / layer orchestration;
//   - the Logic thread, via `KrillaSurface` (vector PDF export, lazy-loaded),
//     once the PDF pipeline lands (see `trame-pdf-export`).
//
// Everything here is geometry-driven through `GridLayout` and plain cell data
// (`CellContent`). It knows nothing of scroll state, dirty rects, the HUD, or
// any other screen-only concern. Those live in `ui::renderer`, which composes
// these primitives in the right z-order.
//
// `GridLayout` is uniform-metrics for the MVP: one column width, one row
// height. It therefore stays O(1) over the virtual 100k grid, never
// materializing a per-index offset vector. Variable column widths / row heights
// (resize) will extend `GridLayout` later without changing these primitive
// signatures.
// ============================================================================

use ambre_bus::{CellPos, Col, MergeSpan, Row};
use ambre_canvas::{Palette, TextCache};
use ambre_core::{Px, View};
use ambre_draw::{
    Affine, Alignment, Brush, Color, DrawSurface, FontContext, Layout, ParleyBrush, Point,
    PositionedLayoutItem, Rect,
};

// The renderer is split across submodules by concern. All are re-exported
// below, so call sites keep naming `render::draw_cells_on`,
// `render::GridLayout`, and so on.
/// The cell-body pass.
mod cells;
/// The figures of a chart, and its place on the sheet.
mod chart;
/// The content of a cell, and its colour, alignment and border helpers.
mod content;
/// The actions of the formula bar.
mod formula_bar;
/// The grid lines.
mod grid;
/// The row and column header bands.
mod headers;
/// The `GridLayout` geometry: cell and merge rects, hidden-row collapse.
mod layout;
/// The merged-cell overlays.
mod merges;
/// What a number wider than its room draws.
mod narrow;
/// A picture over the cells.
mod picture;
/// The text sizes and the padding of a cell and a header.
mod sizes;
/// The text drawing and the column labels.
mod text;
/// The sheet walk, which composes the passes in sheet coordinates (`CANVAS-074`).
mod walk;

pub use cells::draw_cells_on;
pub use chart::{ChartFigures, draw_chart_on, lay_object, object_rect};
use content::draw_bar;
pub use content::{
    CellContent, Decoration, Strikethrough, Underline, draw_cell_borders_on, previewed,
};
pub use formula_bar::{CommitDirection, FormulaAction};
pub use grid::draw_grid_lines_on;
pub use headers::{
    CornerHover, HeaderGround, StripMarks, draw_col_headers_on, draw_row_headers_on,
};
pub use layout::GridLayout;
pub use merges::draw_merges_on;
pub use picture::{PictureInks, draw_picture_on};
use sizes::BAR_INSET;
pub use sizes::{BODY_FONT, BODY_SIZE, CELL_PAD_X, HEADER_SIZE, ROW_PAD_Y, cell_font_size};
pub use text::{col_label, draw_layout_runs, draw_layout_runs_decorated, row_label};
pub use walk::{
    Gridlines, SheetAxes, SheetCell, SheetCells, SheetView, SheetWalk, TextPass, TextPen,
};

/// The unit tests of the shared grid rendering.
#[cfg(test)]
mod tests;
