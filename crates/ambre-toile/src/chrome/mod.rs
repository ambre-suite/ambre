// ambre-toile/src/chrome/mod.rs
// ============================================================================
// Toile-SPECIFIC chrome (ambre-spec-architecture.md: per-app chrome lives in
// the app crate, NOT the launcher). Built on the app-agnostic `ambre-chrome`
// toolkit, like `ambre-trame::chrome`. Phase 1 ships the Find panel;
// the tool palette, context menu and status bar land alongside their roadmap
// items.
//
// Wasm-only (leptos CSR + DOM), so it is scoped to the wasm32 target and never
// compiled into host logic / render tests. The pure find helpers it relies on
// (`ui::find`) stay in the always-compiled `ui` module so they are host-tested.
// ============================================================================

/// The three choosers: a web embed, a document embed and a link.
mod choosers;
pub use choosers::{DocChoice, ToileChoosers};
/// The panel over a selected chart.
mod chart_panel;
/// The table of values of a chart.
mod chart_table;
/// The four combinations of shapes.
mod combine;
/// The inbound event mirror that keeps the Undo and Redo affordances current.
mod commands;
/// The comments panel and the drop composer.
mod comments;
/// The deck panel, the surface that builds a presentation.
mod deck;
/// The editing chrome, mounted only while the board is not presenting.
mod editing;
/// The Layout section of the panel.
mod layout;
pub use editing::EditingSurfaces;
/// What the panel and the bar share over the selected arrows.
mod arrow;
/// The Find panel, opened by Ctrl+F.
mod find;
/// The floating selection toolbar that follows the selection.
mod floatbar;
/// The command handler: what each Toile command means.
mod handler;
pub use handler::{ToileDialogs, ToileHandler, import_dropped_file};
/// The entries of the right-click context menu.
mod menu;
/// The user-facing notifications an event raises.
mod notify;
pub use notify::notify_event;
/// The creation bar of the board.
mod palette;
/// The control bar of the show.
mod presenter;
/// The presenter view, in a window of its own.
mod presenter_view;

/// What the chrome learns from the events, and what its panels ask of the board.
mod relay;
/// The picture of one slide, in the presenter view and the slide panel.
mod slide_picture;
pub use relay::{ToileIntent, ToileRelay};
/// The selection status bar along the bottom edge.
mod status;
/// The board's sections of the context panel.
mod style;
/// The controls of a text, which the panel and the bar share.
mod text_controls;

pub use commands::{COMMANDS, FILE_MENU, Toggles, init_command_states, mirror_event};

pub use comments::{CommentComposer, CommentsPanel};
pub use deck::DeckPanel;

// The deck panel's pure model (the label and the three order edits) is
// host-tested in `ui::deck`; the launcher names it through `toile_chrome`.
pub use crate::ui::deck::{DeckIntent, DeckSignals, Move as DeckMove};
pub use crate::ui::show::{Laser, ShowBar, ShowIntent};

// What the board reads from the file system is pure and host-tested in
// `ui::interop`. The shell asks the board rather than holding a format list of
// its own (`toile-import-export`).
pub use crate::message::AddressError;
pub use crate::ui::embed::{EmbedTarget, PlacedEmbed};
pub use crate::ui::interop::{DroppedFile, IMPORT_ACCEPT, accepts as accepts_file};
pub use crate::ui::link::{LinkEdit, ShellNav};
pub use find::BoardFind;

// The pins, the pick, the badge and the panel's filter are pure and host-tested
// in `ui::comments` (like `ui::find`); the launcher names them through
// `toile_chrome`.
pub use crate::ui::comments::{CommentDraft, CommentIntent, CommentSignals, ThreadFilter};
pub use floatbar::{SelectionToolbar, quick_entries, quick_focus};
pub use menu::context_entries_for;
/// The emoji of the user on the selection, and its link.
mod marks;
pub use marks::quick_reactions;
/// The asset of each glyph a command of the board declares.
mod icons;
/// The entry points the launcher calls on Toile.
mod launcher;
pub use launcher::{DOC_TYPE, Reads, bind_keys, icon_of, new_doc_label, page_access};

pub use palette::{ToolPalette, creation_run};
pub use presenter::{FollowAgain, FollowChip, PresentSplit, PresenterPanel, live_title};
pub use presenter_view::{PresenterRemote, PresenterScreen, PresenterView};
pub use status::StatusBar;
use status::pointer_checked;

// The presenter panel's pure model (counter + notes diff) is host-tested in
// `ui::presenter`, like `ui::find`. Re-export it so the launcher and tests
// name it through `toile_chrome`.
pub use crate::ui::presenter::{PresenterIntent, notes_delta, slide_counter_label};
pub use style::{ToilePanelSignals, toile_panel};

// The inspector's pure model is host-tested in `ui::style` (like `ui::status` /
// `ui::palette`); re-export it so the launcher names it through `toile_chrome`.
pub use crate::ui::style::StyleModel;

// The status-bar aggregates model is pure and host-tested in `ui::status`
// (like `ui::find`); re-export it so the launcher names it through `toile_chrome`.
pub use crate::ui::status::SelStats;

// The floating selection toolbar's model + single-field style payload are pure
// and host-tested in `ui::floatbar` (like `ui::status` / `ui::style`); the
// launcher names them through `toile_chrome`.
pub use crate::ui::floatbar::FloatBar;

// The tool palette's command surface is pure and host-tested in
// `ui::palette`, like `ui::find` / `ui::menu`. The launcher consumes it
// through these re-exports, so it only ever imports from `toile_chrome`.
pub use crate::ui::palette::{
    TOOL_COMMANDS, TOOL_CONNECTOR, TOOL_DRAW, TOOL_HAND, TOOL_PEN, TOOL_SELECT, TOOL_SHAPE,
    TOOL_STICKY, TOOL_TEXT, tool_for_command,
};

pub use crate::ui::commands::PALETTE;
pub use crate::ui::find::FIND;
pub use crate::ui::menu_bar::{
    EMBED_DOC, EMBED_WEB, IMPORT_FILE, INSERT_PICTURE, LINK_CLEAR, LINK_SET, REDO,
    SAVE_SEALED_FILE, UNDO,
};
