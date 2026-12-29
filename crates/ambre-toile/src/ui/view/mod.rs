// ambre-toile/src/ui/view/mod.rs
// ============================================================================
// ToileView: the Toile app's `AppView` variant. It owns the local view state
// (camera, selection, active tool, last DisplayViewport) and the UI<->Logic
// queues. It exposes the inherent driver methods the `FrameHost` dispatches
// every frame (`ambre-app/src/host`). Those methods are update, plan_repaint,
// paint_content, paint_overlay, resize, handle_input, clipboard and
// set_document.
//
// Mirrors `ambre_trame::ui::TrameView` but with a true world<->screen camera
// (`ViewportTransform`) instead of a virtual-scroll grid. Holds NO document data
// -- every mutation leaves as a `ToileCommand`; the board lives in `LoroDoc` on
// the Logic thread (`toile-board-rendering`).
// ============================================================================

#[cfg(any(test, target_arch = "wasm32"))]
use super::PanelState;
#[cfg(target_arch = "wasm32")]
use super::comments::CommentIntent;
use super::comments::{self, CommentDraft};
#[cfg(target_arch = "wasm32")]
use super::deck::{self, DeckIntent};
use super::edit::{EditIntent, EditTarget, InlineEditor};
use super::embed;
use super::hit::hit_topmost;
use super::kinetic::FingerRole;
use super::label;
use super::link::{self, LinkAction};
use super::presence::{PeerCursors, PresenceSender};
use super::present::Transition;
use super::reactions;
use super::render::{self, Marks, Scene};
use super::show::{Laser, ShowAction, Swipe};
use super::stage::{
    Glide, Stage, grid_cells, grid_hit, paint_grid, paint_laser_dot, paint_stage, stage_window,
};
use super::tool::{
    GestureCursor, PressMode, Preview, Tool, ToolMachine, ToolOutcome, resolve_group_target,
    world_rect_to_screen,
};
use super::viewport::ViewportTransform;
use super::walk::BoardWalk;
use crate::logic::animate::AnimatedElement;
use crate::logic::body_merge::merge_body;
use crate::logic::text_merge::merge_text;
#[cfg(any(test, target_arch = "wasm32"))]
use crate::message::CommentAnchor;
use crate::message::{
    Body, DisplayConnector, DisplayElement, DisplayGeom, DisplayNode, DisplayViewport,
    ElementCreation, ElementKind, End, LinkTarget, MediaResolution, PresencePayload, PresentMode,
    StatsRequestKind, TextPaste, ToileCommand, ToileError, ToileEvent, Viewport,
};
use ambre_bus::interop::InteropAnswer;
use ambre_bus::{Feed, LogicCommand, LossyOutcome, Outbox, Port, SendOutcome, UiEvent};
use ambre_canvas::{
    BusyLevel, BusyPublisher, ContentRepaint, FrameStats, InputEvent, LayerRepaint,
    NoticePublisher, PerfPublisher, PerfSnapshot, PointerButton, RepaintPlan, TextCache, TextInput,
    Theme, ThemeControl, WHEEL_LINE, WheelDelta,
};
use ambre_commands::{ClipboardWrite, FunctionKey, Key, KeyChar, ModifierKeys};
use ambre_core::Flags;
use ambre_core::hash::{HashMap, HashSet};
use ambre_core::id::{Connector, Document, Element, Id, Thread};
use ambre_core::{Board, Css, Px, Vector, View};
#[cfg(any(test, target_arch = "wasm32"))]
use ambre_core::{Commands, StaticKey};
use ambre_draw::kinetic::Release;
use ambre_draw::{Consumed, FontContext, Point, Rect, Vec2};
use std::cell::Cell;
// The child modules reach these modules of `ui` as `super::grid` and the like.
use super::{a11y, grid, hit, kinetic, menu, palette, present, tool, viewport, walk};
#[cfg(any(test, target_arch = "wasm32"))]
use super::{floatbar, menu_bar, style};
#[cfg(target_arch = "wasm32")]
use super::{interop, panel, status};
use ambre_core::{Instant, PageLoad};
// Context-menu bridge (`toile-menus`): the DOM `ContextMenu` reads the
// published selection scope and writes back the chosen `StaticKey<Commands>`. Both ends
// are leptos signals, so the handles and their access traits are wasm-only.
use ambre_bus::PasteSource;
#[cfg(target_arch = "wasm32")]
use leptos::prelude::{GetUntracked, RwSignal, Set, Update, UpdateUntracked};
pub use state::ToileView;
#[cfg(target_arch = "wasm32")]
pub use wiring::ToileSignals;
pub use wiring::ToileWiring;

/// The bridges to the chrome: context menu, style surfaces and zoom.
mod bridge;
/// A new chart, and the picture of one.
#[cfg(any(test, target_arch = "wasm32"))]
mod chart_commands;
/// The value of the mark of a chart under the pointer.
mod charts;
/// The commands of the context menu and the keyboard.
mod commands;
/// The driver methods the frame host calls each frame, and their constants.
mod driver;
/// The inline text editor.
mod editor;
/// The nested documents and web pages on the board.
mod embeds;
/// The commands the view sends, and its presence.
mod emit;
/// The bridges of import, export, links, clipboard and document switch.
mod exchange;
/// The paste on the bare board, and what the view does with its answers.
mod foreign_paste;
/// The driver methods `AppView` dispatches every frame.
mod frame;
/// The wheel, touch and tool input.
mod input;
/// The intake of the Logic thread's events.
mod intake;
/// The keyboard input.
mod keys;
/// The creation in flight, held on screen and ahead of the input until it lands.
mod landing;
/// The bridges to the comments panel and the deck panel.
mod panels;
/// The fields of `ToileView`.
mod state;
/// The wiring of a view and its constructor.
mod wiring;

#[cfg(all(test, not(target_arch = "wasm32")))]
use driver::MENU_AT;
pub use driver::PointerMode;

#[cfg(any(test, target_arch = "wasm32"))]
use super::arrow;
use driver::CARET_BLINK_PERIOD;
use driver::EDIT_LOST;
use driver::LIVE_STROKE_TAIL;
#[cfg(any(test, target_arch = "wasm32"))]
use driver::NO_FRAME_CONTAINS;
#[cfg(any(test, target_arch = "wasm32"))]
use driver::NO_FRAME_HOLDS;
#[cfg(any(test, target_arch = "wasm32"))]
use driver::NO_TEXT_HERE;
#[cfg(any(test, target_arch = "wasm32"))]
use driver::NOTHING_TO_ZOOM;
use driver::NUDGE_LARGE;
use driver::NUDGE_SMALL;
use driver::NudgeSize;
use driver::WheelDevice;
use driver::doc_point;
use driver::on_screen;
use driver::send_session;
use driver::trigger_download;
use driver::view_point;
use driver::wheel_device;
#[cfg(any(test, target_arch = "wasm32"))]
use driver::{NO_ARROW, NO_LINES, NO_SHAPES};

#[cfg(target_arch = "wasm32")]
use driver::canvas_client_offset;
#[cfg(target_arch = "wasm32")]
use driver::wall_clock;
