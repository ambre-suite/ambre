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
    Command, ExportGlyph, FunctionKey, Home, Key, KeyBinding, KeyChar, Locale, ModifierKeys,
    shared, words,
};
use ambre_core::{Categories, Commands, Icons, StaticKey};

use crate::ui::arrow;
use crate::ui::combine;
use crate::ui::find::FIND;
use crate::ui::menu;
use crate::ui::menu_bar;
use crate::ui::palette;

/// Describe one command per line. A line names its constant and the identity
/// it describes. Its label follows as `words!`, which the catalogue
/// translates (`SETTINGS-074`). Its icon, its chord, its category and its
/// home region come last (`CHROME-148`). A line may end with
/// `=> words!("...")`, the tooltip line of its icon (`CHROME-185`). A second label for a command cannot be
/// written without a second line here.
macro_rules! describe {
    (@description) => { None };
    (@description $text:expr) => { Some($text) };
    ($($title_fn:ident: $id:expr, $title:expr, $icon:expr, $chords:expr, $category:expr, $home:ident $(=> $text:expr)?;)*) => {
        /// Every command Toile contributes, described once. Every view of a
        /// command reads its label and its icon here (`UI-THREAD-019`).
        pub const COMMANDS: &[Command] = &[
            $(Command {
                id: $id,
                title: $title,
                icon: $icon,
                trigger: ambre_commands::Trigger::Chords,
                keybindings: $chords,
                category: $category,
                home: Home::$home,
                description: describe!(@description $($text)?),
            },)*
        ];
    };
}

const CLIPBOARD: StaticKey<Categories> = StaticKey::<Categories>::new("clipboard");
const HISTORY: StaticKey<Categories> = StaticKey::<Categories>::new("history");
/// The charts of the board (`ambre-spec-charts.md`).
const CHART: StaticKey<Categories> = StaticKey::<Categories>::new("chart");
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

/// The chord of the start from the selected frame (`TOILE-UI-468`).
const SHIFT_F5: KeyBinding = KeyBinding::new(ModifierKeys::SHIFT, Key::F(FunctionKey::F5));

/// The chord of the start with the presenter view (`TOILE-UI-487`).
const ALT_F5: KeyBinding = KeyBinding::new(ModifierKeys::ALT, Key::F(FunctionKey::F5));

/// A bare letter, the de-facto whiteboard tool chord (`toile-tools`).
const fn letter(c: KeyChar) -> KeyBinding {
    KeyBinding::new(ModifierKeys::NONE, Key::Char(c))
}

/// The commands whose home region does not show them. The palette names the
/// home of a command as the place to find it, so it tags none of these
/// (`CHROME-157`). `just commands` holds the list against the controls
/// (`ARCH-155`).
pub const UNTAGGED: &[StaticKey<Commands>] = &[
    PALETTE,
    menu_bar::UNDO,
    menu_bar::REDO,
    menu_bar::SAVE_FILE,
    menu_bar::SAVE_SEALED_FILE,
    menu_bar::DECK,
    menu_bar::PRESENT_FROM,
    menu_bar::PRESENT_VIEW,
    menu_bar::PRESENT_LIVE,
    menu_bar::POINTER_AUTO,
    menu_bar::POINTER_MOUSE,
    menu_bar::POINTER_TRACKPAD,
    menu_bar::ZOOM_IN,
    menu_bar::ZOOM_OUT,
    menu::REACT_CHECK,
    menu::REACT_HEART,
    menu::REACT_PARTY,
    menu::REACT_THUMBSUP,
    menu::SELECT_ALL,
];

/// Open the command palette. A UI-only intent the launcher intercepts, and the
/// one command that belongs to no surface: it is the surface
/// (`ambre-spec-chrome.md`, `CHROME-008`).
pub const PALETTE: StaticKey<Commands> = StaticKey::<Commands>::new("toile.palette.open");

// The labels are the ones the chrome shows today. They are the context-menu
// entries of `chrome::menu`, the dropdown rows of `ui::menu_bar`, the zoom
// cluster and the tool buttons of `chrome::palette`. Nine of them were written
// twice, once for the menu bar and once for the right-click menu.
describe! {
    CUT: menu::CUT, words!("Cut"), Some(StaticKey::<Icons>::new("content-cut")), shared::CUT_CHORDS, CLIPBOARD, ContextMenu;
    COPY: menu::COPY, words!("Copy"), Some(StaticKey::<Icons>::new("content-copy")), shared::COPY_CHORDS, CLIPBOARD, ContextMenu;
    PASTE: menu::PASTE, words!("Paste"), Some(StaticKey::<Icons>::new("content-paste")), shared::PASTE_CHORDS, CLIPBOARD, ContextMenu;
    DUPLICATE: menu::DUPLICATE, words!("Duplicate"), Some(StaticKey::<Icons>::new("content-duplicate")), &[KeyBinding::primary(KeyChar::D)], CLIPBOARD, ContextPanel;
    GROUP: menu::GROUP, words!(ctxt = "verb", "Group"), Some(StaticKey::<Icons>::new("group")), &[KeyBinding::primary(KeyChar::G)], OBJECT, ContextPanel;
    LOCK: menu::LOCK, words!("Lock"), Some(StaticKey::<Icons>::new("lock")), &[KeyBinding::primary_shift(KeyChar::L)], OBJECT, ContextPanel;
    ZOOM_IN: menu_bar::ZOOM_IN, words!("Zoom in"), Some(StaticKey::<Icons>::new("plus")), shared::ZOOM_IN_CHORDS, VIEW, StatusBar;
    ZOOM_OUT: menu_bar::ZOOM_OUT, words!("Zoom out"), Some(StaticKey::<Icons>::new("minus")), shared::ZOOM_OUT_CHORDS, VIEW, StatusBar;
    ZOOM_RESET: menu_bar::ZOOM_RESET, words!("Zoom to 100%"), None, shared::ZOOM_RESET_CHORDS, VIEW, StatusBar;
    ZOOM_TO_SELECTION: menu_bar::ZOOM_TO_SELECTION, words!("Zoom to selection"), Some(StaticKey::<Icons>::new("selection-search")), ZOOM_TO_SELECTION_CHORDS, VIEW, StatusBar;
    GRID: menu_bar::GRID, words!("Show grid"), Some(StaticKey::<Icons>::new("dots-grid")), &[], VIEW, StatusBar;
    IMPORT_FILE: menu_bar::IMPORT_FILE, words!("Import a file..."), Some(StaticKey::<Icons>::new("file-import-outline")), shared::IMPORT_CHORDS, FILE, AmbreMenu;
    LINK_SET: menu_bar::LINK_SET, words!("Link..."), Some(StaticKey::<Icons>::new("link-variant")), &[], OBJECT, ContextPanel;
    DELETE: menu::DELETE, words!("Delete"), Some(StaticKey::<Icons>::new("delete")), &[DEL], CLIPBOARD, ContextPanel;
    UNGROUP: menu::UNGROUP, words!("Ungroup"), Some(StaticKey::<Icons>::new("ungroup")), &[KeyBinding::primary_shift(KeyChar::G)], OBJECT, ContextPanel;
    BRING_FRONT: menu::BRING_FRONT, words!("Bring to front"), Some(StaticKey::<Icons>::new("arrange-bring-to-front")), &[KeyBinding::primary_shift(KeyChar::new(']'))], OBJECT, ContextPanel;
    FORWARD: menu::FORWARD, words!("Bring forward"), Some(StaticKey::<Icons>::new("arrange-bring-forward")), &[KeyBinding::primary(KeyChar::new(']'))], OBJECT, ContextPanel;
    BACKWARD: menu::BACKWARD, words!("Send backward"), Some(StaticKey::<Icons>::new("arrange-send-backward")), &[KeyBinding::primary(KeyChar::new('['))], OBJECT, ContextPanel;
    SEND_BACK: menu::SEND_BACK, words!("Send to back"), Some(StaticKey::<Icons>::new("arrange-send-to-back")), &[KeyBinding::primary_shift(KeyChar::new('['))], OBJECT, ContextPanel;
    UNLOCK: menu::UNLOCK, words!("Unlock"), Some(StaticKey::<Icons>::new("lock-open-variant")), &[], OBJECT, ContextPanel;
    ALIGN_LEFT: menu::ALIGN_LEFT, words!("Align left"), Some(StaticKey::<Icons>::new("align-horizontal-left")), &[], OBJECT, ContextPanel;
    ALIGN_HCENTER: menu::ALIGN_HCENTER, words!("Align horizontal centres"), Some(StaticKey::<Icons>::new("align-horizontal-center")), &[], OBJECT, ContextPanel;
    ALIGN_RIGHT: menu::ALIGN_RIGHT, words!("Align right"), Some(StaticKey::<Icons>::new("align-horizontal-right")), &[], OBJECT, ContextPanel;
    ALIGN_TOP: menu::ALIGN_TOP, words!("Align top"), Some(StaticKey::<Icons>::new("align-vertical-top")), &[], OBJECT, ContextPanel;
    ALIGN_VCENTER: menu::ALIGN_VCENTER, words!("Align vertical centres"), Some(StaticKey::<Icons>::new("align-vertical-center")), &[], OBJECT, ContextPanel;
    ALIGN_BOTTOM: menu::ALIGN_BOTTOM, words!("Align bottom"), Some(StaticKey::<Icons>::new("align-vertical-bottom")), &[], OBJECT, ContextPanel;
    DISTRIBUTE_H: menu::DISTRIBUTE_H, words!("Distribute horizontally"), Some(StaticKey::<Icons>::new("align-horizontal-distribute")), &[], OBJECT, ContextPanel;
    DISTRIBUTE_V: menu::DISTRIBUTE_V, words!("Distribute vertically"), Some(StaticKey::<Icons>::new("align-vertical-distribute")), &[], OBJECT, ContextPanel;
    ADD_TO_FRAME: menu::ADD_TO_FRAME, words!("Add to frame"), Some(StaticKey::<Icons>::new("image-frame")), &[], OBJECT, ContextPanel;
    REMOVE_FROM_FRAME: menu::REMOVE_FROM_FRAME, words!("Remove from frame"), Some(StaticKey::<Icons>::new("selection-drag")), &[], OBJECT, ContextPanel;
    EXPORT_FRAME_PNG: menu::EXPORT_FRAME_PNG, words!("Export frame as PNG"), Some(StaticKey::<Icons>::new("file-image-outline")), &[], OBJECT, ContextPanel;
    EDIT_TEXT: menu::EDIT_TEXT, words!("Text"), Some(StaticKey::<Icons>::new("format-text")), &[KeyBinding::new(ModifierKeys::NONE, Key::Enter)], OBJECT, ContextPanel => words!("Edits the text of the shape");
    LINE_STRAIGHT: arrow::LINE_STRAIGHT, words!("Straight line"), Some(StaticKey::<Icons>::new("arrow-straight")), &[], OBJECT, ContextPanel;
    LINE_ELBOW: arrow::LINE_ELBOW, words!("Elbow line"), Some(StaticKey::<Icons>::new("arrow-elbow")), &[], OBJECT, ContextPanel;
    LINE_CURVED: arrow::LINE_CURVED, words!("Curved line"), Some(StaticKey::<Icons>::new("arrow-curved")), &[], OBJECT, ContextPanel;
    HEAD_START: arrow::HEAD_START, words!("Arrowhead at the start"), Some(StaticKey::<Icons>::new("arrow-head-start")), &[], OBJECT, ContextPanel;
    HEAD_END: arrow::HEAD_END, words!("Arrowhead at the end"), Some(StaticKey::<Icons>::new("arrow-head-end")), &[], OBJECT, ContextPanel;
    UNITE: combine::UNITE, words!("Unite"), Some(StaticKey::<Icons>::new("vector-union")), &[], OBJECT, ContextPanel => words!("Makes one shape of the selected shapes");
    INTERSECT: combine::INTERSECT, words!("Intersect"), Some(StaticKey::<Icons>::new("vector-intersection")), &[], OBJECT, ContextPanel => words!("Keeps the part that all the selected shapes cover");
    SUBTRACT: combine::SUBTRACT, words!("Subtract the top shapes"), Some(StaticKey::<Icons>::new("vector-difference")), &[], OBJECT, ContextPanel => words!("Cuts the bottom shape by the shapes above it");
    EXCLUDE: combine::EXCLUDE, words!("Exclude"), Some(StaticKey::<Icons>::new("vector-exclude")), &[], OBJECT, ContextPanel => words!("Drops the parts that the selected shapes share");
    SPLIT_LINES: menu::SPLIT_LINES, words!("One note per line"), Some(StaticKey::<Icons>::new("note-split")), &[], OBJECT, ContextPanel => words!("Makes one note of each line");
    SELECT_ALL: menu::SELECT_ALL, words!("Select all"), Some(StaticKey::<Icons>::new("select-all")), &[KeyBinding::primary(KeyChar::A)], SELECTION, ContextPanel;
    REACT_THUMBSUP: menu::REACT_THUMBSUP, words!("React: thumbs up"), Some(StaticKey::<Icons>::new("thumb-up")), &[], REACTION, ContextPanel;
    REACT_HEART: menu::REACT_HEART, words!("React: heart"), Some(StaticKey::<Icons>::new("heart")), &[], REACTION, ContextPanel;
    REACT_CHECK: menu::REACT_CHECK, words!("React: check"), Some(StaticKey::<Icons>::new("check")), &[], REACTION, ContextPanel;
    REACT_PARTY: menu::REACT_PARTY, words!("React: celebrate"), Some(StaticKey::<Icons>::new("party-popper")), &[], REACTION, ContextPanel;
    VOTE: menu::VOTE, words!("Vote"), Some(StaticKey::<Icons>::new("arrow-up-bold")), &[], REACTION, ContextPanel;
    UNDO: menu_bar::UNDO, words!("Undo"), None, shared::UNDO_CHORDS, HISTORY, AmbreMenu;
    REDO: menu_bar::REDO, words!("Redo"), None, shared::REDO_CHORDS, HISTORY, AmbreMenu;
    ZOOM_FIT: menu_bar::ZOOM_FIT, words!("Fit to window"), Some(StaticKey::<Icons>::new("fit-to-screen-outline")), FIT_CHORDS, VIEW, StatusBar;
    POINTER_AUTO: menu_bar::POINTER_AUTO, words!("Pointer: automatic"), None, &[], ACCOUNT, AvatarMenu;
    POINTER_MOUSE: menu_bar::POINTER_MOUSE, words!("Pointer: mouse (wheel zooms)"), None, &[], ACCOUNT, AvatarMenu;
    POINTER_TRACKPAD: menu_bar::POINTER_TRACKPAD, words!("Pointer: trackpad (wheel pans)"), None, &[], ACCOUNT, AvatarMenu;
    SNAP: menu_bar::SNAP, words!("Snap to the grid"), Some(StaticKey::<Icons>::new("ruler")), &[], VIEW, StatusBar;
    PRESENT_START: menu_bar::PRESENT, words!("Start presentation"), Some(StaticKey::<Icons>::new("presentation")), &[F5], PRESENT, AmbreMenu;
    PRESENT_FROM: menu_bar::PRESENT_FROM, words!("Present from the selected frame"), Some(StaticKey::<Icons>::new("presentation")), &[SHIFT_F5], PRESENT, AmbreMenu;
    PRESENT_VIEW: menu_bar::PRESENT_VIEW, words!("Present with the presenter view"), Some(StaticKey::<Icons>::new("presentation")), &[ALT_F5], PRESENT, AmbreMenu;
    PRESENT_LIVE: menu_bar::PRESENT_LIVE, words!("Present live"), Some(StaticKey::<Icons>::new("presentation")), &[], PRESENT, AmbreMenu;
    LINK_CLEAR: menu_bar::LINK_CLEAR, words!("Remove link"), Some(StaticKey::<Icons>::new("link-variant-off")), &[], OBJECT, ContextPanel;
    SAVE_FILE: menu_bar::SAVE_FILE, words!("Save to a file (.ambre, not encrypted)"), Some(StaticKey::<Icons>::new("content-save")), &[], FILE, AmbreMenu;
    SAVE_SEALED_FILE: menu_bar::SAVE_SEALED_FILE, words!("Save to an encrypted file (.ambre)..."), Some(StaticKey::<Icons>::new("lock-outline")), &[], FILE, AmbreMenu;
    EXPORT_SVG: menu_bar::EXPORT_SVG, words!("Export as SVG"), Some(StaticKey::<Icons>::new("file-export-outline")), &[], FILE, AmbreMenu;
    EXPORT_PNG: menu_bar::EXPORT_PNG, words!("Export board as PNG"), Some(StaticKey::<Icons>::new("file-image-outline")), &[], FILE, AmbreMenu;
    EXPORT_PDF: menu_bar::EXPORT_PDF, words!("Export deck as PDF"), Some(StaticKey::<Icons>::new("file-pdf-box")), &[], FILE, AmbreMenu;
    EXPORT_PPTX: menu_bar::EXPORT_PPTX, words!("Export deck as PowerPoint"), Some(StaticKey::<Icons>::new("file-export-outline")), &[], FILE, AmbreMenu;
    EXPORT_SHOWCASE: menu_bar::EXPORT_SHOWCASE, words!("Export a showcase page (.html, not encrypted, readable by anyone)"), Some(StaticKey::<Icons>::new("file-export-outline")), &[], FILE, AmbreMenu;
    // A reader takes a picture too: it writes nothing (`CHART-049`).
    COPY_CHART_PICTURE: menu_bar::COPY_CHART_PICTURE, words!("Copy as a picture"), Some(StaticKey::<Icons>::new("image-outline")), &[], CHART, ContextPanel;
    SAVE_CHART_PICTURE: menu_bar::SAVE_CHART_PICTURE, words!("Save as a picture..."), Some(StaticKey::<Icons>::new("image-down")), &[], CHART, ContextPanel;
    PRESENT_DECK: menu_bar::DECK, words!("Order the deck"), Some(StaticKey::<Icons>::new("view-carousel-outline")), &[], PRESENT, ContextPanel;
    TOOL_SELECT: palette::TOOL_SELECT, words!("Select"), Some(StaticKey::<Icons>::new("cursor-default-outline")), &[letter(KeyChar::V)], TOOL, CreationBar;
    TOOL_HAND: palette::TOOL_HAND, words!("Hand"), Some(StaticKey::<Icons>::new("hand-back-right-outline")), &[letter(KeyChar::H)], TOOL, CreationBar => words!("Drag to move the view of the board");
    TOOL_SHAPE: palette::TOOL_SHAPE, words!("Rectangle"), Some(StaticKey::<Icons>::new("square-outline")), &[letter(KeyChar::R)], TOOL, CreationBar;
    TOOL_ROUNDED: palette::TOOL_ROUNDED, words!("Rounded rectangle"), Some(StaticKey::<Icons>::new("square-rounded-outline")), &[], TOOL, CreationBar;
    TOOL_ELLIPSE: palette::TOOL_ELLIPSE, words!("Ellipse"), Some(StaticKey::<Icons>::new("circle-outline")), &[letter(KeyChar::O)], TOOL, CreationBar;
    TOOL_TRIANGLE: palette::TOOL_TRIANGLE, words!("Triangle"), Some(StaticKey::<Icons>::new("triangle-outline")), &[], TOOL, CreationBar;
    TOOL_DIAMOND: palette::TOOL_DIAMOND, words!("Diamond"), Some(StaticKey::<Icons>::new("rhombus-outline")), &[], TOOL, CreationBar => words!("A decision of a flow chart");
    TOOL_PARALLELOGRAM: palette::TOOL_PARALLELOGRAM, words!("Parallelogram"), Some(StaticKey::<Icons>::new("parallelogram-outline")), &[], TOOL, CreationBar => words!("An input or an output of a flow chart");
    TOOL_CYLINDER: palette::TOOL_CYLINDER, words!("Cylinder"), Some(StaticKey::<Icons>::new("cylinder-outline")), &[], TOOL, CreationBar => words!("A store of data");
    TOOL_HEXAGON: palette::TOOL_HEXAGON, words!("Hexagon"), Some(StaticKey::<Icons>::new("hexagon-outline")), &[], TOOL, CreationBar => words!("A preparation of a flow chart");
    TOOL_LINE: palette::TOOL_LINE, words!("Line"), Some(StaticKey::<Icons>::new("line-outline")), &[], TOOL, CreationBar;
    TOOL_FRAME: palette::TOOL_FRAME, words!("Frame"), Some(StaticKey::<Icons>::new("image-frame")), &[letter(KeyChar::F)], TOOL, CreationBar => words!("Draw a slide of the presentation");
    TOOL_CONNECTOR: palette::TOOL_CONNECTOR, words!("Arrow"), Some(StaticKey::<Icons>::new("arrow-top-right")), &[letter(KeyChar::A)], TOOL, CreationBar => words!("Draw a line that links two elements");
    TOOL_ARROW_STRAIGHT: palette::TOOL_ARROW_STRAIGHT, words!("Straight arrow"), Some(StaticKey::<Icons>::new("arrow-straight")), &[], TOOL, CreationBar;
    TOOL_ARROW_ELBOW: palette::TOOL_ARROW_ELBOW, words!("Elbow arrow"), Some(StaticKey::<Icons>::new("arrow-elbow")), &[], TOOL, CreationBar => words!("An arrow with square bends");
    TOOL_ARROW_CURVED: palette::TOOL_ARROW_CURVED, words!("Curved arrow"), Some(StaticKey::<Icons>::new("arrow-curved")), &[], TOOL, CreationBar;
    TOOL_DRAW: palette::TOOL_DRAW, words!("Pencil"), Some(StaticKey::<Icons>::new("pencil-outline")), &[letter(KeyChar::P)], TOOL, CreationBar => words!("Draw by hand");
    TOOL_TEXT: palette::TOOL_TEXT, words!("Text"), Some(StaticKey::<Icons>::new("format-text")), &[letter(KeyChar::T)], TOOL, CreationBar;
    TOOL_STICKY: palette::TOOL_STICKY, words!("Note"), Some(StaticKey::<Icons>::new("note-outline")), &[letter(KeyChar::N)], TOOL, CreationBar => words!("A sticky note on the board");
    NEW_SLIDE: menu_bar::NEW_SLIDE, words!("New slide"), Some(StaticKey::<Icons>::new("slide-plus")), &[KeyBinding::primary(KeyChar::M)], INSERT, CreationBar => words!("Adds a slide after the current one");
    INSERT_CHART: menu_bar::INSERT_CHART, words!("Insert a chart"), Some(StaticKey::<Icons>::new("chart-column")), &[], INSERT, CreationBar;
    INSERT_PICTURE: menu_bar::INSERT_PICTURE, words!("Insert a picture"), Some(StaticKey::<Icons>::new("image-outline")), &[], INSERT, CreationBar;
    EMBED_WEB: menu_bar::EMBED_WEB, words!("Embed a web page..."), Some(StaticKey::<Icons>::new("web")), &[], INSERT, CreationBar;
    EMBED_DOC: menu_bar::EMBED_DOC, words!("Embed a document..."), Some(StaticKey::<Icons>::new("file-document-outline")), &[], INSERT, CreationBar;
    TOOL_PEN: palette::TOOL_PEN, words!("Pen"), Some(StaticKey::<Icons>::new("vector-polyline")), &[letter(KeyChar::B)], TOOL, CreationBar;
    TOOL_LASER: palette::TOOL_LASER, words!("Highlighter"), Some(StaticKey::<Icons>::new("cursor-pointer")), &[letter(KeyChar::L)], TOOL, CreationBar => words!("Point at the board for the other members; the trail fades");
    TOOL_COMMENT: palette::TOOL_COMMENT, words!("Comment"), Some(StaticKey::<Icons>::new("comment-outline")), &[letter(KeyChar::M)], TOOL, CreationBar;
    FIND_OPEN: FIND, words!("Find..."), None, &[KeyBinding::primary(KeyChar::F)], FIND_REPLACE, AmbreMenu;
    COMMENTS_OPEN: menu_bar::COMMENTS, words!("Comments"), Some(StaticKey::<Icons>::new("comment-multiple-outline")), &[], VIEW, ContextPanel;
    PALETTE_OPEN: PALETTE, words!("Command palette"), None, &[KeyBinding::primary(KeyChar::K)], GENERAL, AmbreMenu;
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

/// The commands that change no document: the page of a reader keeps these
/// alone (`CHROME-696`, `CHROME-701`).
pub const READS: &[StaticKey<Commands>] = &[
    menu::COPY,
    menu::REACT_CHECK,
    menu::REACT_HEART,
    menu::REACT_PARTY,
    menu::REACT_THUMBSUP,
    menu::SELECT_ALL,
    menu::EXPORT_FRAME_PNG,
    menu_bar::COMMENTS,
    menu_bar::ZOOM_IN,
    menu_bar::ZOOM_OUT,
    menu_bar::ZOOM_RESET,
    menu_bar::ZOOM_FIT,
    menu_bar::ZOOM_TO_SELECTION,
    menu_bar::GRID,
    menu_bar::SNAP,
    menu_bar::POINTER_AUTO,
    menu_bar::POINTER_MOUSE,
    menu_bar::POINTER_TRACKPAD,
    menu_bar::PRESENT,
    menu_bar::PRESENT_FROM,
    menu_bar::PRESENT_VIEW,
    menu_bar::PRESENT_LIVE,
    menu_bar::SAVE_FILE,
    menu_bar::SAVE_SEALED_FILE,
    menu_bar::EXPORT_SVG,
    menu_bar::EXPORT_PNG,
    menu_bar::EXPORT_PDF,
    menu_bar::EXPORT_PPTX,
    menu_bar::EXPORT_SHOWCASE,
    menu_bar::COPY_CHART_PICTURE,
    menu_bar::SAVE_CHART_PICTURE,
    palette::TOOL_SELECT,
    palette::TOOL_HAND,
    palette::TOOL_LASER,
    FIND,
    PALETTE,
];

/// The commands outside the tools whose chords the launcher keymap routes:
/// Find, the palette, the shows (`TOILE-UI-437`) and New slide. The board
/// decodes its other chords on the canvas, so binding them here would decode
/// them twice (`ambre-spec-commands.md` section 5).
pub const KEYMAP_ROUTED: &[StaticKey<Commands>] = &[
    FIND,
    PALETTE,
    menu_bar::PRESENT,
    menu_bar::PRESENT_FROM,
    menu_bar::PRESENT_VIEW,
    menu_bar::NEW_SLIDE,
];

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
    find: FIND,
    exports: &[
        export_row(
            menu_bar::EXPORT_PNG,
            ambre_commands::words!("PNG image (.png)..."),
            ExportGlyph::Image,
        ),
        export_row(
            menu_bar::EXPORT_SVG,
            ambre_commands::words!("SVG image (.svg)"),
            ExportGlyph::Download,
        ),
        export_row(
            menu_bar::EXPORT_PDF,
            ambre_commands::words!("PDF (.pdf)..."),
            ExportGlyph::Print,
        ),
        export_row(
            menu_bar::EXPORT_PPTX,
            ambre_commands::words!("PowerPoint (.pptx)"),
            ExportGlyph::Download,
        ),
        export_row(
            menu_bar::EXPORT_SHOWCASE,
            ambre_commands::words!("Showcase page, readable by anyone (.html)"),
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

/// The unit tests of this module.
#[cfg(test)]
#[path = "commands_tests.rs"]
mod tests;
