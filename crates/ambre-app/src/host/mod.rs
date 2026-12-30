// ambre-app/src/host.rs
// ============================================================================
// UI Thread frame DRIVER -- the launcher-owned half of the canvas runtime.
//
//   AppView      the CLOSED registry of per-app views (one variant per document
//                type: `Trame(TrameView)`, future `Prose(ProseView)`, ...). It
//                names the concrete app views, so it must live downstream of the
//                app crates: here, in the launcher. Not in `ambre-canvas`, which
//                is upstream of them. A closed enum naming `TrameView` upstream
//                would cycle (ambre-spec-architecture.md).
//
//   FrameHost    drives one `AppView` across the GPU and the rAF loop. It owns
//                the `ambre_canvas::GpuState`, measures timings, encodes the
//                layers from the view's `RepaintPlan`, presents the swapchain,
//                and paints the fatal terminal screen.
//
//   run_with     UI-thread entry: build the view, install GPU, start the rAF
//                loop, and wire the DOM input/resize listeners to the host.
//   DocSwitcher  route-driven document swap handle (SPA navigation).
//
// `ambre-canvas` keeps the GPU PRIMITIVES (`GpuState`, `bootstrap_gpu`,
// `RafControl`, `start_raf_loop`, the quad/glyph pipeline) and the GPU-agnostic
// value types (`RepaintPlan`/`FrameStats`/`InputEvent`). This module composes
// them around the typed `AppView`.
//
// wasm32-only (the whole launcher is): web_sys glue + wgpu surface present.
// ============================================================================

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

use ambre_bus::{DocType, PasteSource};
use ambre_canvas::{
    ContentRepaint, DensityWatch, FATAL_BACKDROP, FrameStats, GpuState, InputEvent, Layer,
    LayerRepaint, Phases, RafControl, RepaintPlan, SurfaceSize, TextInput, Tick, WgpuSurface,
    bootstrap_gpu, drive_frame, fatal_message, paint_fatal, size_backing_store, start_raf_loop,
};
use ambre_chrome::commands::ClipboardWrite;
use ambre_core::id::{Document, Element, Id};
use ambre_core::{CanvasCss, Canvases, Device, Px, StaticKey, View};
use ambre_draw::{Consumed, DrawSurface, Point, Size};
use ambre_logic::app::LogicCommand;
use ambre_toile::ui::embed::VisibleEmbed;

// FrameHost and `run_with` live in sibling modules; each reaches the shared
// types (AppView, DocSwitcher, helpers) via `use super::*`, which the private
// imports below feed.
/// The canvas cells beside the content canvas.
mod cell;
/// The child views a board draws inside its embeds.
mod children;
/// The clipboard formats, their transport and the async write.
mod clipboard;
/// The picture a copy promises the clipboard before its pixels exist.
mod copied_picture;
/// The DOM reads of the host: the pointer offset, the width, the editable target.
mod dom;
/// The frame host: one view driven across the GPU and the rAF loop.
mod frame;
/// The opening of a web address in a fresh tab.
mod links;
/// The page side of a Murmure message region.
mod murmure;
/// The input of a page while its document opens.
mod opening;
/// The pastes whose clipboard read is under way, and a paste that cannot be served.
mod paste;
/// The pictures a paste reads beside its text.
pub(crate) mod picture;
/// The listeners on the transparent text pipe.
mod pipe;
/// The keystroke latency probes and the page clock.
mod probe;
/// The Prose view on the canvas.
mod prose;
/// The UI-thread entry that wires the canvas, the pipe and the listeners.
mod run;
/// The closed registry of views and the document switcher.
mod view;
/// The sandboxed frames behind the web embeds of a board.
mod web_embed;

pub(crate) use probe::{PageClock, mark, now};

pub use ambre_murmure::ui::view::{MurmureView, THREAD_CANVAS};
pub(crate) use frame::send_faces;
pub use frame::{FrameHost, MakeChild};
pub use murmure::{DraftKeeper, page_reads};
pub use paste::PasteWiring;
pub(crate) use prose::canvas_origin;
pub use prose::{ProseSignals, ProseView, ProseWiring};

use ambre_bus::{Ms, TimeSpan};
pub(crate) use clipboard::{
    ClipClaim, ClipboardFormat, ClipboardPaste, base64_decode, base64_encode,
};
#[cfg(test)]
use clipboard::{Published, WebTypes, clipboard_item, publish, publish_item};
pub use dom::TouchPhase;
#[cfg(test)]
pub(crate) use dom::desktop_in;
use dom::is_other_editable;
pub(crate) use dom::offset_of;
pub(crate) use dom::window_width_signal;
pub(crate) use links::{
    copy_address, message_link_in, open_address, open_murmure_tab, open_presenter_window,
};
#[cfg(test)]
pub(crate) use pipe::wire_pipe;
pub use run::run_with;
#[cfg(test)]
pub(crate) use run::{doc_switcher, watch_size};
pub use view::{AppView, DocSwitcher};
pub(crate) use web_embed::{embed_account, forget_choices};

// -- Tests (wasm tier) -------------------------------------------------------
// Pure helpers only (base64 transport codec + the FPS sliding window). The crate
// is `#![cfg(target_arch = "wasm32")]`, so these run under the wasm target via
// the `wasm-bindgen-test-runner` (node, no DOM). See ambre-spec-testing.md.
/// The unit tests of this module.
#[cfg(test)]
mod tests;
