// ambre-toile/src/ui/commands.rs
// ============================================================================
// Toile's command registry: one `Command` per affordance (`ambre-spec-commands.md`,
// UI-THREAD-019).
//
// The identities stay in the module that resolves them: `ui::menu` beside
// `resolve_menu_command`, `ui::menu_bar` beside `menu_bar_edit`, `ui::palette`
// beside `tool_for_command`. This file describes them, that is the label, the icon,
// the chord the affordance announces, the category. Every view reads a word from
// here: the context menu, the menu bar, the tool palette.
//
// The registry carries `StaticKey<Icons>`, a string. `chrome::icons` resolves it to the
// concrete `icondata::Icon`. That keeps `ambre-commands` a leaf with an empty
// dependency table (UI-THREAD-027), and keeps Toile's icon set out of the shared
// crate.
//
// A declared chord is what the affordance announces, not a claim about who routes
// it. Toile binds Ctrl+F and the bare tool letters in the launcher keymap. The
// board chords (undo, redo, clipboard, nudge) are decoded canvas-side in
// `ToileView::handle_key`, and the menu bar displays them. Undo, Redo and the three
// clipboard intents take the chord lists the shared crate declares. The two
// applications then announce the same chords for the same operation, and Ctrl+Y
// redoes on both.
// ============================================================================

use ambre_commands::{
    Command, ExportGlyph, FunctionKey, Home, Key, KeyBinding, KeyChar, Locale, ModifierKeys, shared,
};
use ambre_core::{Categories, Commands, Icons, StaticKey};

use crate::ui::find::FIND;
use crate::ui::menu;
use crate::ui::menu_bar;
use crate::ui::palette;

/// Describe one command per line. A line names its constant and the identity
/// it describes. Its label follows in English, then in French. Its icon, its
/// chord, its category and its home region come last (`CHROME-148`). A line
/// may end with `=> "...", "..."`, the tooltip line of its icon in English
/// then in French (`CHROME-185`). A second label for a command cannot be
/// written without a second line here.
macro_rules! describe {
    (@description) => { None };
    (@description $text:literal, $text_fr:literal) => {
        Some(ambre_commands::TitleWords { en: $text, fr: $text_fr })
    };
    ($($title_fn:ident: $id:expr, $label:literal, $fr:literal, $icon:expr, $chords:expr, $category:expr, $home:ident $(=> $text:literal, $text_fr:literal)?;)*) => {
        /// Every command Toile contributes, described once. Every view of a
        /// command reads its label and its icon here (`UI-THREAD-019`).
        pub const COMMANDS: &[Command] = &[
            $(Command {
                id: $id,
                title: ambre_commands::TitleWords { en: $label, fr: $fr },
                icon: $icon,
                trigger: ambre_commands::Trigger::Chords,
                keybindings: $chords,
                category: $category,
                home: Home::$home,
                description: describe!(@description $($text, $text_fr)?),
            },)*
        ];
    };
}

const CLIPBOARD: StaticKey<Categories> = StaticKey::<Categories>::new("clipboard");
const HISTORY: StaticKey<Categories> = StaticKey::<Categories>::new("history");
const OBJECT: StaticKey<Categories> = StaticKey::<Categories>::new("object");
const REACTION: StaticKey<Categories> = StaticKey::<Categories>::new("reaction");
const SELECTION: StaticKey<Categories> = StaticKey::<Categories>::new("selection");
const VIEW: StaticKey<Categories> = StaticKey::<Categories>::new("view");
/// The tools of the pointer, homed in the creation bar (`CHROME-152`).
const TOOL: StaticKey<Categories> = shared::TOOL;
/// The commands that insert a new object, homed in the creation bar.
const INSERT: StaticKey<Categories> = shared::INSERT;
const PRESENT: StaticKey<Categories> = StaticKey::<Categories>::new("present");
const FIND_REPLACE: StaticKey<Categories> = StaticKey::<Categories>::new("find");
/// Bringing a file onto the board, and taking the board out as one.
const FILE: StaticKey<Categories> = shared::FILE;
const ACCOUNT: StaticKey<Categories> = shared::ACCOUNT;
/// Commands that belong to the application shell rather than the board.
const GENERAL: StaticKey<Categories> = StaticKey::<Categories>::new("general");

/// The Delete accelerator: the bare `Del` key, matching the view's shortcut.
const DEL: KeyBinding = KeyBinding::new(ModifierKeys::NONE, Key::Delete);

/// The chord of Start presentation, the key presentation software binds to
/// a slide show (`TOILE-UI-437`).
const F5: KeyBinding = KeyBinding::new(ModifierKeys::NONE, Key::F(FunctionKey::F5));

/// A bare letter, the de-facto whiteboard tool chord (`toile-tools`).
const fn letter(c: KeyChar) -> KeyBinding {
    KeyBinding::new(ModifierKeys::NONE, Key::Char(c))
}

/// Open the command palette. A UI-only intent the launcher intercepts, and the
/// one command that belongs to no surface: it is the surface
/// (`ambre-spec-chrome.md`, `CHROME-008`).
pub const PALETTE: StaticKey<Commands> = StaticKey::<Commands>::new("toile.palette.open");

// The labels are the ones the chrome shows today. They are the context-menu
// entries of `chrome::menu`, the dropdown rows of `ui::menu_bar`, the zoom
// cluster and the tool buttons of `chrome::palette`. Nine of them were written
// twice, once for the menu bar and once for the right-click menu.
describe! {
    CUT: menu::CUT, "Cut", "Couper", Some(StaticKey::<Icons>::new("content-cut")), shared::CUT_CHORDS, CLIPBOARD, ContextMenu;
    COPY: menu::COPY, "Copy", "Copier", Some(StaticKey::<Icons>::new("content-copy")), shared::COPY_CHORDS, CLIPBOARD, ContextMenu;
    PASTE: menu::PASTE, "Paste", "Coller", Some(StaticKey::<Icons>::new("content-paste")), shared::PASTE_CHORDS, CLIPBOARD, ContextMenu;
    DUPLICATE: menu::DUPLICATE, "Duplicate", "Dupliquer", Some(StaticKey::<Icons>::new("content-duplicate")), &[KeyBinding::primary(KeyChar::D)], CLIPBOARD, ContextPanel;
    GROUP: menu::GROUP, "Group", "Grouper", Some(StaticKey::<Icons>::new("group")), &[KeyBinding::primary(KeyChar::G)], OBJECT, ContextPanel;
    LOCK: menu::LOCK, "Lock", "Verrouiller", Some(StaticKey::<Icons>::new("lock")), &[KeyBinding::primary_shift(KeyChar::L)], OBJECT, ContextPanel;
    ZOOM_IN: menu_bar::ZOOM_IN, "Zoom in", "Zoom avant", Some(StaticKey::<Icons>::new("plus")), &[], VIEW, StatusBar;
    ZOOM_OUT: menu_bar::ZOOM_OUT, "Zoom out", "Zoom arri\u{e8}re", Some(StaticKey::<Icons>::new("minus")), &[], VIEW, StatusBar;
    ZOOM_RESET: menu_bar::ZOOM_RESET, "Zoom to 100%", "Zoom \u{e0} 100\u{a0}%", None, &[], VIEW, StatusBar;
    ZOOM_TO_SELECTION: menu_bar::ZOOM_TO_SELECTION, "Zoom to selection", "Zoomer sur la s\u{e9}lection", Some(StaticKey::<Icons>::new("selection-search")), ZOOM_TO_SELECTION_CHORDS, VIEW, StatusBar;
    GRID: menu_bar::GRID, "Show grid", "Afficher la grille", Some(StaticKey::<Icons>::new("dots-grid")), &[], VIEW, StatusBar;
    IMPORT_FILE: menu_bar::IMPORT_FILE, "Import a file...", "Importer un fichier...", Some(StaticKey::<Icons>::new("file-import-outline")), shared::IMPORT_CHORDS, FILE, AmbreMenu;
    LINK_SET: menu_bar::LINK_SET, "Link...", "Lien...", Some(StaticKey::<Icons>::new("link-variant")), &[], OBJECT, ContextPanel;
    DELETE: menu::DELETE, "Delete", "Supprimer", Some(StaticKey::<Icons>::new("delete")), &[DEL], CLIPBOARD, ContextPanel;
    UNGROUP: menu::UNGROUP, "Ungroup", "Dissocier", Some(StaticKey::<Icons>::new("ungroup")), &[KeyBinding::primary_shift(KeyChar::G)], OBJECT, ContextPanel;
    BRING_FRONT: menu::BRING_FRONT, "Bring to front", "Mettre au premier plan", Some(StaticKey::<Icons>::new("arrange-bring-to-front")), &[KeyBinding::primary_shift(KeyChar::new(']'))], OBJECT, ContextPanel;
    FORWARD: menu::FORWARD, "Bring forward", "Avancer", Some(StaticKey::<Icons>::new("arrange-bring-forward")), &[KeyBinding::primary(KeyChar::new(']'))], OBJECT, ContextPanel;
    BACKWARD: menu::BACKWARD, "Send backward", "Reculer", Some(StaticKey::<Icons>::new("arrange-send-backward")), &[KeyBinding::primary(KeyChar::new('['))], OBJECT, ContextPanel;
    SEND_BACK: menu::SEND_BACK, "Send to back", "Mettre \u{e0} l'arri\u{e8}re-plan", Some(StaticKey::<Icons>::new("arrange-send-to-back")), &[KeyBinding::primary_shift(KeyChar::new('['))], OBJECT, ContextPanel;
    UNLOCK: menu::UNLOCK, "Unlock", "D\u{e9}verrouiller", Some(StaticKey::<Icons>::new("lock-open-variant")), &[], OBJECT, ContextPanel;
    ALIGN_LEFT: menu::ALIGN_LEFT, "Align left", "Aligner \u{e0} gauche", Some(StaticKey::<Icons>::new("align-horizontal-left")), &[], OBJECT, ContextPanel;
    ALIGN_HCENTER: menu::ALIGN_HCENTER, "Align horizontal centres", "Centrer horizontalement", Some(StaticKey::<Icons>::new("align-horizontal-center")), &[], OBJECT, ContextPanel;
    ALIGN_RIGHT: menu::ALIGN_RIGHT, "Align right", "Aligner \u{e0} droite", Some(StaticKey::<Icons>::new("align-horizontal-right")), &[], OBJECT, ContextPanel;
    ALIGN_TOP: menu::ALIGN_TOP, "Align top", "Aligner en haut", Some(StaticKey::<Icons>::new("align-vertical-top")), &[], OBJECT, ContextPanel;
    ALIGN_VCENTER: menu::ALIGN_VCENTER, "Align vertical centres", "Centrer verticalement", Some(StaticKey::<Icons>::new("align-vertical-center")), &[], OBJECT, ContextPanel;
    ALIGN_BOTTOM: menu::ALIGN_BOTTOM, "Align bottom", "Aligner en bas", Some(StaticKey::<Icons>::new("align-vertical-bottom")), &[], OBJECT, ContextPanel;
    DISTRIBUTE_H: menu::DISTRIBUTE_H, "Distribute horizontally", "R\u{e9}partir horizontalement", Some(StaticKey::<Icons>::new("align-horizontal-distribute")), &[], OBJECT, ContextPanel;
    DISTRIBUTE_V: menu::DISTRIBUTE_V, "Distribute vertically", "R\u{e9}partir verticalement", Some(StaticKey::<Icons>::new("align-vertical-distribute")), &[], OBJECT, ContextPanel;
    ADD_TO_FRAME: menu::ADD_TO_FRAME, "Add to frame", "Ajouter au cadre", Some(StaticKey::<Icons>::new("image-frame")), &[], OBJECT, ContextPanel;
    REMOVE_FROM_FRAME: menu::REMOVE_FROM_FRAME, "Remove from frame", "Retirer du cadre", Some(StaticKey::<Icons>::new("selection-drag")), &[], OBJECT, ContextPanel;
    EXPORT_FRAME_PNG: menu::EXPORT_FRAME_PNG, "Export frame as PNG", "Exporter le cadre en PNG", Some(StaticKey::<Icons>::new("file-image-outline")), &[], OBJECT, ContextPanel;
    EDIT_TEXT: menu::EDIT_TEXT, "Text", "Texte", Some(StaticKey::<Icons>::new("format-text")), &[KeyBinding::new(ModifierKeys::NONE, Key::Enter)], OBJECT, ContextPanel => "Edits the text of the shape", "Modifie le texte de la forme";
    SELECT_ALL: menu::SELECT_ALL, "Select all", "Tout s\u{e9}lectionner", Some(StaticKey::<Icons>::new("select-all")), &[KeyBinding::primary(KeyChar::A)], SELECTION, ContextPanel;
    REACT_THUMBSUP: menu::REACT_THUMBSUP, "React: thumbs up", "R\u{e9}agir\u{a0}: pouce lev\u{e9}", Some(StaticKey::<Icons>::new("thumb-up")), &[], REACTION, ContextPanel;
    REACT_HEART: menu::REACT_HEART, "React: heart", "R\u{e9}agir\u{a0}: c\u{153}ur", Some(StaticKey::<Icons>::new("heart")), &[], REACTION, ContextPanel;
    REACT_CHECK: menu::REACT_CHECK, "React: check", "R\u{e9}agir\u{a0}: coche", Some(StaticKey::<Icons>::new("check")), &[], REACTION, ContextPanel;
    REACT_PARTY: menu::REACT_PARTY, "React: celebrate", "R\u{e9}agir\u{a0}: bravo", Some(StaticKey::<Icons>::new("party-popper")), &[], REACTION, ContextPanel;
    REACT_CLEAR: menu::REACT_CLEAR, "Clear my reaction", "Retirer ma r\u{e9}action", Some(StaticKey::<Icons>::new("close")), &[], REACTION, ContextPanel;
    UNDO: menu_bar::UNDO, "Undo", "Annuler", None, shared::UNDO_CHORDS, HISTORY, AmbreMenu;
    REDO: menu_bar::REDO, "Redo", "R\u{e9}tablir", None, shared::REDO_CHORDS, HISTORY, AmbreMenu;
    ZOOM_FIT: menu_bar::ZOOM_FIT, "Fit to window", "Ajuster \u{e0} la fen\u{ea}tre", Some(StaticKey::<Icons>::new("fit-to-screen-outline")), FIT_CHORDS, VIEW, StatusBar;
    POINTER_AUTO: menu_bar::POINTER_AUTO, "Pointer: automatic", "Pointeur\u{a0}: automatique", None, &[], ACCOUNT, AvatarMenu;
    POINTER_MOUSE: menu_bar::POINTER_MOUSE, "Pointer: mouse (wheel zooms)", "Pointeur\u{a0}: souris (la molette zoome)", None, &[], ACCOUNT, AvatarMenu;
    POINTER_TRACKPAD: menu_bar::POINTER_TRACKPAD, "Pointer: trackpad (wheel pans)", "Pointeur\u{a0}: pav\u{e9} tactile (la molette d\u{e9}place)", None, &[], ACCOUNT, AvatarMenu;
    SNAP: menu_bar::SNAP, "Snap to the grid", "Aimanter \u{e0} la grille", Some(StaticKey::<Icons>::new("ruler")), &[], VIEW, StatusBar;
    PRESENT_START: menu_bar::PRESENT, "Start presentation", "Lancer la pr\u{e9}sentation", Some(StaticKey::<Icons>::new("presentation")), &[F5], PRESENT, AmbreMenu;
    LINK_CLEAR: menu_bar::LINK_CLEAR, "Remove link", "Supprimer le lien", Some(StaticKey::<Icons>::new("link-variant-off")), &[], OBJECT, ContextPanel;
    SAVE_FILE: menu_bar::SAVE_FILE, "Save to a file (.ambre, not encrypted)", "Enregistrer dans un fichier (.ambre, non chiffr\u{e9})", Some(StaticKey::<Icons>::new("content-save")), &[], FILE, AmbreMenu;
    SAVE_SEALED_FILE: menu_bar::SAVE_SEALED_FILE, "Save to an encrypted file (.ambre)...", "Enregistrer dans un fichier chiffr\u{e9} (.ambre)...", Some(StaticKey::<Icons>::new("lock-outline")), &[], FILE, AmbreMenu;
    EXPORT_SVG: menu_bar::EXPORT_SVG, "Export as SVG", "Exporter en SVG", Some(StaticKey::<Icons>::new("file-export-outline")), &[], FILE, AmbreMenu;
    EXPORT_PNG: menu_bar::EXPORT_PNG, "Export board as PNG", "Exporter le tableau en PNG", Some(StaticKey::<Icons>::new("file-image-outline")), &[], FILE, AmbreMenu;
    EXPORT_PDF: menu_bar::EXPORT_PDF, "Export deck as PDF", "Exporter la pr\u{e9}sentation en PDF", Some(StaticKey::<Icons>::new("file-pdf-box")), &[], FILE, AmbreMenu;
    EXPORT_PPTX: menu_bar::EXPORT_PPTX, "Export deck as PowerPoint", "Exporter la pr\u{e9}sentation en PowerPoint", Some(StaticKey::<Icons>::new("file-export-outline")), &[], FILE, AmbreMenu;
    EXPORT_SHOWCASE: menu_bar::EXPORT_SHOWCASE, "Export a showcase page (.html, not encrypted, readable by anyone)", "Exporter une page vitrine (.html, non chiffr\u{e9}e, lisible par tous)", Some(StaticKey::<Icons>::new("file-export-outline")), &[], FILE, AmbreMenu;
    PRESENT_DECK: menu_bar::DECK, "Order the deck", "Ordonner la pr\u{e9}sentation", Some(StaticKey::<Icons>::new("view-carousel-outline")), &[], PRESENT, ContextPanel;
    TOOL_SELECT: palette::TOOL_SELECT, "Select", "S\u{e9}lection", Some(StaticKey::<Icons>::new("cursor-default-outline")), &[letter(KeyChar::V)], TOOL, CreationBar;
    TOOL_HAND: palette::TOOL_HAND, "Hand", "Main", Some(StaticKey::<Icons>::new("hand-back-right-outline")), &[letter(KeyChar::H)], TOOL, CreationBar => "Drag to move the view of the board", "Faites glisser pour d\u{e9}placer la vue du tableau";
    TOOL_SHAPE: palette::TOOL_SHAPE, "Rectangle", "Rectangle", Some(StaticKey::<Icons>::new("square-outline")), &[letter(KeyChar::R)], TOOL, CreationBar;
    TOOL_ELLIPSE: palette::TOOL_ELLIPSE, "Ellipse", "Ellipse", Some(StaticKey::<Icons>::new("circle-outline")), &[letter(KeyChar::O)], TOOL, CreationBar;
    TOOL_CONNECTOR: palette::TOOL_CONNECTOR, "Arrow", "Fl\u{e8}che", Some(StaticKey::<Icons>::new("arrow-top-right")), &[letter(KeyChar::A)], TOOL, CreationBar => "Draw a line that links two elements", "Tracer une ligne qui relie deux \u{e9}l\u{e9}ments";
    TOOL_DRAW: palette::TOOL_DRAW, "Pencil", "Crayon", Some(StaticKey::<Icons>::new("pencil-outline")), &[letter(KeyChar::P)], TOOL, CreationBar => "Draw by hand", "Dessiner \u{e0} main lev\u{e9}e";
    TOOL_TEXT: palette::TOOL_TEXT, "Text", "Texte", Some(StaticKey::<Icons>::new("format-text")), &[letter(KeyChar::T)], TOOL, CreationBar;
    TOOL_STICKY: palette::TOOL_STICKY, "Note", "Note", Some(StaticKey::<Icons>::new("note-outline")), &[letter(KeyChar::N)], TOOL, CreationBar => "A sticky note on the board", "Une note adh\u{e9}sive sur le tableau";
    INSERT_PICTURE: menu_bar::INSERT_PICTURE, "Insert a picture", "Ins\u{e9}rer une image", Some(StaticKey::<Icons>::new("image-outline")), &[], INSERT, CreationBar;
    EMBED_WEB: menu_bar::EMBED_WEB, "Embed a web page...", "Int\u{e9}grer une page web...", Some(StaticKey::<Icons>::new("web")), &[], INSERT, CreationBar;
    EMBED_DOC: menu_bar::EMBED_DOC, "Embed a document...", "Int\u{e9}grer un document...", Some(StaticKey::<Icons>::new("file-document-outline")), &[], INSERT, CreationBar;
    TOOL_PEN: palette::TOOL_PEN, "Pen", "Stylo", Some(StaticKey::<Icons>::new("vector-polyline")), &[letter(KeyChar::B)], TOOL, CreationBar;
    TOOL_LASER: palette::TOOL_LASER, "Highlighter", "Surligneur", Some(StaticKey::<Icons>::new("cursor-pointer")), &[letter(KeyChar::L)], TOOL, CreationBar => "Point at the board for the other members; the trail fades", "Montrer un point du tableau aux autres membres\u{a0}; la trace s'efface";
    TOOL_COMMENT: palette::TOOL_COMMENT, "Comment", "Commentaire", Some(StaticKey::<Icons>::new("comment-outline")), &[letter(KeyChar::M)], TOOL, CreationBar;
    FIND_OPEN: FIND, "Find", "Rechercher", None, &[KeyBinding::primary(KeyChar::F)], FIND_REPLACE, AmbreMenu;
    COMMENTS_OPEN: menu_bar::COMMENTS, "Comments", "Commentaires", Some(StaticKey::<Icons>::new("comment-multiple-outline")), &[], VIEW, ContextPanel;
    PALETTE_OPEN: PALETTE, "Command palette", "Palette de commandes", None, &[KeyBinding::primary(KeyChar::K)], GENERAL, AmbreMenu;
}

/// The label a view shows for `id`, in `locale`. `None` for a command Toile does
/// not declare.
///
/// The one reader of a command's title. A view that wants a label calls this and
/// never writes one of its own (`UI-THREAD-019`).
pub fn title(
    id: StaticKey<Commands>,
    locale: &Locale,
) -> Option<ambre_core::Validated<ambre_commands::CommandTitle>> {
    ambre_commands::find(COMMANDS, id).map(|c| c.title.pick(locale))
}

/// The icon handle `id` declares, if it has one.
pub fn icon(id: StaticKey<Commands>) -> Option<StaticKey<Icons>> {
    ambre_commands::find(COMMANDS, id).and_then(|c| c.icon)
}

/// The chord `id` announces, if it has one. What a menu displays beside a row;
/// which chords the launcher keymap actually routes is `chrome::bind_keys`.
pub fn chord(id: StaticKey<Commands>) -> Option<KeyBinding> {
    ambre_commands::find(COMMANDS, id).and_then(|c| c.chord())
}

/// The commands outside the tools whose chords the launcher keymap routes:
/// Find, the palette and Start presentation (`TOILE-UI-437`). The board
/// decodes its other chords on the canvas, so binding them here would decode
/// them twice (`ambre-spec-commands.md` section 5).
pub const KEYMAP_ROUTED: &[StaticKey<Commands>] = &[FIND, PALETTE, menu_bar::PRESENT];

/// Bind the chords of [`KEYMAP_ROUTED`] into the launcher keymap, each from
/// this table.
pub fn bind_routed_keys(keymap: &mut ambre_commands::Keymap) {
    for &id in KEYMAP_ROUTED {
        if let Some(chord) = chord(id) {
            keymap.bind(chord, id);
        }
    }
}

/// The file entries of the Ambre menu (`CHROME-298`, `CHROME-300`). The
/// first three rows of Export are the formats of the mockup, then each other
/// format the board writes. The `.ambre` saves stay in the palette
/// (`CHROME-307`).
pub const FILE_MENU: ambre_commands::FileMenu = ambre_commands::FileMenu {
    import: menu_bar::IMPORT_FILE,
    exports: &[
        export_row(
            menu_bar::EXPORT_PNG,
            ambre_commands::words!("PNG image (.png)...", "Image PNG (.png)..."),
            ExportGlyph::Image,
        ),
        export_row(
            menu_bar::EXPORT_SVG,
            ambre_commands::words!("SVG image (.svg)", "Image SVG (.svg)"),
            ExportGlyph::Download,
        ),
        export_row(
            menu_bar::EXPORT_PDF,
            ambre_commands::words!("PDF (.pdf)...", "PDF (.pdf)..."),
            ExportGlyph::Print,
        ),
        export_row(
            menu_bar::EXPORT_PPTX,
            ambre_commands::words!("PowerPoint (.pptx)", "PowerPoint (.pptx)"),
            ExportGlyph::Download,
        ),
        export_row(
            menu_bar::EXPORT_SHOWCASE,
            ambre_commands::words!(
                "Showcase page, readable by anyone (.html)",
                "Page vitrine, lisible par tous (.html)"
            ),
            ExportGlyph::Download,
        ),
    ],
    palette_only: &[menu_bar::SAVE_FILE, menu_bar::SAVE_SEALED_FILE],
    view_rows: &[menu_bar::PRESENT],
    setup_rows: &[],
};

/// One row of the Export submenu, its words in each language.
const fn export_row(
    command: StaticKey<Commands>,
    label: ambre_commands::TitleWords,
    glyph: ExportGlyph,
) -> ambre_commands::ExportRow {
    ambre_commands::ExportRow {
        command,
        label,
        glyph,
    }
}

/// Fit to window answers the two chords of every application, then
/// `Shift+1`, which no text of the board takes outside an open editor
/// (`CHROME-387`).
const FIT_CHORDS: &[KeyBinding] = &[
    shared::FIT_CHORD,
    shared::FIT_SHIFT_CHORD,
    KeyBinding::shift(Key::Char(KeyChar::new('1'))),
];

/// The zoom to the selection answers `Shift+2`, which no text of the board
/// takes outside an open editor. The page and the grid leave the chord to
/// the character it types (`CHROME-279`).
const ZOOM_TO_SELECTION_CHORDS: &[KeyBinding] = &[KeyBinding::shift(Key::Char(KeyChar::new('2')))];

#[cfg(test)]
mod tests {
    use super::*;

    /// `CHROME-503`: the palette lists the table in its order, so the table
    /// opens on the rows of the mockup's palette.
    #[test]
    fn the_palette_opens_on_the_rows_of_the_mockup() {
        let first: Vec<_> = COMMANDS.iter().take(13).map(|c| c.id).collect();
        assert_eq!(
            first,
            [
                menu::CUT,
                menu::COPY,
                menu::PASTE,
                menu::DUPLICATE,
                menu::GROUP,
                menu::LOCK,
                menu_bar::ZOOM_IN,
                menu_bar::ZOOM_OUT,
                menu_bar::ZOOM_RESET,
                menu_bar::ZOOM_TO_SELECTION,
                menu_bar::GRID,
                menu_bar::IMPORT_FILE,
                menu_bar::LINK_SET
            ]
        );
    }

    /// `CHROME-279`: the zoom to the selection answers `Shift+2`, and its
    /// zoom row shows the chord.
    #[test]
    fn zoom_to_selection_answers_shift_2() {
        let keymap = ambre_commands::Keymap::from_commands([COMMANDS]);
        let shift_2 = KeyBinding::shift(Key::Char(KeyChar::new('2')));
        assert_eq!(keymap.resolve(shift_2), Some(menu_bar::ZOOM_TO_SELECTION));
        let row = ambre_commands::find(COMMANDS, menu_bar::ZOOM_TO_SELECTION)
            .map(ambre_commands::Command::chord);
        assert_eq!(row, Some(Some(shift_2)));
    }

    /// `CHROME-387`: Fit to window answers `Ctrl+Alt+0`, `Ctrl+Shift+0` and
    /// `Shift+1`, and the palette shows the first. `Ctrl+0` stays the reset
    /// to one, which the view decodes.
    #[test]
    fn fit_to_window_answers_ctrl_alt_0_ctrl_shift_0_and_shift_1() {
        let keymap = ambre_commands::Keymap::from_commands([COMMANDS]);
        let shift_1 = KeyBinding::shift(Key::Char(KeyChar::new('1')));
        assert_eq!(keymap.resolve(shared::FIT_CHORD), Some(menu_bar::ZOOM_FIT));
        assert_eq!(
            keymap.resolve(shared::FIT_SHIFT_CHORD),
            Some(menu_bar::ZOOM_FIT)
        );
        assert_eq!(keymap.resolve(shift_1), Some(menu_bar::ZOOM_FIT));
        let row =
            ambre_commands::find(COMMANDS, menu_bar::ZOOM_FIT).map(ambre_commands::Command::chord);
        assert_eq!(row, Some(Some(shared::FIT_CHORD)));
        assert_eq!(keymap.resolve(KeyBinding::primary(KeyChar::new('0'))), None);
    }

    /// Each command is described once, with a title in every locale, a
    /// group, no blank icon and no chord another command holds
    /// (`UI-THREAD-019`, `UI-THREAD-037`).
    #[test]
    fn the_table_has_no_defect() {
        assert_eq!(ambre_commands::table_defects(COMMANDS), []);
    }

    /// `CHROME-288`, `CHROME-289`: the creation bar offers the eight modes
    /// of the mockup first, in its order and under its names. Then come the
    /// three Insert folds, and after the rule the two Draw folds and the
    /// comment.
    #[test]
    fn the_creation_bar_offers_the_modes_of_the_mockup_first() {
        let names: Vec<String> = COMMANDS
            .iter()
            .filter(|c| c.home == Home::CreationBar)
            .map(|c| c.title.pick(&Locale::En).as_str().to_owned())
            .collect();
        assert_eq!(
            names,
            [
                "Select",
                "Hand",
                "Rectangle",
                "Ellipse",
                "Arrow",
                "Pencil",
                "Text",
                "Note",
                "Insert a picture",
                "Embed a web page...",
                "Embed a document...",
                "Pen",
                "Highlighter",
                "Comment",
            ]
        );
    }

    /// `TOILE-UI-436`, `TOILE-UI-437`: Start presentation lives in the Ambre
    /// menu, announces `F5`, and the keymap seeded from the table resolves
    /// `F5` to it. The status bar homes it no longer (`TOILE-UI-438`).
    #[test]
    fn start_presentation_lives_in_the_ambre_menu_under_f5() {
        let start = ambre_commands::find(COMMANDS, menu_bar::PRESENT).expect("described");
        assert_eq!(start.home, Home::AmbreMenu);
        assert_eq!(start.chord(), Some(F5));
        assert_eq!(start.chord().map(|c| c.to_string()).as_deref(), Some("F5"));
        assert_eq!(FILE_MENU.view_rows, [menu_bar::PRESENT]);
        let mut keymap = ambre_commands::Keymap::new();
        bind_routed_keys(&mut keymap);
        assert_eq!(keymap.resolve(F5), Some(menu_bar::PRESENT));
        assert!(
            COMMANDS
                .iter()
                .filter(|c| c.home == Home::StatusBar)
                .all(|c| c.id != menu_bar::PRESENT)
        );
    }

    /// `CHROME-364`: Select and Hand declare the outlined arrow and the
    /// outlined hand, as the mockup strokes every glyph of the bar.
    #[test]
    fn select_and_hand_declare_the_outlined_glyphs_of_the_mockup() {
        let glyph = |id| {
            COMMANDS
                .iter()
                .find(|c| c.id == id)
                .and_then(|c| c.icon)
                .map(|i| i.as_str())
        };
        assert_eq!(glyph(palette::TOOL_SELECT), Some("cursor-default-outline"));
        assert_eq!(glyph(palette::TOOL_HAND), Some("hand-back-right-outline"));
    }

    /// `CHROME-300`, `CHROME-301`, `CHROME-307`: each command on the file
    /// takes one place in the Ambre menu, and Export opens on the formats of
    /// the mockup.
    #[test]
    fn the_file_menu_places_each_command_on_the_file_once() {
        assert_eq!(ambre_commands::file_menu_defects(&FILE_MENU, COMMANDS), []);
        let first: Vec<_> = FILE_MENU
            .exports
            .iter()
            .take(3)
            .map(|r| r.command)
            .collect();
        assert_eq!(
            first,
            [
                menu_bar::EXPORT_PNG,
                menu_bar::EXPORT_SVG,
                menu_bar::EXPORT_PDF
            ]
        );
    }

    /// `DOCFILE-009`: the surface that offers the export states that the file
    /// carries no encryption of its own. The label is where a user reads it
    /// before clicking. Trame asserts the same on its own label -- the rule is
    /// per surface, and the suite has two.
    #[test]
    fn the_save_label_says_the_file_is_not_encrypted() {
        let label = title(menu_bar::SAVE_FILE, &Locale::En).expect("SAVE_FILE is declared");
        assert!(
            label.as_str().contains("not encrypted"),
            "the export surface must state that the file is plaintext: {label}"
        );
    }

    /// `TOILE-IO-096`: before the click, the showcase entry says that the page
    /// leaves the encryption. It is not encrypted, and anyone with the file
    /// reads it. The label is the one string every surface shows.
    #[test]
    fn the_showcase_label_says_the_page_leaves_the_encryption() {
        let label = title(menu_bar::EXPORT_SHOWCASE, &Locale::En).expect("declared");
        let text = label.as_str();
        assert!(text.contains("not encrypted"), "{label}");
        assert!(text.contains("readable by anyone"), "{label}");
    }

    /// A command carries its own label, and a view reads it from here. An empty
    /// title is a command no menu and no palette can show.
    #[test]
    fn every_command_has_a_label() {
        for cmd in COMMANDS {
            let label = cmd.title.pick(&Locale::En);
            assert!(!label.as_str().is_empty(), "{:?} has no label", cmd.id);
            assert_eq!(title(cmd.id, &Locale::En), Some(label));
        }
    }

    /// The three clipboard intents are described under the shared identities,
    /// and announce the shared chords, the modern one and the legacy one. A
    /// copy is then one command in every application (`UI-THREAD-011`).
    #[test]
    fn the_clipboard_intents_carry_the_shared_identity() {
        let intents = [
            (shared::CUT, shared::CUT_CHORDS),
            (shared::COPY, shared::COPY_CHORDS),
            (shared::PASTE, shared::PASTE_CHORDS),
        ];
        for (id, chords) in intents {
            let cmd = ambre_commands::find(COMMANDS, id).expect("described");
            assert_eq!(cmd.keybindings, chords, "{id:?} announces both chords");
        }
        // And no keymap seeded from this table resolves one of them: the
        // browser raises the event itself.
        let keymap = ambre_commands::Keymap::from_commands([COMMANDS]);
        for (_, chords) in intents {
            for chord in chords {
                assert_eq!(
                    keymap.resolve(*chord),
                    None,
                    "{chord} must reach no command"
                );
            }
        }
    }

    /// `UNDO-011`: redo announces Ctrl+Shift+Z and answers Ctrl+Y as well, the
    /// pair the shared crate decides for every application. The board decodes
    /// it canvas-side, so the table is where Toile carries the decision.
    #[test]
    fn redo_announces_both_chords() {
        let redo = ambre_commands::find(COMMANDS, menu_bar::REDO).expect("described");
        assert_eq!(redo.keybindings, shared::REDO_CHORDS);
        assert_eq!(redo.chord(), Some(KeyBinding::primary_shift(KeyChar::Z)));
        // The chip beside the Undo entry prints the chord the user presses.
        let undo = chord(menu_bar::UNDO).map(|k| k.to_string());
        assert_eq!(undo.as_deref(), Some("Ctrl+Z"));
    }

    /// Every identity the three surfaces expose is described. An identity with
    /// no description is a row no view can label.
    #[test]
    fn every_exposed_identity_is_described() {
        let exposed = menu::COMMANDS
            .iter()
            .chain(menu_bar::MENU_BAR_COMMANDS)
            .chain(palette::TOOL_COMMANDS)
            .chain(std::iter::once(&FIND));
        for id in exposed {
            assert!(
                title(*id, &Locale::En).is_some(),
                "{id:?} is exposed and not described"
            );
        }
    }

    /// The chords the table declares must not collide: a chord resolves to at
    /// most one command (`UI-THREAD-026`).
    #[test]
    fn declared_chords_are_distinct() {
        let chords: Vec<KeyBinding> = COMMANDS
            .iter()
            .flat_map(|c| c.keybindings.iter().copied())
            .collect();
        for (i, chord) in chords.iter().enumerate() {
            assert!(
                !chords[i + 1..].contains(chord),
                "{chord:?} is declared twice"
            );
        }
    }
}
