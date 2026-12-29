// ambre-app/src/host/prose/mod.rs
// ============================================================================
// The Prose view on the canvas (`features/ambre-spec-prose-page-rendering.md`).
//
// A thin host over `ambre_prose::ui::state::ProseUiState`. It drains the Logic->UI
// channel into that state, fills the page palette from the theme tokens, and
// paints the pages. The layout arrives computed and shaped (`PROSE-UI-006`):
// nothing here lays text out. The five figures go to the shared status bar
// slot (`PROSE-FEAT-040`); Prose builds no bar of its own (`PROSE-FEAT-123`).
//
// Keys, presses and typed text are translated into `ProseInput` and handed to
// the state, with the one send path (`PROSE-UI-002`). That path is the lossless
// outbox Toile and Trame send their edits through (`BUS-011`). The draft is shaped here,
// on this thread's font context, and nothing else is (`PROSE-UI-134`).
//
// The comment panel and the suggestion popover are DOM chrome (`PROSE-UI-050`,
// `PROSE-UI-052`). The view publishes where they go, in CSS pixels, and drains
// what they ask for once a frame. The format bar is the same. The view
// publishes where it goes and what its controls report. It drains the
// formatting id a control or a chord left in its signal (`PROSE-UI-056`).
// ============================================================================

use ambre_bus::PasteSource;
use ambre_canvas::{BusyLevel, InputEvent};
use ambre_chrome::commands::{ClipboardWrite, Key, ModifierKeys};
use ambre_core::{Instant, PageLoad};
use ambre_core::{Point, Px, View};
use ambre_draw::Consumed;
pub use ambre_prose::chrome::ProseSignals;
use ambre_prose::ui::input::{ProseInput, ProseKey};
use ambre_prose::ui::probe::Dispatch;
use ambre_prose::ui::state::send_edit;
use leptos::prelude::*;

/// The download of a file the Logic thread wrote.
mod download;
/// The input of the view: keys, presses, typed text, the clipboard, a drop.
mod input;
/// The page palette of the view, read from the theme tokens.
mod palette;
/// The Prose view and its wiring.
mod view;
/// The headers and the footers, the name of the document and its date.
mod view_band;
/// The handle beside a block: its drag and its menu.
mod view_handle;
/// The headings list: what it shows, and what a press of it asks for.
mod view_headings;

pub(crate) use view::canvas_origin;
pub use view::{ProseView, ProseWiring};
