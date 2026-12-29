//! The four entry points the launcher calls on Toile. They give the document
//! type, the label of its landing button, its key bindings and the glyph of a
//! command.

use ambre_bus::DocType;
use ambre_chrome::Checked;
use ambre_chrome::commands::Keymap;
use ambre_commands::{TitleWords, words};
use ambre_core::{Availability, Board, Commands, Flag as _, Scale, StaticKey, View};
use leptos::prelude::{Callback, Get as _, RwSignal, With as _};

use super::icons;
use crate::ui::Tool;
use crate::ui::grid::BoardLook;
use crate::ui::menu::CtxScope;
use crate::ui::view::PointerMode;
use crate::ui::{arrow, menu_bar, palette};

/// What the answers of the page of a board read.
#[derive(Clone, Copy)]
pub struct Reads {
    /// What the view last published of the selection.
    pub scope: RwSignal<CtxScope>,
    pub history: super::Toggles,
    pub tool: RwSignal<Tool>,
    pub zoom: RwSignal<Scale<Board, View>>,
    /// How the user looks at the board, with the mode of the pointer.
    pub board: RwSignal<BoardLook>,
}

/// What a page of this application offers its user (`CHROME-696`), and why a
/// command is off now (`CHROME-727`). It checks the choice the board already
/// holds (`CHROME-733`).
#[must_use]
pub fn page_access(reads: Reads) -> ambre_chrome::PageAccess {
    let pointer = move |mode| reads.board.with(|board| board.pointer) == mode;
    ambre_chrome::PageAccess::new(crate::ui::commands::READS)
        .with_off(Callback::new(move |id| why_off(reads, id)))
        .with_current(Callback::new(move |id| {
            Some(Checked::from_bool(match id {
                menu_bar::ZOOM_RESET => reads.zoom.get() == Scale::ONE,
                id if arrow::LINES.contains(&id) => {
                    (reads.scope).with(|scope| scope.wire.is_some_and(|wire| wire.holds(id)))
                }
                id if palette::TOOL_COMMANDS.contains(&id) => {
                    palette::command_for_tool(reads.tool.get()) == Some(id)
                }
                // The way the wheel moves the board (`TOILE-UI-588`).
                menu_bar::POINTER_AUTO => pointer(PointerMode::Auto),
                menu_bar::POINTER_MOUSE => pointer(PointerMode::Mouse),
                menu_bar::POINTER_TRACKPAD => pointer(PointerMode::Trackpad),
                _ => return None,
            }))
        }))
}

/// Why the command `id` cannot run now. It tracks what it reads.
fn why_off(reads: Reads, id: StaticKey<Commands>) -> Option<TitleWords> {
    let spent = |step: RwSignal<Availability>| step.get() == Availability::Disabled;
    match id {
        menu_bar::UNDO => {
            spent(reads.history.undo_enabled).then_some(words!("There is nothing to undo"))
        }
        menu_bar::REDO => {
            spent(reads.history.redo_enabled).then_some(words!("There is nothing to redo"))
        }
        _ => reads.scope.with(|scope| scope.why_off(id)),
    }
}

/// The glyph a command of the board declares, resolved to its asset. The
/// context panel, the context bar and the context menu each read this one map
/// (`CHROME-450`).
#[must_use]
pub fn icon_of(command: &ambre_commands::Command) -> Option<icondata::Icon> {
    command.icon.and_then(icons::resolve)
}

/// The document type Toile's landing "new document" button creates.
pub const DOC_TYPE: DocType = DocType::Toile;

/// The label of the landing "new document" button for Toile.
pub fn new_doc_label() -> &'static str {
    ambre_commands::tr!("New Toile")
}

/// Bind the Toile command chords into the launcher keymap. Ctrl+F opens Find,
/// F5 starts the presentation, and the bare-key tool chords (V/P/R/... ->
/// `SetTool`,) switch tools; the remaining board shortcuts (undo/redo, clipboard, nudge, ...) are decoded
/// canvas-side in `ToileView::handle_key` (toile-tools), not here.
///
/// Every chord comes from the registry, which declares what each affordance
/// announces. Only these two families are routed through the keymap. Binding the
/// board chords here too would decode them twice, once here and once on the
/// canvas (`ambre-spec-commands.md` section 5).
pub fn bind_keys(keymap: &mut Keymap) {
    crate::ui::commands::bind_routed_keys(keymap);
    crate::ui::palette::bind_tool_keys(keymap);
}
