// ambre-trame/src/ui/commands.rs
// ============================================================================
// Trame's command registry: one `Command` per affordance, and the pure
// `StaticKey<Commands> -> AppCommand` mapping (`ambre-spec-commands.md`, UI-THREAD-019).
//
// Host-compiled, like `ambre-toile`'s `ui::menu`, and for the same reason. The
// description is what every view derives from: the context menu, the toolbar and
// the command palette. A test must reach it without a browser. The wasm-only
// half (the `MenuEntry` builders, the command store, the toast mirror) stays in
// `chrome::commands`.
//
// The registry carries `StaticKey<Icons>`, a string. `chrome::icons` resolves it to the
// concrete `icondata::Icon`, which keeps `ambre-commands` a leaf with an empty
// dependency table (UI-THREAD-027). It also keeps Trame's icon set out of the
// shared crate.
// ============================================================================

use crate::message::{StyleToggle, TrameCommand};
use ambre_commands::{
    Command, ExportGlyph, FunctionKey, Home, Key, KeyBinding, KeyChar, Keymap, Locale,
    ModifierKeys, shared, words,
};
use ambre_core::{Categories, Commands, Icons, StaticKey};

pub use super::menu_layout::{MenuRow, SheetFilter, context_layout, filter_command, merge_command};

/// Declare one command per line: the constant, its identity, its label, its
/// icon, its default chord, its category and its home region (`CHROME-148`).
///
/// Each line carries its label as `words!`, which the catalogue translates
/// (`SETTINGS-074`). One line per command is what makes the single
/// declaration site real. A second label for
/// a command cannot be written without a second line here.
macro_rules! commands {
    ($($name:ident = $id:expr, $title:expr, $icon:expr, $chords:expr, $category:expr, $home:ident;)*) => {
        $(pub const $name: StaticKey<Commands> = $id;)*

        /// Every command Trame contributes, described once. The launcher builds
        /// the command store and the keymap from this table. Every view of a
        /// command reads its label and its icon here (`UI-THREAD-019`).
        pub const COMMANDS: &[Command] = &[
            $(Command {
                id: $name,
                title: $title,
                icon: $icon,
                trigger: ambre_commands::Trigger::Chords,
                keybindings: $chords,
                category: $category,
                home: Home::$home,
                description: None,
            },)*
        ];
    };
}

const FORMAT: StaticKey<Categories> = StaticKey::<Categories>::new("format");
const HISTORY: StaticKey<Categories> = StaticKey::<Categories>::new("history");
const STRUCTURE: StaticKey<Categories> = StaticKey::<Categories>::new("structure");
const SORT: StaticKey<Categories> = StaticKey::<Categories>::new("sort");
const FILTER: StaticKey<Categories> = StaticKey::<Categories>::new("filter");
/// The rules a range keeps over its values: its validation and its
/// conditional formats (`TRAME-UI-234`).
const DATA: StaticKey<Categories> = StaticKey::<Categories>::new("data");
const FIND_REPLACE: StaticKey<Categories> = StaticKey::<Categories>::new("find");
const CLIPBOARD: StaticKey<Categories> = StaticKey::<Categories>::new("clipboard");
/// The link a cell stores or shows (`trame-cell-links`).
const LINK: StaticKey<Categories> = StaticKey::<Categories>::new("link");
const INTEROP: StaticKey<Categories> = shared::FILE;
/// The page setup the sheet stores for its PDF export (`TRAME-IO-022`).
const PAGE: StaticKey<Categories> = StaticKey::<Categories>::new("page");
/// The rows and columns that stay on screen while the rest scrolls
/// (`TRAME-UI-029`).
const VIEW: StaticKey<Categories> = StaticKey::<Categories>::new("view");
/// The commands that add a new object to the sheet, homed in the creation bar
/// (`CHROME-152`).
const INSERT: StaticKey<Categories> = shared::INSERT;
/// The charts over the cells (`ambre-spec-charts.md`).
const CHART: StaticKey<Categories> = StaticKey::<Categories>::new("chart");
/// The pictures over the cells.
const PICTURE: StaticKey<Categories> = StaticKey::<Categories>::new("picture");
/// Commands that belong to the application shell rather than the document.
const GENERAL: StaticKey<Categories> = StaticKey::<Categories>::new("general");

/// The chords of the sort and of the sheet, as the mockup draws them
/// (`CHROME-457`). Sort takes `Alt` and no `Ctrl`, so a cell editor that
/// types a character on `Alt+S` keeps it.
const SORT_ASC_CHORD: KeyBinding = KeyBinding::new(ModifierKeys::ALT, Key::Char(KeyChar::S));
const SORT_DESC_CHORD: KeyBinding = KeyBinding::new(ModifierKeys::ALT_SHIFT, Key::Char(KeyChar::S));
const ADD_SHEET_CHORD: KeyBinding = KeyBinding::shift(Key::F(FunctionKey::F11));

// The labels are the ones the chrome shows today: the context-menu entries of
// `chrome::commands` and the toolbar `aria-label`s of `chrome::bars`. Those
// carried "Copy", "Bold" and "Undo" twice over.
//
// The clipboard rows name the shared identities and the shared chords. A copy
// is then the same command in every application and answers the legacy chord
// as well (`UI-THREAD-011`). Undo and Redo take the shared chord lists, which
// is where Ctrl+Y is declared beside Ctrl+Shift+Z.
commands! {
    BOLD = StaticKey::<Commands>::new("trame.format.bold"), words!("Bold"), Some(StaticKey::<Icons>::new("format-bold")), &[KeyBinding::primary(KeyChar::B)], FORMAT, ContextPanel;
    ITALIC = StaticKey::<Commands>::new("trame.format.italic"), words!("Italic"), Some(StaticKey::<Icons>::new("format-italic")), &[KeyBinding::primary(KeyChar::I)], FORMAT, ContextPanel;
    MERGE = StaticKey::<Commands>::new("trame.merge"), words!("Merge cells"), Some(StaticKey::<Icons>::new("table-merge-cells")), &[], STRUCTURE, ContextPanel;
    SORT_RANGE_ASC = StaticKey::<Commands>::new("trame.sort.range_asc"), words!("Sort A to Z"), Some(StaticKey::<Icons>::new("sort-ascending")), &[SORT_ASC_CHORD], SORT, ContextPanel;
    SORT_RANGE_DESC = StaticKey::<Commands>::new("trame.sort.range_desc"), words!("Sort Z to A"), Some(StaticKey::<Icons>::new("sort-descending")), &[SORT_DESC_CHORD], SORT, ContextPanel;
    FILTER_COLUMN = StaticKey::<Commands>::new("trame.filter.column"), words!("Filter the column"), Some(StaticKey::<Icons>::new("filter")), &[KeyBinding::primary_shift(KeyChar::L)], FILTER, ContextPanel;
    COPY = shared::COPY, words!("Copy"), Some(StaticKey::<Icons>::new("content-copy")), shared::COPY_CHORDS, CLIPBOARD, ContextMenu;
    CUT = shared::CUT, words!("Cut"), Some(StaticKey::<Icons>::new("content-cut")), shared::CUT_CHORDS, CLIPBOARD, ContextMenu;
    PASTE = shared::PASTE, words!("Paste"), Some(StaticKey::<Icons>::new("content-paste")), shared::PASTE_CHORDS, CLIPBOARD, ContextMenu;
    IMPORT = StaticKey::<Commands>::new("trame.interop.import"), words!("Import a file..."), Some(StaticKey::<Icons>::new("import")), shared::IMPORT_CHORDS, INTEROP, AmbreMenu;
    UNDO = StaticKey::<Commands>::new("trame.history.undo"), words!("Undo"), Some(StaticKey::<Icons>::new("undo")), shared::UNDO_CHORDS, HISTORY, AmbreMenu;
    REDO = StaticKey::<Commands>::new("trame.history.redo"), words!("Redo"), Some(StaticKey::<Icons>::new("redo")), shared::REDO_CHORDS, HISTORY, AmbreMenu;
    INSERT_ROW_ABOVE = StaticKey::<Commands>::new("trame.row.insert_above"), words!("Insert a row above"), Some(StaticKey::<Icons>::new("table-row-plus-before")), &[], STRUCTURE, ContextPanel;
    INSERT_ROW_BELOW = StaticKey::<Commands>::new("trame.row.insert_below"), words!("Insert a row below"), Some(StaticKey::<Icons>::new("table-row-plus-after")), &[], STRUCTURE, ContextPanel;
    INSERT_COL_LEFT = StaticKey::<Commands>::new("trame.col.insert_left"), words!("Insert a column to the left"), Some(StaticKey::<Icons>::new("table-column-plus-before")), &[], STRUCTURE, ContextPanel;
    INSERT_COL_RIGHT = StaticKey::<Commands>::new("trame.col.insert_right"), words!("Insert a column to the right"), Some(StaticKey::<Icons>::new("table-column-plus-after")), &[], STRUCTURE, ContextPanel;
    DELETE_ROWS = StaticKey::<Commands>::new("trame.row.delete"), words!("Delete row"), Some(StaticKey::<Icons>::new("table-row-remove")), &[], STRUCTURE, ContextPanel;
    DELETE_COLS = StaticKey::<Commands>::new("trame.col.delete"), words!("Delete column"), Some(StaticKey::<Icons>::new("table-column-remove")), &[], STRUCTURE, ContextPanel;
    ADD_SHEET = StaticKey::<Commands>::new("trame.sheet.add"), words!("Add a sheet"), Some(StaticKey::<Icons>::new("plus")), &[ADD_SHEET_CHORD], STRUCTURE, ContextPanel;
    UNMERGE = StaticKey::<Commands>::new("trame.unmerge"), words!("Unmerge"), Some(StaticKey::<Icons>::new("table-split-cell")), &[], STRUCTURE, ContextPanel;
    MERGE_ACROSS = StaticKey::<Commands>::new("trame.merge.across"), words!("Merge horizontally"), Some(StaticKey::<Icons>::new("table-merge-cells")), &[], STRUCTURE, ContextPanel;
    MERGE_DOWN = StaticKey::<Commands>::new("trame.merge.down"), words!("Merge vertically"), Some(StaticKey::<Icons>::new("arrow-collapse-vertical")), &[], STRUCTURE, ContextPanel;
    SORT_SHEET_ASC = StaticKey::<Commands>::new("trame.sort.sheet_asc"), words!("Sort sheet by column (asc)"), Some(StaticKey::<Icons>::new("sort")), &[], SORT, ContextPanel;
    SORT_SHEET_DESC = StaticKey::<Commands>::new("trame.sort.sheet_desc"), words!("Sort sheet by column (desc)"), Some(StaticKey::<Icons>::new("sort")), &[], SORT, ContextPanel;
    SORT_RANGE_MULTI = StaticKey::<Commands>::new("trame.sort.range_multi"), words!("Sort range..."), Some(StaticKey::<Icons>::new("sort-variant")), &[], SORT, ContextPanel;
    CLEAR_FILTER = StaticKey::<Commands>::new("trame.filter.clear"), words!("Remove filter"), Some(StaticKey::<Icons>::new("filter-off")), &[], FILTER, ContextPanel;
    FIND = StaticKey::<Commands>::new("trame.find.open"), words!("Find and replace..."), Some(StaticKey::<Icons>::new("search")), &[KeyBinding::primary(KeyChar::F)], FIND_REPLACE, AmbreMenu;
    REPLACE = StaticKey::<Commands>::new("trame.find.replace"), words!("Replace"), None, &[KeyBinding::primary(KeyChar::H)], FIND_REPLACE, AmbreMenu;
    IMPORT_CSV = StaticKey::<Commands>::new("trame.interop.import_csv"), words!("Import CSV"), Some(StaticKey::<Icons>::new("import")), &[], INTEROP, AmbreMenu;
    EXPORT_CSV = StaticKey::<Commands>::new("trame.interop.export_csv"), words!("Export CSV"), Some(StaticKey::<Icons>::new("export")), &[], INTEROP, AmbreMenu;
    IMPORT_XLSX = StaticKey::<Commands>::new("trame.interop.import_xlsx"), words!("Import Excel workbook"), Some(StaticKey::<Icons>::new("import")), &[], INTEROP, AmbreMenu;
    EXPORT_XLSX = StaticKey::<Commands>::new("trame.interop.export_xlsx"), words!("Export Excel workbook"), Some(StaticKey::<Icons>::new("export")), &[], INTEROP, AmbreMenu;
    IMPORT_ODS = StaticKey::<Commands>::new("trame.interop.import_ods"), words!("Import OpenDocument spreadsheet"), Some(StaticKey::<Icons>::new("import")), &[], INTEROP, AmbreMenu;
    EXPORT_ODS = StaticKey::<Commands>::new("trame.interop.export_ods"), words!("Export OpenDocument spreadsheet"), Some(StaticKey::<Icons>::new("export")), &[], INTEROP, AmbreMenu;
    EXPORT_PDF = StaticKey::<Commands>::new("trame.interop.export_pdf"), words!("Export PDF"), Some(StaticKey::<Icons>::new("export")), &[], INTEROP, AmbreMenu;
    EXPORT_PDF_SELECTION = StaticKey::<Commands>::new("trame.interop.export_pdf_selection"), words!("Export selection as PDF"), Some(StaticKey::<Icons>::new("export")), &[], INTEROP, AmbreMenu;
    PAGE_PORTRAIT = StaticKey::<Commands>::new("trame.page.portrait"), words!("Page setup: portrait"), None, &[], PAGE, ContextPanel;
    PAGE_LANDSCAPE = StaticKey::<Commands>::new("trame.page.landscape"), words!("Page setup: landscape"), None, &[], PAGE, ContextPanel;
    PAPER_A4 = StaticKey::<Commands>::new("trame.page.paper_a4"), words!("Page setup: A4 paper"), None, &[], PAGE, ContextPanel;
    PAPER_A3 = StaticKey::<Commands>::new("trame.page.paper_a3"), words!("Page setup: A3 paper"), None, &[], PAGE, ContextPanel;
    PAPER_LETTER = StaticKey::<Commands>::new("trame.page.paper_letter"), words!("Page setup: Letter paper"), None, &[], PAGE, ContextPanel;
    PAPER_LEGAL = StaticKey::<Commands>::new("trame.page.paper_legal"), words!("Page setup: Legal paper"), None, &[], PAGE, ContextPanel;
    MARGINS_NORMAL = StaticKey::<Commands>::new("trame.page.margins_normal"), words!("Page setup: normal margins"), None, &[], PAGE, ContextPanel;
    MARGINS_NARROW = StaticKey::<Commands>::new("trame.page.margins_narrow"), words!("Page setup: narrow margins"), None, &[], PAGE, ContextPanel;
    MARGINS_WIDE = StaticKey::<Commands>::new("trame.page.margins_wide"), words!("Page setup: wide margins"), None, &[], PAGE, ContextPanel;
    SAVE_FILE = StaticKey::<Commands>::new("trame.interop.save_file"), words!("Save to a file (.ambre, not encrypted)"), Some(StaticKey::<Icons>::new("content-save")), &[], INTEROP, AmbreMenu;
    SAVE_SEALED_FILE = StaticKey::<Commands>::new("trame.interop.save_sealed_file"), words!("Save to an encrypted file (.ambre)..."), Some(StaticKey::<Icons>::new("lock-outline")), &[], INTEROP, AmbreMenu;
    FREEZE_ROWS = StaticKey::<Commands>::new("trame.view.freeze_rows"), words!("Freeze up to this row"), None, &[], VIEW, ContextPanel;
    FREEZE_COLS = StaticKey::<Commands>::new("trame.view.freeze_cols"), words!("Freeze up to this column"), None, &[], VIEW, ContextPanel;
    UNFREEZE = StaticKey::<Commands>::new("trame.view.unfreeze"), words!("Unfreeze rows and columns"), None, &[], VIEW, ContextPanel;
    // `Shift+1` types `!` into a cell, so the board alone takes it (`CHROME-388`).
    FIT_WINDOW = StaticKey::<Commands>::new("trame.view.fit_window"), words!("Fit to window"), None, shared::FIT_CHORDS, VIEW, StatusBar;
    ZOOM_TO_SELECTION = StaticKey::<Commands>::new("trame.view.zoom_to_selection"), words!("Zoom to selection"), None, &[], VIEW, StatusBar;
    PALETTE = StaticKey::<Commands>::new("trame.palette.open"), words!("Command palette"), None, &[KeyBinding::primary(KeyChar::K)], GENERAL, AmbreMenu;
    INSERT_FUNCTION = StaticKey::<Commands>::new("trame.insert.function"), words!("Insert a function"), Some(StaticKey::<Icons>::new("function-variant")), &[], INSERT, CreationBar;
    // A chart of the selection, made at once (`TRAME-UI-334`). The others act
    // on the selected chart.
    INSERT_CHART = StaticKey::<Commands>::new("trame.insert.chart"), words!("Insert a chart"), Some(StaticKey::<Icons>::new("chart-column")), &[], INSERT, CreationBar;
    // The picture stands on the active cell. The others act on the selected one.
    INSERT_PICTURE = StaticKey::<Commands>::new("trame.insert.picture"), words!("Insert a picture"), Some(StaticKey::<Icons>::new("image")), &[], INSERT, CreationBar;
    PICTURE_FRONT = StaticKey::<Commands>::new("trame.picture.front"), words!("Bring the picture to front"), Some(StaticKey::<Icons>::new("bring-to-front")), &[], PICTURE, ContextPanel;
    PICTURE_BACK = StaticKey::<Commands>::new("trame.picture.back"), words!("Send the picture to back"), Some(StaticKey::<Icons>::new("send-to-back")), &[], PICTURE, ContextPanel;
    DUPLICATE_PICTURE = StaticKey::<Commands>::new("trame.picture.duplicate"), words!("Duplicate the picture"), Some(StaticKey::<Icons>::new("content-copy")), &[], PICTURE, ContextPanel;
    DELETE_PICTURE = StaticKey::<Commands>::new("trame.picture.delete"), words!("Delete the picture"), Some(StaticKey::<Icons>::new("delete")), &[], PICTURE, ContextPanel;
    // The panel asks for the source and the place, then makes the table.
    INSERT_PIVOT = StaticKey::<Commands>::new("trame.insert.pivot"), words!("Insert a pivot table"), Some(StaticKey::<Icons>::new("table-pivot")), &[], INSERT, CreationBar;
    // The field of the comments section, which the bar and the cell menu open
    // (`CHROME-181`, `TRAME-UI-225`).
    COMMENT = StaticKey::<Commands>::new("trame.comment.add"), words!(ctxt = "commands", "Comment"), Some(StaticKey::<Icons>::new("comment-outline")), &[], INSERT, CreationBar;
    NEXT_CHART = StaticKey::<Commands>::new("trame.chart.next"), words!("Select the next chart or picture"), None, &[], CHART, ContextMenu;
    CHART_FRONT = StaticKey::<Commands>::new("trame.chart.front"), words!("Bring the chart to front"), Some(StaticKey::<Icons>::new("bring-to-front")), &[], CHART, ContextPanel;
    CHART_BACK = StaticKey::<Commands>::new("trame.chart.back"), words!("Send the chart to back"), Some(StaticKey::<Icons>::new("send-to-back")), &[], CHART, ContextPanel;
    DUPLICATE_CHART = StaticKey::<Commands>::new("trame.chart.duplicate"), words!("Duplicate the chart"), Some(StaticKey::<Icons>::new("content-copy")), &[], CHART, ContextPanel;
    SWITCH_CHART = StaticKey::<Commands>::new("trame.chart.switch"), words!("Switch rows and columns"), None, &[], CHART, ContextPanel;
    // A reader takes a picture too: it writes nothing (`CHART-049`).
    COPY_CHART_PICTURE = StaticKey::<Commands>::new("trame.chart.copy_picture"), words!("Copy as a picture"), Some(StaticKey::<Icons>::new("image")), &[], CHART, ContextPanel;
    SAVE_CHART_PICTURE = StaticKey::<Commands>::new("trame.chart.save_picture"), words!("Save as a picture..."), Some(StaticKey::<Icons>::new("image-down")), &[], CHART, ContextPanel;
    DELETE_CHART = StaticKey::<Commands>::new("trame.chart.delete"), words!("Delete the chart"), Some(StaticKey::<Icons>::new("delete")), &[], CHART, ContextPanel;
    // The toggle of the number section, beside the decimal steps. A press
    // flips the grouping the active cell shows (`TRAME-331`).
    GROUPING = StaticKey::<Commands>::new("trame.format.grouping"), words!("Group thousands"), Some(StaticKey::<Icons>::new("format-grouping")), &[], FORMAT, ContextPanel;
    // The data tools: each opens its section of the panel, empty over a
    // selection without a rule (`TRAME-UI-234`, `TRAME-UI-238`).
    DATA_VALIDATION = StaticKey::<Commands>::new("trame.data.validation"), words!("Data validation..."), Some(StaticKey::<Icons>::new("list-checks")), &[], DATA, ContextPanel;
    COND_FORMAT = StaticKey::<Commands>::new("trame.data.cond_format"), words!("Conditional formatting..."), Some(StaticKey::<Icons>::new("paintbrush")), &[], DATA, ContextPanel;
    PROTECT = StaticKey::<Commands>::new("trame.data.protect"), words!("Protect cells..."), Some(StaticKey::<Icons>::new("lock")), &[], DATA, ContextPanel;
    NAME_CELLS = StaticKey::<Commands>::new("trame.data.name"), words!("Name the cells..."), Some(StaticKey::<Icons>::new("tag")), &[], DATA, ContextPanel;
    // The two tools that show their result on the sheet before a press.
    REMOVE_DUPLICATES = StaticKey::<Commands>::new("trame.data.duplicates"), words!("Remove duplicate rows..."), Some(StaticKey::<Icons>::new("rows-duplicate")), &[], DATA, ContextPanel;
    SPLIT_TEXT = StaticKey::<Commands>::new("trame.data.split"), words!("Split the text into columns..."), Some(StaticKey::<Icons>::new("text-split")), &[], DATA, ContextPanel;
    FILTER_VIEW_SAVE = StaticKey::<Commands>::new("trame.filter_view.save"), words!("Save as a filter view"), Some(StaticKey::<Icons>::new("filter-plus")), &[], FILTER, ContextPanel;
    FILTER_VIEW_LEAVE = StaticKey::<Commands>::new("trame.filter_view.leave"), words!("Close the filter view"), Some(StaticKey::<Icons>::new("filter-off")), &[], FILTER, ContextPanel;
    // The link of the active cell, from its context menu: a touch screen
    // has no modifier to follow it with (`TRAME-UI-228`).
    OPEN_LINK = StaticKey::<Commands>::new("trame.link.open"), words!("Open link"), Some(StaticKey::<Icons>::new("open-in-new")), &[], LINK, ContextMenu;
    REMOVE_LINK = StaticKey::<Commands>::new("trame.link.remove"), words!("Remove link"), Some(StaticKey::<Icons>::new("link-off")), &[], LINK, ContextMenu;
    // The grid reads these chords itself, a caret in a text field keeps them
    // (`TRAME-UI-397`).
    JUMP_UP = StaticKey::<Commands>::new("trame.jump.up"), words!("Go to the edge of the block, up"), None, &[KeyBinding::new(ModifierKeys::PRIMARY, Key::ArrowUp)], VIEW, ContextMenu;
    JUMP_DOWN = StaticKey::<Commands>::new("trame.jump.down"), words!("Go to the edge of the block, down"), None, &[KeyBinding::new(ModifierKeys::PRIMARY, Key::ArrowDown)], VIEW, ContextMenu;
    JUMP_LEFT = StaticKey::<Commands>::new("trame.jump.left"), words!("Go to the edge of the block, left"), None, &[KeyBinding::new(ModifierKeys::PRIMARY, Key::ArrowLeft)], VIEW, ContextMenu;
    JUMP_RIGHT = StaticKey::<Commands>::new("trame.jump.right"), words!("Go to the edge of the block, right"), None, &[KeyBinding::new(ModifierKeys::PRIMARY, Key::ArrowRight)], VIEW, ContextMenu;
    SELECT_UP = StaticKey::<Commands>::new("trame.select.up"), words!("Select to the edge of the block, up"), None, &[KeyBinding::new(ModifierKeys::PRIMARY_SHIFT, Key::ArrowUp)], VIEW, ContextMenu;
    SELECT_DOWN = StaticKey::<Commands>::new("trame.select.down"), words!("Select to the edge of the block, down"), None, &[KeyBinding::new(ModifierKeys::PRIMARY_SHIFT, Key::ArrowDown)], VIEW, ContextMenu;
    SELECT_LEFT = StaticKey::<Commands>::new("trame.select.left"), words!("Select to the edge of the block, left"), None, &[KeyBinding::new(ModifierKeys::PRIMARY_SHIFT, Key::ArrowLeft)], VIEW, ContextMenu;
    SELECT_RIGHT = StaticKey::<Commands>::new("trame.select.right"), words!("Select to the edge of the block, right"), None, &[KeyBinding::new(ModifierKeys::PRIMARY_SHIFT, Key::ArrowRight)], VIEW, ContextMenu;
    // Last, so the palette keeps the rows of the mockup on top. The chord
    // rides the browser `paste` event, as a paste does (`TRAME-UI-174`).
    PASTE_PLAIN = shared::PASTE_PLAIN, words!("Paste as plain text"), Some(StaticKey::<Icons>::new("content-paste")), shared::PASTE_PLAIN_CHORDS, CLIPBOARD, ContextMenu;
    // One part of the copied cells (`TRAME-UI-390`).
    PASTE_VALUES = StaticKey::<Commands>::new("trame.paste.values"), words!("Paste values"), Some(StaticKey::<Icons>::new("paste-values")), &[], CLIPBOARD, ContextMenu;
    PASTE_FORMULAS = StaticKey::<Commands>::new("trame.paste.formulas"), words!("Paste formulas"), Some(StaticKey::<Icons>::new("paste-formulas")), &[], CLIPBOARD, ContextMenu;
    PASTE_FORMATS = StaticKey::<Commands>::new("trame.paste.formats"), words!("Paste formats"), Some(StaticKey::<Icons>::new("paste-formats")), &[], CLIPBOARD, ContextMenu;
    PASTE_TURNED = StaticKey::<Commands>::new("trame.paste.turned"), words!("Paste rows as columns"), Some(StaticKey::<Icons>::new("paste-turned")), &[], CLIPBOARD, ContextMenu;
}

/// The commands that change no document: the page of a reader keeps these
/// alone (`CHROME-696`, `CHROME-701`).
pub const READS: &[StaticKey<Commands>] = &[
    COPY,
    FIND,
    EXPORT_CSV,
    EXPORT_XLSX,
    EXPORT_ODS,
    EXPORT_PDF,
    EXPORT_PDF_SELECTION,
    SAVE_FILE,
    SAVE_SEALED_FILE,
    FIT_WINDOW,
    ZOOM_TO_SELECTION,
    PALETTE,
    OPEN_LINK,
    NEXT_CHART,
    JUMP_UP,
    JUMP_DOWN,
    JUMP_LEFT,
    JUMP_RIGHT,
    SELECT_UP,
    SELECT_DOWN,
    SELECT_LEFT,
    SELECT_RIGHT,
    COPY_CHART_PICTURE,
    SAVE_CHART_PICTURE,
    // It opens the popover, which offers a reader a view of their own.
    FILTER_COLUMN,
    FILTER_VIEW_LEAVE,
];

/// The file entries of the Ambre menu (`CHROME-298`, `CHROME-300`). The
/// first three rows of Export are the formats of the mockup, then each other
/// format Trame writes. The `.ambre` saves and the import of one format stay
/// in the palette (`CHROME-307`).
pub const FILE_MENU: ambre_commands::FileMenu = ambre_commands::FileMenu {
    import: IMPORT,
    find: FIND,
    exports: &[
        export_row(
            EXPORT_XLSX,
            ambre_commands::words!("Microsoft Excel (.xlsx)"),
            ExportGlyph::Download,
        ),
        export_row(
            EXPORT_CSV,
            ambre_commands::words!("Comma-separated values (.csv)"),
            ExportGlyph::Download,
        ),
        export_row(
            EXPORT_PDF,
            ambre_commands::words!("PDF (.pdf)..."),
            ExportGlyph::Print,
        ),
        export_row(
            EXPORT_ODS,
            ambre_commands::words!("OpenDocument spreadsheet (.ods)"),
            ExportGlyph::Download,
        ),
        export_row(
            EXPORT_PDF_SELECTION,
            ambre_commands::words!("Selection as PDF (.pdf)"),
            ExportGlyph::Print,
        ),
    ],
    palette_only: &[
        SAVE_FILE,
        SAVE_SEALED_FILE,
        IMPORT_CSV,
        IMPORT_XLSX,
        IMPORT_ODS,
    ],
    view_rows: &[],
    setup_rows: &[],
};

/// The commands whose home region does not show them. The palette names the
/// home of a command as the place to find it, so it tags none of these
/// (`CHROME-157`). `just commands` holds the list against the controls
/// (`ARCH-155`).
pub const UNTAGGED: &[StaticKey<Commands>] = &[
    PALETTE,
    REPLACE,
    UNDO,
    REDO,
    SAVE_FILE,
    SAVE_SEALED_FILE,
    IMPORT_CSV,
    IMPORT_XLSX,
    IMPORT_ODS,
    ADD_SHEET,
    NEXT_CHART,
    JUMP_UP,
    JUMP_DOWN,
    JUMP_LEFT,
    JUMP_RIGHT,
    SELECT_UP,
    SELECT_DOWN,
    SELECT_LEFT,
    SELECT_RIGHT,
];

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

/// The label a view shows for `id`, in `locale`. `None` for a command Trame
/// does not declare.
///
/// The one reader of a command's title. A view that wants a label calls this
/// and never writes one of its own (`UI-THREAD-019`).
pub fn title(
    id: StaticKey<Commands>,
    locale: &Locale,
) -> Option<ambre_core::Validated<ambre_commands::CommandTitle>> {
    ambre_commands::find(COMMANDS, id).map(|c| c.title.pick(locale))
}

/// The icon handle `id` declares, if it has one. The chrome resolves it to the
/// asset (`chrome::icons`).
pub fn icon(id: StaticKey<Commands>) -> Option<StaticKey<Icons>> {
    ambre_commands::find(COMMANDS, id).and_then(|c| c.icon)
}

/// The command that adds a sheet after the last of the `tabs`, named
/// `Sheet<n>`, `n` its position from 1. The `+` of the tab strip and Add a
/// sheet both send it (`CHROME-457`). The name always obeys the rule, and
/// the Logic thread makes a taken one free (`TRAME-078`).
#[must_use]
pub fn add_sheet_command(tabs: &[crate::message::SheetTab]) -> TrameCommand {
    TrameCommand::CreateSheet {
        name: crate::message::SheetName::numbered(tabs.len() + 1),
    }
}

/// Bind Trame's chords into the launcher's keymap.
///
/// Every chord comes from the table, so a chord is declared beside the command
/// it triggers and nowhere else. The clipboard chords are the exception the
/// shared crate holds: the table declares them so a surface announces them.
/// `Keymap::bind_table` leaves them out because the browser raises those events
/// itself (`ambre-spec-commands.md`, `UI-THREAD-011`).
///
/// Host-compiled, beside the table it reads, so a test resolves a chord without
/// a browser.
pub fn bind_keys(keymap: &mut Keymap) {
    keymap.bind_table(COMMANDS);
}

/// Translate a Trame `StaticKey<Commands>` into the `TrameCommand` the Logic
/// thread expects. `None` for a command Trame does not own, and for one
/// `chrome::TrameHandler` resolves before the bus.
pub fn command_to_app(id: StaticKey<Commands>) -> Option<TrameCommand> {
    use crate::message::{FreezeIntent, PageMargins, PageOrientation, PageSetupPatch, PaperSize};
    let page = |patch: PageSetupPatch| TrameCommand::SetPageSetup {
        sheet_id: None,
        patch,
    };
    let paper = |size: PaperSize| {
        page(PageSetupPatch {
            paper: Some(size),
            ..PageSetupPatch::default()
        })
    };
    let margins = |bands: PageMargins| {
        page(PageSetupPatch {
            margins: Some(bands),
            ..PageSetupPatch::default()
        })
    };
    // The identities are constants of a derived `PartialEq` type, so they are
    // patterns. That means one decision over the identity string, and no
    // literal repeated beside the table that declares it.
    let cmd = match id {
        UNDO => TrameCommand::Undo,
        REDO => TrameCommand::Redo,
        INSERT_ROW_ABOVE => TrameCommand::InsertRowAbove,
        INSERT_ROW_BELOW => TrameCommand::InsertRowBelow,
        INSERT_COL_LEFT => TrameCommand::InsertColLeft,
        INSERT_COL_RIGHT => TrameCommand::InsertColRight,
        DELETE_ROWS => TrameCommand::DeleteSelectedRows,
        DELETE_COLS => TrameCommand::DeleteSelectedCols,
        MERGE => TrameCommand::MergeSelection,
        UNMERGE => TrameCommand::UnmergeActive,
        MERGE_ACROSS => TrameCommand::MergeSelectionLines {
            lines: crate::message::MergeLines::Rows,
        },
        MERGE_DOWN => TrameCommand::MergeSelectionLines {
            lines: crate::message::MergeLines::Cols,
        },
        SORT_RANGE_ASC => TrameCommand::SortSelectionAsc,
        SORT_RANGE_DESC => TrameCommand::SortSelectionDesc,
        SORT_SHEET_ASC => TrameCommand::SortSheetAsc,
        SORT_SHEET_DESC => TrameCommand::SortSheetDesc,
        CLEAR_FILTER => TrameCommand::ClearActiveFilter,
        FREEZE_ROWS => TrameCommand::Freeze(FreezeIntent::RowsThroughActive),
        FREEZE_COLS => TrameCommand::Freeze(FreezeIntent::ColsThroughActive),
        UNFREEZE => TrameCommand::Freeze(FreezeIntent::Clear),
        // The link of the active cell comes off; its text stays
        // (`TRAME-FEAT-078`).
        REMOVE_LINK => TrameCommand::SetCellLink { link: None },
        // Only the Logic thread knows the used range, and the grid frames
        // its reply (`CHROME-278`).
        FIT_WINDOW => TrameCommand::RequestUsedRange,
        // Parameterless: the Logic thread serializes the active sheet itself.
        EXPORT_CSV => TrameCommand::export(crate::message::TrameExport::Csv {
            sheet_id: None,
            delimiter: None,
            range: None,
        }),
        // The whole workbook, every sheet, as Excel (`trame-import-export`).
        EXPORT_XLSX => TrameCommand::export(crate::message::TrameExport::Xlsx),
        // The whole workbook as an OpenDocument spreadsheet, as the Excel
        // export writes it (`trame-import-export`).
        EXPORT_ODS => TrameCommand::export(crate::message::TrameExport::Ods),
        // The active sheet as pages, each column band fitted to the paper
        // and headed by the first row (`features/ambre-spec-trame-pdf-export.md`).
        EXPORT_PDF => TrameCommand::export(crate::message::TrameExport::Pdf(
            crate::message::PdfExport {
                range: crate::message::PrintRange::UsedRange,
                fit: crate::message::PrintFit::Width,
                title_row: crate::message::TitleRow::Repeated,
                page: crate::message::PageSetupPatch::default(),
                language: ambre_commands::shown_locale(),
            },
        )),
        // The same, over the live selection alone.
        EXPORT_PDF_SELECTION => TrameCommand::export(crate::message::TrameExport::Pdf(
            crate::message::PdfExport {
                range: crate::message::PrintRange::Selection,
                fit: crate::message::PrintFit::Width,
                title_row: crate::message::TitleRow::Repeated,
                page: crate::message::PageSetupPatch::default(),
                language: ambre_commands::shown_locale(),
            },
        )),
        // The page setup of the active sheet, one field at a time, so two
        // peers changing two fields keep both (`TRAME-IO-086`).
        PAGE_PORTRAIT => page(PageSetupPatch {
            orientation: Some(PageOrientation::Portrait),
            ..PageSetupPatch::default()
        }),
        PAGE_LANDSCAPE => page(PageSetupPatch {
            orientation: Some(PageOrientation::Landscape),
            ..PageSetupPatch::default()
        }),
        PAPER_A4 => paper(PaperSize::A4),
        PAPER_A3 => paper(PaperSize::A3),
        PAPER_LETTER => paper(PaperSize::Letter),
        PAPER_LEGAL => paper(PaperSize::Legal),
        MARGINS_NORMAL => margins(PageMargins::NORMAL),
        MARGINS_NARROW => margins(PageMargins::NARROW),
        MARGINS_WIDE => margins(PageMargins::WIDE),
        // The native file, which drops nothing (`DOCFILE-001`). Also
        // parameterless, and also served by the Logic thread -- there because
        // the container's header carries the document's identity.
        SAVE_FILE => TrameCommand::export(crate::message::TrameExport::Ambre),
        // The Logic thread reads which way each toggle turns (`TRAME-440`).
        BOLD => TrameCommand::ToggleCellStyle {
            toggle: StyleToggle::Bold,
        },
        ITALIC => TrameCommand::ToggleCellStyle {
            toggle: StyleToggle::Italic,
        },
        GROUPING => TrameCommand::ToggleCellStyle {
            toggle: StyleToggle::Grouping,
        },
        // FILTER_COLUMN, FIND / REPLACE and the clipboard commands are UI-only
        // intents the handler resolves first. FILTER_COLUMN opens the popover,
        // and FIND/REPLACE open the find/replace panel. None has a direct
        // command here.
        _ => return None,
    };
    Some(cmd)
}

/// One choice of the options dialog of the PDF export.
type PdfChoice<T> = ambre_commands::options::Choice<T>;

/// The cells the PDF export prints, the used range first.
const PDF_RANGES: &[PdfChoice<crate::message::PrintRange>] = &[
    PdfChoice {
        value: crate::message::PrintRange::UsedRange,
        words: ambre_commands::words!("The used range of the sheet"),
    },
    PdfChoice {
        value: crate::message::PrintRange::Selection,
        words: ambre_commands::words!("The selection"),
    },
];

/// The scale the cells print at, the page width first.
const PDF_FITS: &[PdfChoice<crate::message::PrintFit>] = &[
    PdfChoice {
        value: crate::message::PrintFit::Width,
        words: ambre_commands::words!("Fit to the page width"),
    },
    PdfChoice {
        value: crate::message::PrintFit::ActualSize,
        words: ambre_commands::words!("Actual size"),
    },
];

/// Whether the first row heads each page, repeated first.
const PDF_TITLE_ROWS: &[PdfChoice<crate::message::TitleRow>] = &[
    PdfChoice {
        value: crate::message::TitleRow::Repeated,
        words: ambre_commands::words!("On each page"),
    },
    PdfChoice {
        value: crate::message::TitleRow::Off,
        words: ambre_commands::words!("On the first page alone"),
    },
];

/// The words of a page field left as the sheet stores it.
const AS_STORED: ambre_commands::TitleWords =
    ambre_commands::words!("As the page setup of the sheet");

/// The paper of this export alone, the stored one first.
const PDF_PAPERS: &[PdfChoice<Option<crate::message::PaperSize>>] = &[
    PdfChoice {
        value: None,
        words: AS_STORED,
    },
    PdfChoice {
        value: Some(crate::message::PaperSize::A4),
        words: ambre_commands::words!("A4"),
    },
    PdfChoice {
        value: Some(crate::message::PaperSize::A3),
        words: ambre_commands::words!("A3"),
    },
    PdfChoice {
        value: Some(crate::message::PaperSize::Letter),
        words: ambre_commands::words!("Letter"),
    },
    PdfChoice {
        value: Some(crate::message::PaperSize::Legal),
        words: ambre_commands::words!("Legal"),
    },
];

/// The orientation of this export alone, the stored one first.
const PDF_ORIENTATIONS: &[PdfChoice<Option<crate::message::PageOrientation>>] = &[
    PdfChoice {
        value: None,
        words: AS_STORED,
    },
    PdfChoice {
        value: Some(crate::message::PageOrientation::Portrait),
        words: ambre_commands::words!("Portrait"),
    },
    PdfChoice {
        value: Some(crate::message::PageOrientation::Landscape),
        words: ambre_commands::words!("Landscape"),
    },
];

/// The margins of this export alone, the stored ones first.
const PDF_MARGINS: &[PdfChoice<Option<crate::message::PageMargins>>] = &[
    PdfChoice {
        value: None,
        words: AS_STORED,
    },
    PdfChoice {
        value: Some(crate::message::PageMargins::NORMAL),
        words: ambre_commands::words!("Normal"),
    },
    PdfChoice {
        value: Some(crate::message::PageMargins::NARROW),
        words: ambre_commands::words!("Narrow"),
    },
    PdfChoice {
        value: Some(crate::message::PageMargins::WIDE),
        words: ambre_commands::words!("Wide"),
    },
];

/// What the row `PDF (.pdf)...` asks before it writes the file
/// (`CHROME-303`, `TRAME-IO-099`). Each first choice is what the row wrote
/// before it asked. That is the used range, fitted to the width, its first
/// row repeated, on the stored page setup. A page field the person sets prints
/// this export alone, and writes nothing (`TRAME-IO-031`, `TRAME-IO-100`).
#[must_use]
pub fn pdf_options() -> ambre_commands::options::OptionsAsk<TrameCommand> {
    use ambre_commands::options::{Answers, Choice, OptionsAsk, Question, Questions};
    use ambre_core::index::Pos;
    // The order of the questions, which `build` reads back.
    const RANGE: Pos<Questions> = Pos::new(0);
    const FIT: Pos<Questions> = Pos::new(1);
    const TITLE_ROW: Pos<Questions> = Pos::new(2);
    const PAPER: Pos<Questions> = Pos::new(3);
    const ORIENTATION: Pos<Questions> = Pos::new(4);
    const MARGINS: Pos<Questions> = Pos::new(5);
    let build = |answers: &Answers| {
        Some(TrameCommand::export(crate::message::TrameExport::Pdf(
            crate::message::PdfExport {
                range: Choice::chosen(PDF_RANGES, answers.pick(RANGE))?,
                fit: Choice::chosen(PDF_FITS, answers.pick(FIT))?,
                title_row: Choice::chosen(PDF_TITLE_ROWS, answers.pick(TITLE_ROW))?,
                page: crate::message::PageSetupPatch {
                    paper: Choice::chosen(PDF_PAPERS, answers.pick(PAPER))?,
                    orientation: Choice::chosen(PDF_ORIENTATIONS, answers.pick(ORIENTATION))?,
                    margins: Choice::chosen(PDF_MARGINS, answers.pick(MARGINS))?,
                },
                language: ambre_commands::shown_locale(),
            },
        )))
    };
    OptionsAsk {
        title: ambre_commands::words!("Export as PDF"),
        notes: vec![ambre_commands::words!("The file holds the active sheet.")],
        questions: [
            Question::of(ambre_commands::words!("Cells"), PDF_RANGES),
            Question::of(ambre_commands::words!("Scale"), PDF_FITS),
            Question::of(ambre_commands::words!("First row"), PDF_TITLE_ROWS),
            Question::of(ambre_commands::words!("Paper"), PDF_PAPERS),
            Question::of(ambre_commands::words!("Orientation"), PDF_ORIENTATIONS),
            Question::of(ambre_commands::words!("Margins"), PDF_MARGINS),
        ]
        .into_iter()
        .collect(),
        build: Box::new(build),
    }
}

/// The unit tests of the commands module.
#[cfg(test)]
#[path = "commands_tests.rs"]
mod tests;
