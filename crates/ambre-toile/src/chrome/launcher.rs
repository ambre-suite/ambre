//! The four entry points the launcher calls on Toile. They give the document
//! type, the label of its landing button, its key bindings and the glyph of a
//! command.

use ambre_bus::DocType;
use ambre_chrome::commands::Keymap;

use super::icons;

/// What a page of this application offers its user (`CHROME-696`).
#[must_use]
pub fn page_access() -> ambre_chrome::PageAccess {
    ambre_chrome::PageAccess::new(crate::ui::commands::READS)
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
