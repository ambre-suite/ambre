// ambre-trame/src/ui/grid.rs
// ============================================================================
// Trame virtual-scroll grid state -- UI Thread side.
//
// Tracks the active cell, the scroll position (top-left of the visible area),
// and a local cache of received DisplayCells. The cache is keyed by (row, col)
// and grows as the Logic thread responds to ScrollViewport requests.
//
// Arrow key presses call `move_cursor()`, which returns a `TrameCommand` to
// send to the Logic thread whenever the visible range changes.
// ============================================================================

use crate::logic::hash::{HashMap, HashSet};
use ambre_core::{Doc, Px, Surface};

use crate::logic::formula::text::DisplayForm;
use crate::{
    CellPos, CellRect, Col, LAST_COL, LAST_ROW, MergeSpan, Row, TOTAL_COLS, TOTAL_ROWS,
    TrameCommand, TrameEvent,
};

// The `impl TrameUiState` block is split across `state`, `cursor`, `viewport`
// and `geometry`. Each reaches the types, consts and helpers here through
// `use super::*`.
/// The cell data the view caches, and the in-cell editor.
mod cell;
/// The active cell, the selection and the cursor moves of the grid state.
mod cursor;
/// The cells carried along when a peer moves the lines.
mod follow;
/// The pixel and axis geometry, the hit tests, and the merge and fill-handle rects.
mod geometry;
/// What a pointer hits: a header, a resize band, a context-menu scope.
mod hit;
/// The sizes of the grid chrome, its look, and the grid-to-view conversion.
mod look;
/// The selection: its rectangles, its band shape, and a cursor move.
mod selection;
/// The grid state the UI thread owns: construction, resize and zoom.
mod state;
/// The scroll, the viewport requests and the viewport data of the grid state.
mod viewport;

/// The unit tests of the grid state.
#[cfg(test)]
mod tests;

pub use crate::{
    COL_WIDTH, MAX_COL_WIDTH, MAX_ROW_HEIGHT, MIN_COL_WIDTH, MIN_ROW_HEIGHT, ROW_HEIGHT,
};
pub use cell::{CellData, CellEditor};
pub(crate) use follow::LinesMoved;
pub use hit::{CtxScope, HeaderHit, MenuLink, MenuScope, ResizePreview};
pub use look::{
    FILL_HANDLE_SIZE, FILTER_BUTTON_SIZE, GridLook, HEADER_HEIGHT, HEADER_PAD_X, HEADER_WIDTH,
    HeaderStrips, RESIZE_BAND,
};
use look::{PADDING_COLS, PADDING_ROWS};
pub(crate) use look::{in_view, on_grid};
pub use selection::{AxisPos, CursorMove, SelKind, Selection};
pub use state::TrameUiState;
