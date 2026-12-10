use super::*;
use ambre_commands::{Command, Home, KeyBinding, KeyChar, Keymap};
use ambre_core::{Commands, StaticKey};

/// Each command is described once, with a title in every locale, a
/// group, no blank icon and no chord another command holds
/// (`UI-THREAD-019`, `UI-THREAD-037`).
#[test]
fn the_table_has_no_defect() {
    assert_eq!(ambre_commands::table_defects(COMMANDS), []);
}

/// `CHROME-387`: Fit to window answers `Ctrl+Alt+0`, and the palette
/// shows that chord. `Shift+1` stays a character of the page, and
/// `Ctrl+0` stays the reset to one.
#[test]
fn fit_to_window_answers_ctrl_alt_0() {
    let keymap = ambre_commands::Keymap::from_commands([COMMANDS]);
    let fit = ambre_commands::shared::FIT_CHORD;
    assert_eq!(keymap.resolve(fit), Some(FIT_WINDOW));
    let shift_1 = KeyBinding::shift(ambre_commands::Key::Char(KeyChar::new('1')));
    assert_eq!(keymap.resolve(shift_1), None);
    let row = ambre_commands::find(COMMANDS, FIT_WINDOW).map(Command::chord);
    assert_eq!(row, Some(Some(fit)));
    assert_eq!(fit.to_string(), "Ctrl+Alt+0");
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
    assert_eq!(first, [EXPORT_PDF, EXPORT_WORD, EXPORT_MARKDOWN]);
}

/// `CHROME-180`: the creation bar of the page offers a comment, after
/// the four blocks it inserts.
#[test]
fn the_creation_bar_offers_a_comment_after_the_four_inserts() {
    let ids: Vec<StaticKey<Commands>> = COMMANDS
        .iter()
        .filter(|c| c.home == Home::CreationBar)
        .map(|c| c.id)
        .collect();
    assert_eq!(
        ids,
        [
            INSERT_TEXT,
            INSERT_PICTURE,
            INSERT_TABLE,
            INSERT_SEPARATOR,
            COMMENT
        ]
    );
}

/// `PROSE-IO-028`, `PROSE-IO-027`: the save, import and export entries
/// are declared once each, so the palette lists them.
#[test]
fn the_save_entry_is_declared_once() {
    for id in [
        SAVE_FILE,
        IMPORT_MARKDOWN,
        EXPORT_MARKDOWN,
        IMPORT_WORD,
        EXPORT_WORD,
        EXPORT_WORD_REVIEWED,
        IMPORT_ODT,
        EXPORT_ODT,
        EXPORT_ODT_REVIEWED,
        IMPORT_HTML,
        EXPORT_HTML,
        EXPORT_HTML_REVIEWED,
        EXPORT_PDF,
        INSERT_PICTURE,
        INSERT_TEXT,
        INSERT_TABLE,
        INSERT_SEPARATOR,
    ] {
        let declared = COMMANDS.iter().filter(|c| c.id == id).count();
        assert_eq!(declared, 1, "{id:?}");
    }
    let mut keymap = Keymap::new();
    bind_keys(&mut keymap);
    assert_eq!(
        keymap.resolve(KeyBinding::primary(KeyChar::K)),
        Some(PALETTE)
    );
}

/// `PROSE-UI-056`: each control's chord resolves to the control's own
/// id, and the id to one mark key.
#[test]
fn a_control_and_its_chord_resolve_to_one_command_id() {
    let mut keymap = Keymap::new();
    bind_keys(&mut keymap);
    for (id, key) in FORMAT_BAR {
        let command = ambre_commands::find(COMMANDS, id).expect("the control is declared");
        let chord = command.chord().expect("the control has a chord");
        assert_eq!(keymap.resolve(chord), Some(id));
        assert_eq!(mark_key(id), Some(key));
    }
    assert_eq!(mark_key(PALETTE), None);
}

/// `PROSE-UI-227`: each entry of the context menu is declared, and the
/// keymap leaves the clipboard chords to the browser's own events.
#[test]
fn the_context_menu_entries_are_declared_and_left_unbound() {
    let mut keymap = Keymap::new();
    bind_keys(&mut keymap);
    for id in CONTEXT_MENU {
        assert!(
            ambre_commands::find(COMMANDS, id).is_some(),
            "{id:?} is declared"
        );
    }
    for id in MENU_CLIPBOARD {
        let command = ambre_commands::find(COMMANDS, id).expect("the entry is declared");
        for chord in command.keybindings {
            assert_eq!(keymap.resolve(*chord), None);
        }
    }
}
/// `CHROME-214`: every entry of the context menu past the clipboard
/// formats the selection, or opens the field of the link or the comment.
/// So the handler hands it to the view. An entry
/// that formats nothing would close the menu and change nothing.
#[test]
fn every_menu_entry_past_the_clipboard_formats_the_selection() {
    for id in CONTEXT_MENU {
        assert!(
            MENU_CLIPBOARD.contains(&id)
                || formats_selection(id)
                || crate::view::toolbar::BarPrompt::of(id).is_some(),
            "{id:?} reaches nothing"
        );
    }
    assert!(!formats_selection(PALETTE));
    assert!(!formats_selection(CUT));
}

/// `PROSE-UI-276`: the suggestion-mode command is declared once, and its
/// chord resolves to it, so a control, the chord and the palette run one
/// id.
#[test]
fn the_suggestion_mode_command_is_declared_once_and_its_chord_resolves_to_it() {
    let declared = COMMANDS.iter().filter(|c| c.id == SUGGEST_CHANGES).count();
    assert_eq!(declared, 1);
    let mut keymap = Keymap::new();
    bind_keys(&mut keymap);
    assert_eq!(
        keymap.resolve(KeyBinding::primary_shift(KeyChar::E)),
        Some(SUGGEST_CHANGES)
    );
    assert!(!formats_selection(SUGGEST_CHANGES));
}
