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
/// to one: its row shows the chord, and the view decodes it.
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
    assert_eq!(
        keymap.resolve(KeyBinding::primary(KeyChar::new('0'))),
        Some(menu_bar::ZOOM_RESET)
    );
}

/// Each command is described once, with a title in every locale, a
/// group, no blank icon and no chord another command holds
/// (`UI-THREAD-019`, `UI-THREAD-037`).
#[test]
fn the_table_has_no_defect() {
    assert_eq!(ambre_commands::table_defects(COMMANDS), []);
}

/// `CHROME-288`, `CHROME-289`: the creation bar offers the modes of the
/// mockup first, in its order and under its names. The nine shapes that
/// Shapes folds stand among them. Then come the Insert folds, and after the rule the two Draw folds and the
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
            "Rounded rectangle",
            "Ellipse",
            "Triangle",
            "Diamond",
            "Parallelogram",
            "Cylinder",
            "Hexagon",
            "Line",
            "Frame",
            "Arrow",
            "Straight arrow",
            "Elbow arrow",
            "Curved arrow",
            "Pencil",
            "Text",
            "Note",
            "New slide",
            "Insert a chart",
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

/// `TOILE-UI-462`: the zoom rows of the palette show the chords that step
/// the board. Each chord asks the step its row names.
#[test]
fn the_zoom_rows_show_the_chords_that_zoom_the_board() {
    use ambre_core::ZoomStep;
    for (id, shown, step) in [
        (menu_bar::ZOOM_IN, '=', ZoomStep::In),
        (menu_bar::ZOOM_OUT, '-', ZoomStep::Out),
        (menu_bar::ZOOM_RESET, '0', ZoomStep::Reset),
    ] {
        let chord = ambre_commands::find(COMMANDS, id)
            .and_then(ambre_commands::Command::chord)
            .expect("a zoom row with no chord");
        assert_eq!(chord, KeyBinding::primary(KeyChar::new(shown)));
        assert_eq!(
            ambre_commands::shared::zoom_step(chord.key, chord.mods),
            Some(step)
        );
    }
}

/// `TOILE-UI-468`: the start from the selected frame announces `Shift+F5`,
/// and the keymap seeded from the table resolves the chord to it.
#[test]
fn the_start_from_the_selected_frame_answers_shift_f5() {
    let from = ambre_commands::find(COMMANDS, menu_bar::PRESENT_FROM).expect("described");
    assert_eq!(from.chord(), Some(SHIFT_F5));
    let mut keymap = ambre_commands::Keymap::new();
    bind_routed_keys(&mut keymap);
    assert_eq!(keymap.resolve(SHIFT_F5), Some(menu_bar::PRESENT_FROM));
    assert_eq!(keymap.resolve(F5), Some(menu_bar::PRESENT));
}

/// `TOILE-UI-487`: the start with the presenter view answers `Alt+F5`.
#[test]
fn the_start_with_the_presenter_view_answers_alt_f5() {
    let mut keymap = ambre_commands::Keymap::new();
    bind_routed_keys(&mut keymap);
    assert_eq!(keymap.resolve(ALT_F5), Some(menu_bar::PRESENT_VIEW));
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
        menu_bar::UNDO,
        menu_bar::REDO,
        shared::CUT,
        shared::PASTE,
        palette::TOOL_STICKY,
    ] {
        assert!(!READS.contains(&id), "{id:?}");
    }
}
