// ambre-toile/src/ui/mod.rs
// ============================================================================
// Toile UI thread (toile-board-rendering). This is the `ui` module of the
// `ambre-toile` app crate. It consumes the culled `DisplayViewport` produced by
// the Logic thread and paints it through the shared `WgpuSurface` (from
// `ambre-canvas`). It turns pointer / keyboard input into `ToileCommand`s. It
// owns no CRDT state and never touches `LoroDoc` -- the same seam as Trame's
// `ui` module.
//
// Phase 0 (core standalone) covers the camera (`viewport`), the adaptive grid,
// exact hit-testing (`hit`) and the Select tool state machine (`tool`). It also
// covers the content walk (`render`), and the `ToileView` that drives them each
// frame (`view`).
// ============================================================================

/// What a screen reader hears of the board.
pub mod a11y;
/// The selection of an arrow, which is no element.
pub mod arrow;
/// The entries of the floating bar, as plain values.
pub mod bar_entries;
/// The changes a burst of the style panel holds back.
pub mod burst_form_state;
/// The chart the panel shows, and the write each press makes.
pub mod chart_panel;
/// The form state of the table of values of a chart.
pub mod chart_table_form_state;
/// The three ways to make one shape of several.
pub mod combine;
/// The command registry: one command per affordance.
pub mod commands;
/// The form state of the correction of a comment.
pub mod comment_edit_form_state;
/// The comment pins and the pure model of the comments panel.
pub mod comments;
/// The pure model of the deck panel.
pub mod deck;
/// The inline text editor of a sticky note or a text element.
pub mod edit;
/// The looks of a body under edit, which follow its letters.
mod edit_body;
/// The nested Ambre documents and web pages on the board.
pub mod embed;
/// The view half of Find on the board.
pub mod find;
/// The pure model and the placement of the floating selection toolbar.
pub mod floatbar;
/// The adaptive magnetic grid.
pub mod grid;
/// The exact hit test of an element.
pub mod hit;
/// What the board accepts from the file system.
pub mod interop;
/// The board on the shared kinetic scroll.
pub mod kinetic;
/// The caption of a connector: its place, its box and its hit test.
pub mod label;
/// What the Layout section shows of a frame.
pub mod layout;
/// Following a link on an element.
pub mod link;
/// The link and the reactions of the selection.
pub mod marks;
/// The commands and the selection scope of the context menu.
pub mod menu;
/// The board commands that no context-menu entry carries.
pub mod menu_bar;
/// The commands of the tool palette.
pub mod palette;
/// What the context panel shows, and what the context bar repeats.
pub mod panel;
/// What a paste on the bare board lands, and the moment right after it.
mod paste;
/// The overlay of the other users on the board.
pub mod presence;
/// The pure core of a presentation transition.
pub mod present;
/// The pure model of the presenter overlay panel.
pub mod presenter;
/// The overlay of the reaction badges.
pub mod reactions;
/// The screen passes of the board.
pub mod render;
/// Which pictures on screen paint their stored file.
pub mod sharp;
/// The pure model of the show: its keys, its grid, its blank screen and its swipe.
pub mod show;
/// The slide number before a frame's title, on the board.
pub(crate) mod slide_badge;
/// The stage of the show: the slide clipped to its frame, in a letterbox.
pub mod stage;
/// The pure model of the selection status bar.
pub mod status;
/// The pure model of the style inspector.
pub mod style;
/// The clipboard of a copy inside a text under edit.
mod text_clip;
/// What a press on a control of a text writes.
pub mod text_press;
/// What the controls of a text show.
pub mod text_shown;
/// The tool state machine.
pub mod tool;
/// `ToileView`, the view state and the bridge to the Logic thread.
pub mod view;
/// The world-to-screen camera of the UI thread.
pub mod viewport;
/// The board walk that the screen and the page both draw.
pub mod walk;
/// Why a command cannot run on the selection as it stands.
pub mod why_off;

pub use tool::Tool;
#[cfg(target_arch = "wasm32")]
pub use view::ToileSignals;
pub use view::{ToileView, ToileWiring};
pub use viewport::ViewportTransform;

/// Whether a side panel is open.
mod side_panel;
pub use side_panel::PanelState;
