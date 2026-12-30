// ambre-trame/src/ui/view.rs
// ============================================================================
// TrameView -- the Trame per-frame view, a variant of the launcher's closed
// `AppView` registry.
//
// Owns everything that used to live in ambre-app's `UiState`: the grid
// navigation state, the inbound/outbound logic-thread queues, the dirty-rect
// bookkeeping, and the per-frame repaint decision. The launcher's FrameHost
// drives it through `AppView` (update -> plan_repaint -> paint_*), knowing
// nothing about spreadsheets. The driver-facing methods are inherent `pub`
// methods (see the dedicated impl block).
// ============================================================================

use crate::message::{FillMode, TrameCommand, TrameEvent};
use ambre_bus::{LogicCommand, LossyOutcome, Outbox, PasteSource, SendOutcome, UiEvent};
use ambre_canvas::{
    ContentRepaint, FrameStats, InputEvent, LayerRepaint, PerfSnapshot, RepaintPlan, TextCache,
};
use ambre_commands::ClipboardWrite;
use ambre_core::id::{Document, Id};
#[cfg(target_arch = "wasm32")]
use ambre_core::index::Len;
use ambre_draw::{DrawSurface, FontContext, Rect};
#[cfg(target_arch = "wasm32")]
use leptos::prelude::{GetUntracked, Set};

use super::grid::{
    AxisPos, COL_WIDTH, CellEditor, CursorMove, HeaderHit, ROW_HEIGHT, SelKind, Selection,
    TrameUiState,
};
use super::renderer::{self, DrawStats};
use crate::render::{CommitDirection, FormulaAction, TextPass, TextPen};
use crate::{CellPos, CellRect, Col, MergeSpan, Row};

// The `impl TrameView` block is spread across sibling modules. All reach the
// free helpers, consts and types here through `use super::*`.
/// The browser side: the canvas cursor, the download, the focus probe, the announcement.
mod browser;
/// The copy, the cut and the paste of the grid.
mod clipboard;
/// The dispatch of an event from the Logic thread.
mod dispatch;
/// The input while a cell is in edit, and the pointer inside the inline editor.
mod editing;
/// What a pointer and a key do to a chart over the cells.
mod floating;
/// The formula bar as the view sees it for one frame.
mod formula_bar;
/// The document binding, and the update and paint of a frame.
mod frame;
/// The point conversion and the destination of a fill drag.
mod geometry;
/// The navigation by key and pointer, the wheel scroll and the touch pans.
mod input;
/// The resize, the fill and reorder drags, and the axis selection.
mod interact;
/// The construction of the view, and its sends to the Logic thread.
mod lifecycle;
/// The link a cell makes, and its follow through the host.
mod link;
/// The cursor moves, the context menu, and the arming of a resize drag.
mod nav;
/// The functions offered to the name being typed.
mod offering;
/// The marks and the measures on the page performance timeline.
mod perf;
/// The cells an open formula reads, picked on the grid.
mod picking;
/// The files of the pictures over the cells, and the ways one comes in.
mod pictures;
/// The outbound queue: the viewport requests it coalesces, and a refused send.
mod queue;
/// The scroll motion, folded into whole-cell pans of the viewport.
mod scroll;
/// The life of an inline edit session.
mod session;
/// The view of a sheet, a variant of the launcher's `AppView`.
mod state;
/// The chrome signals and the wiring the view shares with the shell.
mod wiring;

// The view as a host test drives it, on a detached pipe and no DOM. The
// browser constructor also takes the chrome signals, so wasm leaves it out.
/// The view driven by a host test.
#[cfg(all(test, not(target_arch = "wasm32")))]
mod view_tests;

/// The unit tests of the view helpers.
#[cfg(test)]
mod tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) use browser::DOWNLOADS;
#[cfg(target_arch = "wasm32")]
use browser::formula_input_focused;
use browser::trigger_download;
pub(crate) use browser::{GridCursor, cell_announcement};
pub(crate) use formula_bar::{BarFocus, FormulaBar, FormulaBarSync};
use geometry::{fill_dest, view_point};
use offering::Offering;
use perf::{PerfMark, PerfMeasure, performance_mark, performance_measure};
use picking::Pick;
pub use pictures::DroppedPictures;
pub(crate) use queue::SendError;
use queue::ViewportQueue;
use state::BLINK_PERIOD;
pub(crate) use state::ScrollOutcome;
use state::{EditMode, EditSeed, WindowRead};
pub use state::{PendingCommit, TrameView};
#[cfg(target_arch = "wasm32")]
pub use wiring::TrameSignals;
pub use wiring::TrameWiring;
