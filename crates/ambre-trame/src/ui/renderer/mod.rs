// ambre-trame/src/ui/renderer.rs
// ============================================================================
// Trame grid renderer -- UI Thread.
//
// Split into two layers to support dirty-rect rendering:
//
//   draw_cells (CELLS layer, persistent offscreen):
//       white bg + pending bg + received-cell fills + grid lines + cell text.
//       Either full-canvas redraw or strip-only (during scroll), controlled by
//       the `strip_rect` argument.
//
//   draw_overlay (OVERLAY layer, swapchain):
//       column/row header backgrounds + active tints + separator lines
//       + active cell border + column/row header labels + on-canvas HUD.
//
// The orchestrator (`TrameView::plan_repaint`, driven by the launcher's FrameHost)
// detects what changed since the previous frame and selects the appropriate
// combination:
//   - Full repaint:      draw_cells(strip=None) + draw_overlay
//   - Pure scroll:       draw_cells(strip=Some(strip_rect)) + draw_overlay
//   - Overlay-only diff: draw_overlay
// ============================================================================

use ambre_core::{Px, Surface};
use ambre_draw::{Clock, Color, DrawSurface, FontContext, Rect};

use ambre_canvas::Palette;

use super::TrameUiState;
use super::grid::{self, COL_WIDTH, CellEditor, ROW_HEIGHT};
use crate::render::{self, BODY_SIZE, CELL_PAD_X, GridLayout, TextPen};

// The rendering entry points are split by layer. The shared layout, stats and
// helpers reach the submodules through the glob mesh of this file.
/// The cells layer: full, scroll and reuse repaint of the persistent grid.
mod cells;
/// The frames and the names of the collaborators.
mod colleagues;
/// What the objects over the cells hide of the marks of the cells.
mod covered;
/// The inline cell editor, on the shared text editor core.
mod edit;
/// The charts over the cells, and the marks of the selected one.
mod floating;
/// The screen layout of the grid, and the cells a repaint strip covers.
mod layout;
/// The overlay layer: headers, selection, marching ants, badges, filter buttons.
mod overlay;
/// The frames of the cells an open formula reads.
mod references;
/// The timings of the phases of one frame.
mod stats;

pub use cells::draw_cells;
pub(crate) use cells::{Pane, sheet_axes};
pub use edit::{draw_edit, edit_origin, lay_edit};
pub(crate) use floating::chart_inks;
pub use floating::draw_floating;
use layout::{CellSpan, DIRTY_VEIL_ALPHA, ERROR_MARK_SIZE, rows_cols_in_strip, screen_layout};
pub(crate) use overlay::draw_fill_handle;
pub use overlay::draw_overlay;
pub(crate) use references::draw_references;
pub use stats::DrawStats;
// Exposed to the test module (which calls it as `super::lu_funnel_polyline`).
#[cfg(test)]
use overlay::lu_funnel_polyline;

/// The unit tests of the grid renderer.
#[cfg(test)]
mod tests;
