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

use crate::message::TrameCommand;
use ambre_commands::{
    Command, ExportGlyph, FunctionKey, Home, Key, KeyBinding, KeyChar, Keymap, Locale,
    ModifierKeys, shared,
};
use ambre_core::{Categories, Commands, Icons, StaticKey};

use crate::ui::grid::CtxScope;

/// Declare one command per line: the constant, its identity, its label, its
/// icon, its default chord, its category and its home region (`CHROME-148`).
///
/// Each line carries the English label, then the French one. One line per
/// command is what makes the single declaration site real. A second label for
/// a command cannot be written without a second line here.
macro_rules! commands {
    ($($name:ident = $id:expr, $label:literal, $fr:literal, $icon:expr, $chords:expr, $category:expr, $home:ident;)*) => {
        $(pub const $name: StaticKey<Commands> = $id;)*

        /// Every command Trame contributes, described once. The launcher builds
        /// the command store and the keymap from this table. Every view of a
        /// command reads its label and its icon here (`UI-THREAD-019`).
        pub const COMMANDS: &[Command] = &[
            $(Command {
                id: $name,
                title: ambre_commands::TitleWords { en: $label, fr: $fr },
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
const FIND_REPLACE: StaticKey<Categories> = StaticKey::<Categories>::new("find");
const CLIPBOARD: StaticKey<Categories> = StaticKey::<Categories>::new("clipboard");
const INTEROP: StaticKey<Categories> = shared::FILE;
/// The page setup the sheet stores for its PDF export (`TRAME-IO-022`).
const PAGE: StaticKey<Categories> = StaticKey::<Categories>::new("page");
/// The rows and columns that stay on screen while the rest scrolls
/// (`TRAME-UI-029`).
const VIEW: StaticKey<Categories> = StaticKey::<Categories>::new("view");
/// The commands that add a new object to the sheet, homed in the creation bar
/// (`CHROME-152`).
const INSERT: StaticKey<Categories> = shared::INSERT;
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
    BOLD = StaticKey::<Commands>::new("trame.format.bold"), "Bold", "Gras", Some(StaticKey::<Icons>::new("format-bold")), &[KeyBinding::primary(KeyChar::B)], FORMAT, ContextPanel;
    ITALIC = StaticKey::<Commands>::new("trame.format.italic"), "Italic", "Italique", Some(StaticKey::<Icons>::new("format-italic")), &[KeyBinding::primary(KeyChar::I)], FORMAT, ContextPanel;
    MERGE = StaticKey::<Commands>::new("trame.merge"), "Merge cells", "Fusionner les cellules", Some(StaticKey::<Icons>::new("table-merge-cells")), &[], STRUCTURE, ContextPanel;
    SORT_RANGE_ASC = StaticKey::<Commands>::new("trame.sort.range_asc"), "Sort A to Z", "Trier de A \u{e0} Z", Some(StaticKey::<Icons>::new("sort-ascending")), &[SORT_ASC_CHORD], SORT, ContextPanel;
    SORT_RANGE_DESC = StaticKey::<Commands>::new("trame.sort.range_desc"), "Sort Z to A", "Trier de Z \u{e0} A", Some(StaticKey::<Icons>::new("sort-descending")), &[SORT_DESC_CHORD], SORT, ContextPanel;
    FILTER_COLUMN = StaticKey::<Commands>::new("trame.filter.column"), "Filter the column", "Filtrer la colonne", Some(StaticKey::<Icons>::new("filter")), &[KeyBinding::primary_shift(KeyChar::L)], FILTER, ContextPanel;
    COPY = shared::COPY, "Copy", "Copier", Some(StaticKey::<Icons>::new("content-copy")), shared::COPY_CHORDS, CLIPBOARD, ContextMenu;
    CUT = shared::CUT, "Cut", "Couper", Some(StaticKey::<Icons>::new("content-cut")), shared::CUT_CHORDS, CLIPBOARD, ContextMenu;
    PASTE = shared::PASTE, "Paste", "Coller", Some(StaticKey::<Icons>::new("content-paste")), shared::PASTE_CHORDS, CLIPBOARD, ContextMenu;
    IMPORT = StaticKey::<Commands>::new("trame.interop.import"), "Import a file...", "Importer un fichier...", Some(StaticKey::<Icons>::new("import")), shared::IMPORT_CHORDS, INTEROP, AmbreMenu;
    UNDO = StaticKey::<Commands>::new("trame.history.undo"), "Undo", "Annuler", Some(StaticKey::<Icons>::new("undo")), shared::UNDO_CHORDS, HISTORY, AmbreMenu;
    REDO = StaticKey::<Commands>::new("trame.history.redo"), "Redo", "R\u{e9}tablir", Some(StaticKey::<Icons>::new("redo")), shared::REDO_CHORDS, HISTORY, AmbreMenu;
    INSERT_ROW_ABOVE = StaticKey::<Commands>::new("trame.row.insert_above"), "Insert a row above", "Ins\u{e9}rer une ligne au-dessus", Some(StaticKey::<Icons>::new("table-row-plus-before")), &[], STRUCTURE, ContextPanel;
    INSERT_ROW_BELOW = StaticKey::<Commands>::new("trame.row.insert_below"), "Insert a row below", "Ins\u{e9}rer une ligne en dessous", Some(StaticKey::<Icons>::new("table-row-plus-after")), &[], STRUCTURE, ContextPanel;
    INSERT_COL_LEFT = StaticKey::<Commands>::new("trame.col.insert_left"), "Insert a column to the left", "Ins\u{e9}rer une colonne \u{e0} gauche", Some(StaticKey::<Icons>::new("table-column-plus-before")), &[], STRUCTURE, ContextPanel;
    INSERT_COL_RIGHT = StaticKey::<Commands>::new("trame.col.insert_right"), "Insert a column to the right", "Ins\u{e9}rer une colonne \u{e0} droite", Some(StaticKey::<Icons>::new("table-column-plus-after")), &[], STRUCTURE, ContextPanel;
    DELETE_ROWS = StaticKey::<Commands>::new("trame.row.delete"), "Delete row", "Supprimer la ligne", Some(StaticKey::<Icons>::new("table-row-remove")), &[], STRUCTURE, ContextPanel;
    DELETE_COLS = StaticKey::<Commands>::new("trame.col.delete"), "Delete column", "Supprimer la colonne", Some(StaticKey::<Icons>::new("table-column-remove")), &[], STRUCTURE, ContextPanel;
    ADD_SHEET = StaticKey::<Commands>::new("trame.sheet.add"), "Add a sheet", "Ajouter une feuille", Some(StaticKey::<Icons>::new("plus")), &[ADD_SHEET_CHORD], STRUCTURE, ContextPanel;
    UNMERGE = StaticKey::<Commands>::new("trame.unmerge"), "Unmerge", "D\u{e9}fusionner", Some(StaticKey::<Icons>::new("table-split-cell")), &[], STRUCTURE, ContextPanel;
    MERGE_ACROSS = StaticKey::<Commands>::new("trame.merge.across"), "Merge horizontally", "Fusionner horizontalement", Some(StaticKey::<Icons>::new("table-merge-cells")), &[], STRUCTURE, ContextPanel;
    MERGE_DOWN = StaticKey::<Commands>::new("trame.merge.down"), "Merge vertically", "Fusionner verticalement", Some(StaticKey::<Icons>::new("arrow-collapse-vertical")), &[], STRUCTURE, ContextPanel;
    SORT_SHEET_ASC = StaticKey::<Commands>::new("trame.sort.sheet_asc"), "Sort sheet by column (asc)", "Trier la feuille par colonne (croissant)", Some(StaticKey::<Icons>::new("sort")), &[], SORT, ContextPanel;
    SORT_SHEET_DESC = StaticKey::<Commands>::new("trame.sort.sheet_desc"), "Sort sheet by column (desc)", "Trier la feuille par colonne (d\u{e9}croissant)", Some(StaticKey::<Icons>::new("sort")), &[], SORT, ContextPanel;
    SORT_RANGE_MULTI = StaticKey::<Commands>::new("trame.sort.range_multi"), "Sort range...", "Trier la plage...", Some(StaticKey::<Icons>::new("sort-variant")), &[], SORT, ContextPanel;
    CLEAR_FILTER = StaticKey::<Commands>::new("trame.filter.clear"), "Remove filter", "Supprimer le filtre", Some(StaticKey::<Icons>::new("filter-off")), &[], FILTER, ContextPanel;
    FIND = StaticKey::<Commands>::new("trame.find.open"), "Find and replace", "Rechercher et remplacer", Some(StaticKey::<Icons>::new("search")), &[KeyBinding::primary(KeyChar::F)], FIND_REPLACE, AmbreMenu;
    REPLACE = StaticKey::<Commands>::new("trame.find.replace"), "Replace", "Remplacer", None, &[KeyBinding::primary(KeyChar::H)], FIND_REPLACE, AmbreMenu;
    IMPORT_CSV = StaticKey::<Commands>::new("trame.interop.import_csv"), "Import CSV", "Importer un CSV", Some(StaticKey::<Icons>::new("import")), &[], INTEROP, AmbreMenu;
    EXPORT_CSV = StaticKey::<Commands>::new("trame.interop.export_csv"), "Export CSV", "Exporter en CSV", Some(StaticKey::<Icons>::new("export")), &[], INTEROP, AmbreMenu;
    IMPORT_XLSX = StaticKey::<Commands>::new("trame.interop.import_xlsx"), "Import Excel workbook", "Importer un classeur Excel", Some(StaticKey::<Icons>::new("import")), &[], INTEROP, AmbreMenu;
    EXPORT_XLSX = StaticKey::<Commands>::new("trame.interop.export_xlsx"), "Export Excel workbook", "Exporter en classeur Excel", Some(StaticKey::<Icons>::new("export")), &[], INTEROP, AmbreMenu;
    IMPORT_ODS = StaticKey::<Commands>::new("trame.interop.import_ods"), "Import OpenDocument spreadsheet", "Importer un classeur OpenDocument", Some(StaticKey::<Icons>::new("import")), &[], INTEROP, AmbreMenu;
    EXPORT_ODS = StaticKey::<Commands>::new("trame.interop.export_ods"), "Export OpenDocument spreadsheet", "Exporter en classeur OpenDocument", Some(StaticKey::<Icons>::new("export")), &[], INTEROP, AmbreMenu;
    EXPORT_PDF = StaticKey::<Commands>::new("trame.interop.export_pdf"), "Export PDF", "Exporter en PDF", Some(StaticKey::<Icons>::new("export")), &[], INTEROP, AmbreMenu;
    EXPORT_PDF_SELECTION = StaticKey::<Commands>::new("trame.interop.export_pdf_selection"), "Export selection as PDF", "Exporter la s\u{e9}lection en PDF", Some(StaticKey::<Icons>::new("export")), &[], INTEROP, AmbreMenu;
    PAGE_PORTRAIT = StaticKey::<Commands>::new("trame.page.portrait"), "Page setup: portrait", "Mise en page\u{a0}: portrait", None, &[], PAGE, ContextPanel;
    PAGE_LANDSCAPE = StaticKey::<Commands>::new("trame.page.landscape"), "Page setup: landscape", "Mise en page\u{a0}: paysage", None, &[], PAGE, ContextPanel;
    PAPER_A4 = StaticKey::<Commands>::new("trame.page.paper_a4"), "Page setup: A4 paper", "Mise en page\u{a0}: papier A4", None, &[], PAGE, ContextPanel;
    PAPER_A3 = StaticKey::<Commands>::new("trame.page.paper_a3"), "Page setup: A3 paper", "Mise en page\u{a0}: papier A3", None, &[], PAGE, ContextPanel;
    PAPER_LETTER = StaticKey::<Commands>::new("trame.page.paper_letter"), "Page setup: Letter paper", "Mise en page\u{a0}: papier Letter", None, &[], PAGE, ContextPanel;
    PAPER_LEGAL = StaticKey::<Commands>::new("trame.page.paper_legal"), "Page setup: Legal paper", "Mise en page\u{a0}: papier Legal", None, &[], PAGE, ContextPanel;
    MARGINS_NORMAL = StaticKey::<Commands>::new("trame.page.margins_normal"), "Page setup: normal margins", "Mise en page\u{a0}: marges normales", None, &[], PAGE, ContextPanel;
    MARGINS_NARROW = StaticKey::<Commands>::new("trame.page.margins_narrow"), "Page setup: narrow margins", "Mise en page\u{a0}: marges \u{e9}troites", None, &[], PAGE, ContextPanel;
    MARGINS_WIDE = StaticKey::<Commands>::new("trame.page.margins_wide"), "Page setup: wide margins", "Mise en page\u{a0}: marges larges", None, &[], PAGE, ContextPanel;
    SAVE_FILE = StaticKey::<Commands>::new("trame.interop.save_file"), "Save to a file (.ambre, not encrypted)", "Enregistrer dans un fichier (.ambre, non chiffr\u{e9})", Some(StaticKey::<Icons>::new("content-save")), &[], INTEROP, AmbreMenu;
    SAVE_SEALED_FILE = StaticKey::<Commands>::new("trame.interop.save_sealed_file"), "Save to an encrypted file (.ambre)...", "Enregistrer dans un fichier chiffr\u{e9} (.ambre)...", Some(StaticKey::<Icons>::new("lock-outline")), &[], INTEROP, AmbreMenu;
    FREEZE_ROWS = StaticKey::<Commands>::new("trame.view.freeze_rows"), "Freeze up to this row", "Figer jusqu'\u{e0} cette ligne", None, &[], VIEW, ContextPanel;
    FREEZE_COLS = StaticKey::<Commands>::new("trame.view.freeze_cols"), "Freeze up to this column", "Figer jusqu'\u{e0} cette colonne", None, &[], VIEW, ContextPanel;
    UNFREEZE = StaticKey::<Commands>::new("trame.view.unfreeze"), "Unfreeze rows and columns", "Lib\u{e9}rer les lignes et les colonnes", None, &[], VIEW, ContextPanel;
    // `Shift+1` types `!` into a cell, so the board alone takes it (`CHROME-388`).
    FIT_WINDOW = StaticKey::<Commands>::new("trame.view.fit_window"), "Fit to window", "Ajuster \u{e0} la fen\u{ea}tre", None, shared::FIT_CHORDS, VIEW, StatusBar;
    ZOOM_TO_SELECTION = StaticKey::<Commands>::new("trame.view.zoom_to_selection"), "Zoom to selection", "Zoomer sur la s\u{e9}lection", None, &[], VIEW, StatusBar;
    PALETTE = StaticKey::<Commands>::new("trame.palette.open"), "Command palette", "Palette de commandes", None, &[KeyBinding::primary(KeyChar::K)], GENERAL, AmbreMenu;
    INSERT_FUNCTION = StaticKey::<Commands>::new("trame.insert.function"), "Insert a function", "Ins\u{e9}rer une fonction", Some(StaticKey::<Icons>::new("function-variant")), &[], INSERT, CreationBar;
    // The toggle of the number section, beside the decimal steps. A press
    // flips the grouping the active cell shows (`TRAME-331`).
    GROUPING = StaticKey::<Commands>::new("trame.format.grouping"), "Group thousands", "S\u{e9}parer les milliers", Some(StaticKey::<Icons>::new("format-grouping")), &[], FORMAT, ContextPanel;
}

/// The file entries of the Ambre menu (`CHROME-298`, `CHROME-300`). The
/// first three rows of Export are the formats of the mockup, then each other
/// format Trame writes. The `.ambre` saves and the import of one format stay
/// in the palette (`CHROME-307`).
pub const FILE_MENU: ambre_commands::FileMenu = ambre_commands::FileMenu {
    import: IMPORT,
    exports: &[
        export_row(
            EXPORT_XLSX,
            ambre_commands::words!("Microsoft Excel (.xlsx)", "Microsoft Excel (.xlsx)"),
            ExportGlyph::Download,
        ),
        export_row(
            EXPORT_CSV,
            ambre_commands::words!(
                "Comma-separated values (.csv)",
                "Valeurs s\u{e9}par\u{e9}es par des virgules (.csv)"
            ),
            ExportGlyph::Download,
        ),
        export_row(
            EXPORT_PDF,
            ambre_commands::words!("PDF (.pdf)...", "PDF (.pdf)..."),
            ExportGlyph::Print,
        ),
        export_row(
            EXPORT_ODS,
            ambre_commands::words!(
                "OpenDocument spreadsheet (.ods)",
                "Classeur OpenDocument (.ods)"
            ),
            ExportGlyph::Download,
        ),
        export_row(
            EXPORT_PDF_SELECTION,
            ambre_commands::words!("Selection as PDF (.pdf)", "S\u{e9}lection en PDF (.pdf)"),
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

// -- Context-menu layouts (`trame-context-menu`) -------------------------------
//
// A layout is a list of identities and separators. The label and the icon of an
// entry come from the table above (`UI-THREAD-019`). A layout declares an order
// and a grouping, never a word the user reads. `chrome::commands` turns a row
// into the `MenuEntry` the DOM menu renders; the layout stays here, where a host
// test reaches it.

/// One row of a context-menu layout: a command, or a group separator.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuRow {
    /// A selectable command, shown with the label and icon it declares.
    Command(StaticKey<Commands>),
    /// A divider between two groups.
    Separator,
}

/// The rows and columns of the cell menu, as the mockup lists them: no
/// column to the right (`CHROME-215`).
const CELL_STRUCTURAL_GROUP: &[StaticKey<Commands>] = &[
    INSERT_ROW_ABOVE,
    INSERT_ROW_BELOW,
    INSERT_COL_LEFT,
    DELETE_ROWS,
    DELETE_COLS,
];

/// The sort of the cell menu: the range, from A to Z and from Z to A
/// (`CHROME-215`).
const CELL_SORT_GROUP: &[StaticKey<Commands>] = &[SORT_RANGE_ASC, SORT_RANGE_DESC];

/// Column-only structural ops, for the column-header menu.
const COLUMN_STRUCTURAL_GROUP: &[StaticKey<Commands>] =
    &[INSERT_COL_LEFT, INSERT_COL_RIGHT, DELETE_COLS];

/// Row-only structural ops, for the row-header menu.
const ROW_STRUCTURAL_GROUP: &[StaticKey<Commands>] =
    &[INSERT_ROW_ABOVE, INSERT_ROW_BELOW, DELETE_ROWS];

/// Sort group, shared by the cell and the header menus (`trame-sort`).
///
/// Single-column shared sort over the selection: the reference column is the
/// selection's first column, and the Logic thread no-ops an empty/single-row
/// range. Also the whole-sheet sort by the active column: a whole-column
/// selection sorts the full used range so rows stay aligned.
const SORT_GROUP: &[StaticKey<Commands>] = &[
    SORT_RANGE_ASC,
    SORT_RANGE_DESC,
    SORT_SHEET_ASC,
    SORT_SHEET_DESC,
    SORT_RANGE_MULTI,
];

/// Clipboard group (`trame-clipboard`): cell-only, driven by the launcher.
const CLIPBOARD_GROUP: &[StaticKey<Commands>] = &[CUT, COPY, PASTE];

/// Whole-sheet sort, for the corner menu.
const CORNER_SORT_GROUP: &[StaticKey<Commands>] = &[SORT_SHEET_ASC, SORT_SHEET_DESC];

/// Whether the active sheet is filtered (`trame-shared-filter`). The context
/// menu offers "Clear filter" only on a filtered sheet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SheetFilter {
    #[default]
    Unfiltered,
    Filtered,
}

impl SheetFilter {
    pub fn is_filtered(self) -> bool {
        self == Self::Filtered
    }
}

/// The shared-filter entry (`trame-shared-filter`).
///
/// Truly contextual: a single entry that toggles meaning with the active
/// sheet's filter state. With no filter it offers "Filter by column" (opens the
/// popover); with a filter active it offers "Remove filter" (drops it). Never
/// both -- the user complained the old menu always listed a clear-filter that
/// did nothing.
pub fn filter_command(filter: SheetFilter) -> StaticKey<Commands> {
    match filter {
        SheetFilter::Filtered => CLEAR_FILTER,
        SheetFilter::Unfiltered => FILTER_COLUMN,
    }
}

/// The right-click context-menu layout Trame contributes, grouped and
/// separated (`trame-context-menu`). `scope` selects it. The cell menu carries
/// clipboard + full structural + sort/filter + merge. The column- or
/// row-header menu carries axis-scoped structural + sort/filter, with no
/// clipboard or merge. The corner menu carries whole-sheet sort + filter.
/// `filter` drives the dynamic [`filter_command`] (Filter by column XOR
/// Remove filter).
pub fn context_layout(scope: CtxScope, filter: SheetFilter) -> Vec<MenuRow> {
    /// Append one group of commands to a layout under construction.
    fn group(rows: &mut Vec<MenuRow>, ids: &[StaticKey<Commands>]) {
        rows.extend(ids.iter().map(|&id| MenuRow::Command(id)));
    }

    let mut rows = Vec::new();
    match scope {
        // The cell menu of the mockup: the clipboard, the rows and columns,
        // then the sort, the filter and the merge (`CHROME-215`).
        CtxScope::Cell => {
            group(&mut rows, CLIPBOARD_GROUP);
            rows.push(MenuRow::Separator);
            group(&mut rows, CELL_STRUCTURAL_GROUP);
            rows.push(MenuRow::Separator);
            group(&mut rows, CELL_SORT_GROUP);
            group(&mut rows, &[filter_command(filter), MERGE]);
        }
        CtxScope::Column => {
            group(&mut rows, COLUMN_STRUCTURAL_GROUP);
            rows.push(MenuRow::Separator);
            group(&mut rows, SORT_GROUP);
            group(&mut rows, &[filter_command(filter)]);
            rows.push(MenuRow::Separator);
            group(&mut rows, &[FREEZE_COLS, UNFREEZE]);
        }
        CtxScope::Row => {
            group(&mut rows, ROW_STRUCTURAL_GROUP);
            rows.push(MenuRow::Separator);
            group(&mut rows, SORT_GROUP);
            // Filtering is column-oriented, so a row menu only ever offers to
            // drop an active filter (never to create one from a row).
            if filter.is_filtered() {
                group(&mut rows, &[CLEAR_FILTER]);
            }
            rows.push(MenuRow::Separator);
            group(&mut rows, &[FREEZE_ROWS, UNFREEZE]);
        }
        CtxScope::Corner => {
            // The corner selects the whole sheet: only whole-sheet ops apply.
            group(&mut rows, CORNER_SORT_GROUP);
            if filter.is_filtered() {
                rows.push(MenuRow::Separator);
                group(&mut rows, &[CLEAR_FILTER]);
            }
        }
    }
    rows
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
            },
        )),
        // The same, over the live selection alone.
        EXPORT_PDF_SELECTION => TrameCommand::export(crate::message::TrameExport::Pdf(
            crate::message::PdfExport {
                range: crate::message::PrintRange::Selection,
                fit: crate::message::PrintFit::Width,
                title_row: crate::message::TitleRow::Repeated,
                page: crate::message::PageSetupPatch::default(),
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
        // BOLD / ITALIC / GROUPING (style toggles), FILTER_COLUMN, FIND / REPLACE and the
        // clipboard commands are UI-only intents the handler resolves first.
        // BOLD/ITALIC become a `SetCellStyle` patch toggled against the tracked
        // style state, FILTER_COLUMN opens the popover, and FIND/REPLACE open
        // the find/replace panel. None has a direct command here.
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
        words: ambre_commands::words!(
            "The used range of the sheet",
            "La plage utilis\u{e9}e de la feuille"
        ),
    },
    PdfChoice {
        value: crate::message::PrintRange::Selection,
        words: ambre_commands::words!("The selection", "La s\u{e9}lection"),
    },
];

/// The scale the cells print at, the page width first.
const PDF_FITS: &[PdfChoice<crate::message::PrintFit>] = &[
    PdfChoice {
        value: crate::message::PrintFit::Width,
        words: ambre_commands::words!(
            "Fit to the page width",
            "Ajuster \u{e0} la largeur de la page"
        ),
    },
    PdfChoice {
        value: crate::message::PrintFit::ActualSize,
        words: ambre_commands::words!("Actual size", "Taille r\u{e9}elle"),
    },
];

/// Whether the first row heads each page, repeated first.
const PDF_TITLE_ROWS: &[PdfChoice<crate::message::TitleRow>] = &[
    PdfChoice {
        value: crate::message::TitleRow::Repeated,
        words: ambre_commands::words!("On each page", "Sur chaque page"),
    },
    PdfChoice {
        value: crate::message::TitleRow::Off,
        words: ambre_commands::words!("On the first page alone", "Sur la premi\u{e8}re page seule"),
    },
];

/// The words of a page field left as the sheet stores it.
const AS_STORED: ambre_commands::TitleWords = ambre_commands::words!(
    "As the page setup of the sheet",
    "Selon la mise en page de la feuille"
);

/// The paper of this export alone, the stored one first.
const PDF_PAPERS: &[PdfChoice<Option<crate::message::PaperSize>>] = &[
    PdfChoice {
        value: None,
        words: AS_STORED,
    },
    PdfChoice {
        value: Some(crate::message::PaperSize::A4),
        words: ambre_commands::words!("A4", "A4"),
    },
    PdfChoice {
        value: Some(crate::message::PaperSize::A3),
        words: ambre_commands::words!("A3", "A3"),
    },
    PdfChoice {
        value: Some(crate::message::PaperSize::Letter),
        words: ambre_commands::words!("Letter", "Lettre US"),
    },
    PdfChoice {
        value: Some(crate::message::PaperSize::Legal),
        words: ambre_commands::words!("Legal", "L\u{e9}gal US"),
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
        words: ambre_commands::words!("Portrait", "Portrait"),
    },
    PdfChoice {
        value: Some(crate::message::PageOrientation::Landscape),
        words: ambre_commands::words!("Landscape", "Paysage"),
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
        words: ambre_commands::words!("Normal", "Normales"),
    },
    PdfChoice {
        value: Some(crate::message::PageMargins::NARROW),
        words: ambre_commands::words!("Narrow", "\u{c9}troites"),
    },
    PdfChoice {
        value: Some(crate::message::PageMargins::WIDE),
        words: ambre_commands::words!("Wide", "Larges"),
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
            },
        )))
    };
    OptionsAsk {
        title: ambre_commands::words!("Export as PDF", "Exporter en PDF"),
        notes: vec![ambre_commands::words!(
            "The file holds the active sheet.",
            "Le fichier contient la feuille active."
        )],
        questions: [
            Question::of(ambre_commands::words!("Cells", "Cellules"), PDF_RANGES),
            Question::of(ambre_commands::words!("Scale", "\u{c9}chelle"), PDF_FITS),
            Question::of(
                ambre_commands::words!("First row", "Premi\u{e8}re ligne"),
                PDF_TITLE_ROWS,
            ),
            Question::of(ambre_commands::words!("Paper", "Papier"), PDF_PAPERS),
            Question::of(
                ambre_commands::words!("Orientation", "Orientation"),
                PDF_ORIENTATIONS,
            ),
            Question::of(ambre_commands::words!("Margins", "Marges"), PDF_MARGINS),
        ]
        .into_iter()
        .collect(),
        build: Box::new(build),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `CHROME-572`: the delete of a row and of a column name the glyphs of
    /// the mockup, never the trash of a lone delete.
    #[test]
    fn the_row_and_column_deletes_name_the_glyphs_of_the_mockup() {
        let icon = |id| ambre_commands::find(COMMANDS, id).and_then(|c| c.icon);
        assert_eq!(
            icon(DELETE_ROWS),
            Some(StaticKey::<Icons>::new("table-row-remove"))
        );
        assert_eq!(
            icon(DELETE_COLS),
            Some(StaticKey::<Icons>::new("table-column-remove"))
        );
    }

    /// The registry is the single declaration site, so two commands that share
    /// an identity would make one of them unreachable through `find`.
    #[test]
    fn every_identity_is_declared_once() {
        for (i, cmd) in COMMANDS.iter().enumerate() {
            let twin = COMMANDS.iter().skip(i + 1).find(|c| c.id == cmd.id);
            assert!(twin.is_none(), "{:?} is declared twice", cmd.id);
        }
    }

    /// `CHROME-498`: the palette lists the table in its order, so the table
    /// opens on the rows of the mockup's palette.
    #[test]
    fn the_palette_opens_on_the_rows_of_the_mockup() {
        let first: Vec<_> = COMMANDS.iter().take(10).map(|c| c.id).collect();
        assert_eq!(
            first,
            [
                BOLD,
                ITALIC,
                MERGE,
                SORT_RANGE_ASC,
                SORT_RANGE_DESC,
                FILTER_COLUMN,
                COPY,
                CUT,
                PASTE,
                IMPORT
            ]
        );
    }

    /// `TRAME-IO-099`: the row `PDF (.pdf)...` asks the range,
    /// the scale, the first row and the page format. Changing nothing sends
    /// what the row wrote before it asked, and each page field reaches the
    /// one-off override alone.
    #[test]
    fn the_pdf_options_offer_each_field_and_send_them() {
        use crate::message::{
            PageMargins, PageOrientation, PageSetupPatch, PaperSize, PdfExport, PrintFit,
            PrintRange, TitleRow, TrameExport,
        };
        use ambre_bus::interop::InteropRequest;
        use ambre_commands::options::Answers;
        use ambre_core::index::Pos;
        let ask = pdf_options();
        let labels: Vec<&str> = ask.questions.iter().map(|q| q.label.en).collect();
        assert_eq!(
            labels,
            [
                "Cells",
                "Scale",
                "First row",
                "Paper",
                "Orientation",
                "Margins"
            ]
        );
        let pdf = |command: Option<TrameCommand>| match command {
            Some(TrameCommand::Interop(InteropRequest::Export(TrameExport::Pdf(options)))) => {
                Some(options)
            }
            _ => None,
        };
        // The defaults are the export the row wrote before it asked.
        assert_eq!(pdf(ask.default_command()), pdf(command_to_app(EXPORT_PDF)));
        let mut answers = Answers::first(&ask.questions);
        for (question, choice) in [(0, 1), (1, 1), (2, 1), (3, 2), (4, 2), (5, 2)] {
            answers.set(Pos::new(question), Pos::new(choice));
        }
        assert_eq!(
            pdf((ask.build)(&answers)),
            Some(PdfExport {
                range: PrintRange::Selection,
                fit: PrintFit::ActualSize,
                title_row: TitleRow::Off,
                page: PageSetupPatch {
                    paper: Some(PaperSize::A3),
                    orientation: Some(PageOrientation::Landscape),
                    margins: Some(PageMargins::NARROW),
                },
            })
        );
    }

    /// Each command is described once, with a title in every locale, a
    /// group, no blank icon and no chord another command holds
    /// (`UI-THREAD-019`, `UI-THREAD-037`).
    #[test]
    fn the_table_has_no_defect() {
        assert_eq!(ambre_commands::table_defects(COMMANDS), []);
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
        assert_eq!(first, [EXPORT_XLSX, EXPORT_CSV, EXPORT_PDF]);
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

    /// The chords the table declares must not collide: a chord resolves to at
    /// most one command (`UI-THREAD-026`). The keymap keeps the last seen, so
    /// a collision here would silently drop a command's default.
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

    /// `CHROME-457`: the four chords of the sheet resolve to their commands
    /// through the keymap the launcher builds, and each prints as the mockup
    /// writes it. `CHROME-583`: Merge cells takes none.
    #[test]
    fn the_chords_of_the_mockup_resolve_to_their_commands() {
        let mut keymap = Keymap::new();
        bind_keys(&mut keymap);
        for (id, text) in [
            (SORT_RANGE_ASC, "Alt+S"),
            (SORT_RANGE_DESC, "Alt+Shift+S"),
            (FILTER_COLUMN, "Ctrl+Shift+L"),
            (ADD_SHEET, "Shift+F11"),
        ] {
            let chord = ambre_commands::find(COMMANDS, id)
                .and_then(Command::chord)
                .expect("the command declares a chord");
            assert_eq!(chord.to_string(), text, "{id:?}");
            assert_eq!(keymap.resolve(chord), Some(id), "{id:?}");
        }
        // Merge cells takes no chord: Chrome and Edge keep `Ctrl+Shift+M`
        // for the profile menu (`CHROME-583`).
        let merge = ambre_commands::find(COMMANDS, MERGE).expect("merge is in the table");
        assert!(merge.chord().is_none());
        for (mods, c) in [
            (ModifierKeys::PRIMARY_SHIFT, KeyChar::M),
            (ModifierKeys::PRIMARY_SHIFT, KeyChar::F),
        ] {
            assert_eq!(keymap.resolve(KeyBinding::new(mods, Key::Char(c))), None);
        }
    }

    /// `CHROME-457`: Add a sheet names the new sheet after the count of the
    /// open ones, as the `+` of the tab strip does.
    #[test]
    fn add_a_sheet_names_the_sheet_after_the_open_count() {
        let tab = |n: usize| crate::message::SheetTab {
            id: ambre_core::id::Id::<ambre_core::id::Sheet>::from_text(format!("s{n}")),
            name: crate::message::SheetName::numbered(n),
        };
        for (open, expected) in [(0, "Sheet1"), (1, "Sheet2"), (3, "Sheet4")] {
            let tabs: Vec<_> = (1..=open).map(tab).collect();
            assert!(
                matches!(
                    add_sheet_command(&tabs),
                    TrameCommand::CreateSheet { name } if name.as_str() == expected
                ),
                "{open} open sheets"
            );
        }
    }

    /// Undo takes one chord and Redo takes two, Ctrl+Shift+Z and Ctrl+Y
    /// (`UNDO-011`). The test resolves them through the keymap the launcher
    /// builds, so a chord dropped from the table fails here.
    #[test]
    fn the_keymap_binds_both_redo_chords() {
        let mut keymap = Keymap::new();
        bind_keys(&mut keymap);
        assert_eq!(keymap.resolve(KeyBinding::primary(KeyChar::Z)), Some(UNDO));
        assert_eq!(
            keymap.resolve(KeyBinding::primary_shift(KeyChar::Z)),
            Some(REDO)
        );
        assert_eq!(keymap.resolve(KeyBinding::primary(KeyChar::Y)), Some(REDO));
    }

    /// The three clipboard intents are described under the shared identities
    /// and announce the shared chords, the modern one and the legacy one. A
    /// copy is therefore one command in every application (`UI-THREAD-011`).
    #[test]
    fn the_clipboard_intents_carry_the_shared_identity() {
        for (id, chords) in [
            (shared::CUT, shared::CUT_CHORDS),
            (shared::COPY, shared::COPY_CHORDS),
            (shared::PASTE, shared::PASTE_CHORDS),
        ] {
            let cmd = ambre_commands::find(COMMANDS, id).expect("described");
            assert_eq!(cmd.keybindings, chords, "{id:?} announces both chords");
        }
        // The identities Trame's surfaces name are those same three.
        assert_eq!(
            [CUT, COPY, PASTE],
            [shared::CUT, shared::COPY, shared::PASTE]
        );
    }

    /// The four clipboard chords reach no command: the browser raises `cut`,
    /// `copy` and `paste` itself, on the modern and the legacy chords alike. A
    /// second decoder here would double-handle them (`UI-THREAD-011`).
    #[test]
    fn the_keymap_binds_no_clipboard_chord() {
        let mut keymap = Keymap::new();
        bind_keys(&mut keymap);
        for chord in shared::CUT_CHORDS
            .iter()
            .chain(shared::COPY_CHORDS)
            .chain(shared::PASTE_CHORDS)
        {
            assert_eq!(
                keymap.resolve(*chord),
                None,
                "{chord} must reach no command"
            );
        }
    }

    /// Every row of every layout resolves in the table, so a menu never shows
    /// an entry the registry cannot label (`UI-THREAD-019`).
    #[test]
    fn every_layout_row_resolves_in_the_registry() {
        let scopes = [
            CtxScope::Cell,
            CtxScope::Column,
            CtxScope::Row,
            CtxScope::Corner,
        ];
        for scope in scopes {
            for filter in [SheetFilter::Unfiltered, SheetFilter::Filtered] {
                for row in context_layout(scope, filter) {
                    let MenuRow::Command(id) = row else { continue };
                    assert!(
                        title(id, &Locale::En).is_some(),
                        "{scope:?} lists {id:?}, which the registry does not declare"
                    );
                }
            }
        }
    }

    /// `CHROME-215`: the cell menu lists the rows of the mockup in its
    /// groups. The clipboard comes first, then the rows and columns, then the
    /// sort, the filter and the merge.
    #[test]
    fn the_cell_menu_lists_the_rows_of_the_mockup() {
        use MenuRow::{Command as C, Separator as S};
        assert_eq!(
            context_layout(CtxScope::Cell, SheetFilter::Unfiltered),
            [
                C(CUT),
                C(COPY),
                C(PASTE),
                S,
                C(INSERT_ROW_ABOVE),
                C(INSERT_ROW_BELOW),
                C(INSERT_COL_LEFT),
                C(DELETE_ROWS),
                C(DELETE_COLS),
                S,
                C(SORT_RANGE_ASC),
                C(SORT_RANGE_DESC),
                C(FILTER_COLUMN),
                C(MERGE),
            ]
        );
    }

    /// The filter entry offers one command, never both.
    #[test]
    fn the_filter_entry_switches_with_the_filter_state() {
        assert_eq!(filter_command(SheetFilter::Unfiltered), FILTER_COLUMN);
        assert_eq!(filter_command(SheetFilter::Filtered), CLEAR_FILTER);
        let cell = context_layout(CtxScope::Cell, SheetFilter::Filtered);
        assert!(cell.contains(&MenuRow::Command(CLEAR_FILTER)));
        assert!(!cell.contains(&MenuRow::Command(FILTER_COLUMN)));
    }

    /// `CHROME-388`: Fit to window answers `Ctrl+Alt+0` and `Ctrl+Shift+0`,
    /// the palette shows the first, and the row asks the Logic thread for
    /// the used range (`CHROME-278`). `Ctrl+0` stays the reset to one.
    #[test]
    fn fit_to_window_answers_ctrl_alt_0_and_ctrl_shift_0() {
        let keymap = ambre_commands::Keymap::from_commands([COMMANDS]);
        let fit = shared::FIT_CHORD;
        assert_eq!(keymap.resolve(fit), Some(FIT_WINDOW));
        assert_eq!(keymap.resolve(shared::FIT_SHIFT_CHORD), Some(FIT_WINDOW));
        assert_eq!(keymap.resolve(KeyBinding::primary(KeyChar::new('0'))), None);
        let row = ambre_commands::find(COMMANDS, FIT_WINDOW).map(Command::chord);
        assert_eq!(row, Some(Some(fit)));
        assert!(matches!(
            command_to_app(FIT_WINDOW),
            Some(TrameCommand::RequestUsedRange)
        ));
    }

    /// `CHROME-279`: `Shift+1` and `Shift+2` stay characters a cell takes,
    /// and the zoom to the selection declares no chord.
    #[test]
    fn shift_1_and_shift_2_stay_characters_of_the_grid() {
        let keymap = ambre_commands::Keymap::from_commands([COMMANDS]);
        for digit in ['1', '2'] {
            let chord = KeyBinding::shift(ambre_commands::Key::Char(KeyChar::new(digit)));
            assert_eq!(keymap.resolve(chord), None, "{digit}");
        }
        let row = ambre_commands::find(COMMANDS, ZOOM_TO_SELECTION).map(Command::chord);
        assert_eq!(row, Some(None));
    }

    /// `DOCFILE-009`: the surface that offers the export says the file carries
    /// no encryption of its own. The label is where it says it, the one string a
    /// user reads before clicking. So the rule is asserted on the label rather
    /// than on a comment about a tooltip.
    #[test]
    fn the_save_label_says_the_file_is_not_encrypted() {
        let label = title(SAVE_FILE, &Locale::En).expect("SAVE_FILE is declared");
        assert!(
            label.as_str().contains("not encrypted"),
            "the export surface must state that the file is plaintext: {label}"
        );
    }

    #[test]
    fn command_to_app_maps_the_logic_thread_commands() {
        // `TrameCommand` carries no `PartialEq`, so the variant is matched.
        assert!(matches!(command_to_app(UNDO), Some(TrameCommand::Undo)));
        assert!(matches!(
            command_to_app(DELETE_ROWS),
            Some(TrameCommand::DeleteSelectedRows)
        ));
        assert!(matches!(
            command_to_app(SAVE_FILE),
            Some(TrameCommand::Interop(
                ambre_bus::interop::InteropRequest::Export(crate::message::TrameExport::Ambre)
            ))
        ));
        // A UI-only intent the launcher intercepts: no bus payload.
        assert!(command_to_app(BOLD).is_none());
        assert!(command_to_app(StaticKey::<Commands>::new("trame.unknown")).is_none());
    }

    /// `TRAME-IO-086`: each page setup entry of the palette writes one field
    /// of the active sheet's setup, and leaves the other two alone.
    #[test]
    fn each_page_entry_patches_one_field_of_the_active_sheet() {
        use crate::message::{PageOrientation, PageSetupPatch, PaperSize};
        let patch = |id| match command_to_app(id) {
            Some(TrameCommand::SetPageSetup {
                sheet_id: None,
                patch,
            }) => patch,
            _ => panic!("{id:?} names no page setup of the active sheet"),
        };
        assert_eq!(
            patch(PAGE_LANDSCAPE),
            PageSetupPatch {
                orientation: Some(PageOrientation::Landscape),
                ..PageSetupPatch::default()
            }
        );
        assert_eq!(
            patch(PAPER_A3),
            PageSetupPatch {
                paper: Some(PaperSize::A3),
                ..PageSetupPatch::default()
            }
        );
        for id in [
            PAGE_PORTRAIT,
            PAPER_A4,
            PAPER_LETTER,
            PAPER_LEGAL,
            MARGINS_NORMAL,
            MARGINS_NARROW,
            MARGINS_WIDE,
        ] {
            let p = patch(id);
            let set = [
                p.paper.is_some(),
                p.orientation.is_some(),
                p.margins.is_some(),
            ];
            assert_eq!(set.iter().filter(|s| **s).count(), 1, "{id:?}");
        }
    }

    /// A row menu never offers to filter a row (`TRAME-UI-090`). With a filter
    /// active it offers only to remove it.
    #[test]
    fn a_row_menu_never_offers_to_filter() {
        for filter in [SheetFilter::Unfiltered, SheetFilter::Filtered] {
            let rows = context_layout(CtxScope::Row, filter);
            assert!(!rows.contains(&MenuRow::Command(FILTER_COLUMN)), "{rows:?}");
            assert_eq!(
                rows.contains(&MenuRow::Command(CLEAR_FILTER)),
                filter.is_filtered()
            );
        }
        // The column menu, by contrast, offers it.
        let cols = context_layout(CtxScope::Column, SheetFilter::Unfiltered);
        assert!(cols.contains(&MenuRow::Command(FILTER_COLUMN)));
    }
}
