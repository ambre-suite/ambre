use super::*;
use crate::ui::grid::{CtxScope, MenuLink};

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
        PageMargins, PageOrientation, PageSetupPatch, PaperSize, PdfExport, PrintFit, PrintRange,
        TitleRow, TrameExport,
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
            language: ambre_commands::Locale::En,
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

/// The four clipboard intents are described under the shared identities
/// and announce the shared chords, the modern one and the legacy one. A
/// copy is therefore one command in every application (`UI-THREAD-011`).
#[test]
fn the_clipboard_intents_carry_the_shared_identity() {
    for (id, chords) in [
        (shared::CUT, shared::CUT_CHORDS),
        (shared::COPY, shared::COPY_CHORDS),
        (shared::PASTE, shared::PASTE_CHORDS),
        (shared::PASTE_PLAIN, shared::PASTE_PLAIN_CHORDS),
    ] {
        let cmd = ambre_commands::find(COMMANDS, id).expect("described");
        assert_eq!(cmd.keybindings, chords, "{id:?} announces both chords");
    }
    // The identities Trame's surfaces name are those same four.
    assert_eq!(
        [CUT, COPY, PASTE, PASTE_PLAIN],
        [
            shared::CUT,
            shared::COPY,
            shared::PASTE,
            shared::PASTE_PLAIN
        ]
    );
}

/// The clipboard chords reach no command: the browser raises `cut`, `copy`
/// and `paste` itself, on the modern and the legacy chords alike. A second
/// decoder here would double-handle them (`UI-THREAD-011`). The plain-paste
/// chord rides the same `paste` event, so a bound chord would eat it
/// (`TRAME-UI-174`).
#[test]
fn the_keymap_binds_no_clipboard_chord() {
    let mut keymap = Keymap::new();
    bind_keys(&mut keymap);
    for chord in shared::CUT_CHORDS
        .iter()
        .chain(shared::COPY_CHORDS)
        .chain(shared::PASTE_CHORDS)
        .chain(shared::PASTE_PLAIN_CHORDS)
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
            for link in LINKS {
                for row in context_layout(scope, filter, link, crate::message::Merge::Single) {
                    let MenuRow::Command(id) = row else { continue };
                    assert!(
                        title(id, &Locale::En).is_some(),
                        "{scope:?} lists {id:?}, which the registry does not declare"
                    );
                }
            }
        }
    }
}

/// `CHROME-181`: the creation bar takes the commands the table homes there, in
/// the order of the table.
#[test]
fn the_creation_bar_offers_what_a_sheet_can_add() {
    let bar: Vec<_> = COMMANDS
        .iter()
        .filter(|c| c.home == ambre_commands::Home::CreationBar)
        .map(|c| c.id)
        .collect();
    assert_eq!(
        bar,
        [
            INSERT_FUNCTION,
            INSERT_CHART,
            INSERT_PICTURE,
            INSERT_PIVOT,
            COMMENT
        ]
    );
}

/// `CHROME-215`, `TRAME-UI-225`: the cell menu lists the rows of the
/// mockup in its groups. The clipboard comes first, then the rows and
/// columns, then the sort, the filter and the merge. The chart
/// (`TRAME-UI-378`), the data tools and the comment close it.
#[test]
fn the_cell_menu_lists_the_rows_of_the_mockup() {
    use MenuRow::{Command as C, Separator as S};
    assert_eq!(
        context_layout(
            CtxScope::Cell,
            SheetFilter::Unfiltered,
            MenuLink::None,
            crate::message::Merge::Single
        ),
        [
            C(CUT),
            C(COPY),
            C(PASTE),
            C(PASTE_PLAIN),
            C(PASTE_VALUES),
            C(PASTE_FORMULAS),
            C(PASTE_FORMATS),
            C(PASTE_TURNED),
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
            S,
            C(INSERT_CHART),
            C(INSERT_PICTURE),
            C(DATA_VALIDATION),
            C(COND_FORMAT),
            C(PROTECT),
            C(NAME_CELLS),
            C(REMOVE_DUPLICATES),
            C(SPLIT_TEXT),
            S,
            C(COMMENT),
        ]
    );
}

/// `TRAME-UI-293`: the menu of a merged cell offers unmerge in the place of
/// merge, and no other row moves.
#[test]
fn the_menu_of_a_merged_cell_offers_unmerge_in_place_of_merge() {
    use crate::message::Merge;
    let rows = |merged| {
        context_layout(
            CtxScope::Cell,
            SheetFilter::Unfiltered,
            MenuLink::None,
            merged,
        )
    };
    let swapped: Vec<_> = rows(Merge::Single)
        .into_iter()
        .map(|row| match row {
            MenuRow::Command(MERGE) => MenuRow::Command(UNMERGE),
            row => row,
        })
        .collect();
    assert_eq!(rows(Merge::Merged), swapped);
    assert!(swapped.contains(&MenuRow::Command(UNMERGE)));
}

/// Every state of the link of a cell a menu may offer.
const LINKS: [MenuLink; 4] = [
    MenuLink::None,
    MenuLink::Shown,
    MenuLink::Stored,
    MenuLink::Unopenable,
];

/// `TRAME-UI-228`: the cell menu opens a link the host opens, and removes a
/// link the cell stores. A header menu offers neither, and a cell with no
/// link adds no row.
#[test]
fn the_cell_menu_offers_what_the_link_of_its_cell_allows() {
    let entries = |link| {
        let rows = context_layout(
            CtxScope::Cell,
            SheetFilter::Unfiltered,
            link,
            crate::message::Merge::Single,
        );
        (
            rows.contains(&MenuRow::Command(OPEN_LINK)),
            rows.contains(&MenuRow::Command(REMOVE_LINK)),
        )
    };
    assert_eq!(entries(MenuLink::None), (false, false));
    assert_eq!(entries(MenuLink::Shown), (true, false));
    assert_eq!(entries(MenuLink::Stored), (true, true));
    assert_eq!(entries(MenuLink::Unopenable), (false, true));
    for scope in [CtxScope::Column, CtxScope::Row, CtxScope::Corner] {
        let rows = context_layout(
            scope,
            SheetFilter::Unfiltered,
            MenuLink::Stored,
            crate::message::Merge::Single,
        );
        assert!(!rows.contains(&MenuRow::Command(OPEN_LINK)), "{scope:?}");
        assert!(!rows.contains(&MenuRow::Command(REMOVE_LINK)), "{scope:?}");
    }
    assert_eq!(
        context_layout(
            CtxScope::Cell,
            SheetFilter::Unfiltered,
            MenuLink::None,
            crate::message::Merge::Single
        )
        .len()
            + 3,
        context_layout(
            CtxScope::Cell,
            SheetFilter::Unfiltered,
            MenuLink::Stored,
            crate::message::Merge::Single
        )
        .len(),
        "two entries and their separator"
    );
}

/// The filter entry offers one command, never both.
#[test]
fn the_filter_entry_switches_with_the_filter_state() {
    assert_eq!(filter_command(SheetFilter::Unfiltered), FILTER_COLUMN);
    assert_eq!(filter_command(SheetFilter::Filtered), CLEAR_FILTER);
    let cell = context_layout(
        CtxScope::Cell,
        SheetFilter::Filtered,
        MenuLink::None,
        crate::message::Merge::Single,
    );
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
    assert!(command_to_app(FIND).is_none());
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
        let rows = context_layout(
            CtxScope::Row,
            filter,
            MenuLink::None,
            crate::message::Merge::Single,
        );
        assert!(!rows.contains(&MenuRow::Command(FILTER_COLUMN)), "{rows:?}");
        assert_eq!(
            rows.contains(&MenuRow::Command(CLEAR_FILTER)),
            filter.is_filtered()
        );
    }
    // The column menu, by contrast, offers it.
    let cols = context_layout(
        CtxScope::Column,
        SheetFilter::Unfiltered,
        MenuLink::None,
        crate::message::Merge::Single,
    );
    assert!(cols.contains(&MenuRow::Command(FILTER_COLUMN)));
}

/// `CHROME-701`: a reader keeps each export and the palette. They get no
/// import, no command of the creation bar that inserts, and no undo.
#[test]
fn the_page_of_a_reader_keeps_what_changes_no_document() {
    for &id in READS {
        assert!(
            ambre_commands::find(COMMANDS, id).is_some(),
            "{id:?} is in no table"
        );
    }
    for row in FILE_MENU.exports {
        assert!(READS.contains(&row.command), "{:?}", row.command);
    }
    assert!(READS.contains(&PALETTE));
    for id in [
        FILE_MENU.import,
        UNDO,
        REDO,
        shared::CUT,
        shared::PASTE,
        ADD_SHEET,
    ] {
        assert!(!READS.contains(&id), "{id:?}");
    }
}

/// `CHROME-701`: each command of a reader that reaches the engine at once
/// changes no document.
#[test]
fn no_command_of_a_reader_writes_the_workbook() {
    let writers: Vec<_> = READS
        .iter()
        .filter(|&&id| command_to_app(id).is_some_and(|command| command.is_mutating()))
        .collect();
    assert!(writers.is_empty(), "{writers:?}");
}
