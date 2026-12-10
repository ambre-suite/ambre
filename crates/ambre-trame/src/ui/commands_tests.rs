use super::*;

/// The registry is the single declaration site, so two commands that share
/// an identity would make one of them unreachable through `find`.
#[test]
fn every_identity_is_declared_once() {
    for (i, cmd) in COMMANDS.iter().enumerate() {
        let twin = COMMANDS.iter().skip(i + 1).find(|c| c.id == cmd.id);
        assert!(twin.is_none(), "{:?} is declared twice", cmd.id);
    }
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
