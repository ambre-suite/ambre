use super::*;
use ambre_commands::{Command, Home, KeyBinding, KeyChar, Keymap};
use ambre_core::{Commands, StaticKey};

/// `PROSE-UI-366`: the palette lists the table in its order, so the
/// table opens on the rows of the mockup's palette.
#[test]
fn the_palette_opens_on_the_rows_of_the_mockup() {
    let first: Vec<_> = COMMANDS.iter().take(7).map(|c| c.id).collect();
    assert_eq!(
        first,
        [
            BOLD,
            ITALIC,
            UNDERLINE,
            LINK,
            IMPORT,
            EXPORT_MENU,
            PAGE_SETUP
        ]
    );
}

/// `PROSE-UI-350`: `Ctrl+Space` and `Ctrl+\` each clear the formatting,
/// and the command announces `Ctrl+Space`.
#[test]
fn ctrl_space_and_ctrl_backslash_clear_the_formatting() {
    let space = KeyBinding::new(
        ambre_commands::ModifierKeys::PRIMARY,
        ambre_commands::Key::Space,
    );
    let backslash = KeyBinding::primary(KeyChar::new('\\'));
    let keymap = Keymap::from_commands([COMMANDS]);
    assert_eq!(keymap.resolve(space), Some(CLEAR_FORMATTING));
    assert_eq!(keymap.resolve(backslash), Some(CLEAR_FORMATTING));
    let shown = ambre_commands::find(COMMANDS, CLEAR_FORMATTING).and_then(Command::chord);
    assert_eq!(shown.map(|c| c.to_string()).as_deref(), Some("Ctrl+Space"));
}

/// `PROSE-UI-537`: `Ctrl+Alt+C` takes a format and `Ctrl+Alt+V` lays it. The
/// shell routes both, and each leaves its id for the view.
#[test]
fn ctrl_alt_c_and_ctrl_alt_v_copy_and_paste_the_formatting() {
    let chord = |key| {
        KeyBinding::new(
            ambre_commands::ModifierKeys::PRIMARY_ALT,
            ambre_commands::Key::Char(KeyChar::new(key)),
        )
    };
    let mut shell = Keymap::default();
    bind_keys(&mut shell);
    for keymap in [Keymap::from_commands([COMMANDS]), shell] {
        assert_eq!(keymap.resolve(chord('c')), Some(COPY_FORMAT));
        assert_eq!(keymap.resolve(chord('v')), Some(PASTE_FORMAT));
    }
    assert!(formats_selection(COPY_FORMAT) && formats_selection(PASTE_FORMAT));
}

/// Each command is described once, with a title in every locale, a
/// group, no blank icon and no chord another command holds
/// (`UI-THREAD-019`, `UI-THREAD-037`).
#[test]
fn the_table_has_no_defect() {
    assert_eq!(ambre_commands::table_defects(COMMANDS), []);
}

/// `CHROME-279`: the zoom to the selection declares no chord, and
/// `Shift+2` stays a character of the page.
#[test]
fn shift_2_stays_a_character_of_the_page() {
    let keymap = ambre_commands::Keymap::from_commands([COMMANDS]);
    let shift_2 = KeyBinding::shift(ambre_commands::Key::Char(KeyChar::new('2')));
    assert_eq!(keymap.resolve(shift_2), None);
    let row = ambre_commands::find(COMMANDS, ZOOM_TO_SELECTION).map(Command::chord);
    assert_eq!(row, Some(None));
}

/// `CHROME-387`: Fit to window answers `Ctrl+Alt+0` and `Ctrl+Shift+0`,
/// and the palette shows the first. `Shift+1` stays a character of the
/// page, and `Ctrl+0` stays the reset to one.
#[test]
fn fit_to_window_answers_ctrl_alt_0_and_ctrl_shift_0() {
    let keymap = ambre_commands::Keymap::from_commands([COMMANDS]);
    let fit = ambre_commands::shared::FIT_CHORD;
    let shifted = ambre_commands::shared::FIT_SHIFT_CHORD;
    assert_eq!(keymap.resolve(fit), Some(FIT_WINDOW));
    assert_eq!(keymap.resolve(shifted), Some(FIT_WINDOW));
    assert_eq!(shifted.to_string(), "Ctrl+Shift+0");
    let shift_1 = KeyBinding::shift(ambre_commands::Key::Char(KeyChar::new('1')));
    assert_eq!(keymap.resolve(shift_1), None);
    let row = ambre_commands::find(COMMANDS, FIT_WINDOW).map(Command::chord);
    assert_eq!(row, Some(Some(fit)));
    assert_eq!(fit.to_string(), "Ctrl+Alt+0");
}

/// `PROSE-IO-130`: the row `PDF (.pdf)...` asks the
/// language of the file, the document's own first, and each choice
/// reaches the request.
#[test]
fn the_pdf_options_offer_the_language_and_send_it() {
    use crate::message::{ExportFormat, PdfExport, ProseCommand};
    use ambre_bus::interop::InteropRequest;
    use ambre_commands::options::Answers;
    use ambre_core::index::Pos;
    let ask = pdf_options();
    assert_eq!(ask.questions.len().get(), 1);
    let labels: Vec<&str> = ask
        .questions
        .iter()
        .flat_map(|q| q.choices.iter().map(|w| w.en))
        .collect();
    assert_eq!(
        labels,
        ["The language of the document", "English", "French"]
    );
    let language = |command: Option<ProseCommand>| match command {
        Some(ProseCommand::Interop(InteropRequest::Export(ExportFormat::Pdf(PdfExport {
            language,
        })))) => Some(language),
        _ => None,
    };
    // Changing nothing names no language: the file takes the document's.
    assert_eq!(
        language(ask.default_command()),
        Some(ambre_client_core::DocumentLocale::NONE)
    );
    let mut answers = Answers::first(&ask.questions);
    answers.set(Pos::ZERO, Pos::new(2));
    assert_eq!(
        language((ask.build)(&answers)),
        ambre_client_core::DocumentLocale::parse("fr").ok()
    );
    answers.set(Pos::ZERO, Pos::new(1));
    assert_eq!(
        language((ask.build)(&answers)),
        ambre_client_core::DocumentLocale::parse("en").ok()
    );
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

/// `CHROME-180`: the creation bar of the page offers a footnote, a
/// reference and a comment after the four blocks it inserts. The header, the footer and the page
/// number come last.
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
            INSERT_PAGE_BREAK,
            INSERT_SECTION_BREAK,
            FOOTNOTE,
            INSERT_REFERENCE,
            INSERT_SIGN,
            COMMENT,
            INSERT_HEADER,
            INSERT_FOOTER,
            INSERT_PAGE_NUMBER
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

/// `CHROME-455`: each alignment chord of the mockup resolves to its own
/// command, and the command to one alignment. The view drains it with
/// the formatting ids. No other command of the table holds the chord.
#[test]
fn each_alignment_chord_resolves_to_its_command() {
    use crate::message::Align;
    let mut keymap = Keymap::new();
    bind_keys(&mut keymap);
    let chords: Vec<KeyBinding> = COMMANDS
        .iter()
        .flat_map(|c| c.keybindings.iter().copied())
        .collect();
    for (id, letter, align, text) in [
        (ALIGN_LEFT, KeyChar::L, Align::Left, "Ctrl+Shift+L"),
        (ALIGN_CENTRE, KeyChar::E, Align::Center, "Ctrl+Shift+E"),
        (ALIGN_RIGHT, KeyChar::R, Align::Right, "Ctrl+Shift+R"),
        (JUSTIFY, KeyChar::J, Align::Justify, "Ctrl+Shift+J"),
    ] {
        let chord = KeyBinding::primary_shift(letter);
        let command = ambre_commands::find(COMMANDS, id).expect("declared");
        assert_eq!(command.chord(), Some(chord), "{id:?}");
        assert_eq!(chord.to_string(), text);
        assert_eq!(keymap.resolve(chord), Some(id));
        assert_eq!(paragraph_align(id), Some(align));
        assert!(formats_selection(id), "{id:?}");
        assert_eq!(chords.iter().filter(|&&c| c == chord).count(), 1, "{id:?}");
    }
    assert_eq!(paragraph_align(BOLD), None);
}

/// `PROSE-UI-587`: each of the six chords resolves to the command of its
/// level, and no other command of the table holds it. A style list reads the
/// same chord for the row of the level, and none for a kind no chord sets.
#[test]
fn each_heading_chord_resolves_to_its_level() {
    use crate::message::{HeadingLevel, ParagraphKind};
    let mut keymap = Keymap::new();
    bind_keys(&mut keymap);
    let chords: Vec<KeyBinding> = COMMANDS
        .iter()
        .flat_map(|c| c.keybindings.iter().copied())
        .collect();
    let levels = [
        ('1', HeadingLevel::H1),
        ('2', HeadingLevel::H2),
        ('3', HeadingLevel::H3),
        ('4', HeadingLevel::H4),
        ('5', HeadingLevel::H5),
        ('6', HeadingLevel::H6),
    ];
    for (digit, level) in levels {
        let chord = KeyBinding::new(
            ambre_commands::ModifierKeys::PRIMARY_ALT,
            ambre_commands::Key::Char(KeyChar::new(digit)),
        );
        assert_eq!(chord.to_string(), format!("Ctrl+Alt+{digit}"));
        let id = keymap.resolve(chord).expect("the chord runs a command");
        assert_eq!(heading_level(id), Some(level), "{digit}");
        assert!(formats_selection(id), "{digit}");
        assert_eq!(chords.iter().filter(|&&c| c == chord).count(), 1, "{digit}");
        assert_eq!(kind_chord(ParagraphKind::Heading(level)), Some(chord));
    }
    assert_eq!(heading_level(BOLD), None);
    assert_eq!(kind_chord(ParagraphKind::Body), None);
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
                || crate::ui::toolbar::BarPrompt::of(id).is_some(),
            "{id:?} reaches nothing"
        );
    }
    assert!(!formats_selection(PALETTE));
    assert!(!formats_selection(CUT));
}

/// `PROSE-UI-332`: the suggestion-mode command is declared once, and
/// `Ctrl+Alt+Shift+Z` resolves to it, so the chip, the chord and the
/// palette run one id. `Ctrl+Shift+E` no longer reaches it.
#[test]
fn the_suggestion_mode_command_is_declared_once_and_its_chord_resolves_to_it() {
    let declared = COMMANDS.iter().filter(|c| c.id == SUGGEST_CHANGES).count();
    assert_eq!(declared, 1);
    let mut keymap = Keymap::new();
    bind_keys(&mut keymap);
    assert_eq!(keymap.resolve(SUGGEST_CHANGES_CHORD), Some(SUGGEST_CHANGES));
    assert_ne!(
        keymap.resolve(KeyBinding::primary_shift(KeyChar::E)),
        Some(SUGGEST_CHANGES)
    );
    assert_eq!(SUGGEST_CHANGES_CHORD.to_string(), "Ctrl+Alt+Shift+Z");
    let chords: Vec<KeyBinding> = COMMANDS
        .iter()
        .flat_map(|c| c.keybindings.iter().copied())
        .collect();
    assert_eq!(
        chords
            .iter()
            .filter(|&&c| c == SUGGEST_CHANGES_CHORD)
            .count(),
        1,
        "no other command of the table holds the chord"
    );
    assert!(!formats_selection(SUGGEST_CHANGES));
}

/// `CHROME-573`: Insert a table and Insert a separator show the slash
/// word of their item where a chord sits, in the interface language.
/// The word picks that item first. Insert a picture has no item yet, so
/// it shows no chip.
#[test]
fn each_insert_of_the_slash_menu_shows_its_word() {
    use ambre_commands::{Locale, show_locale};
    let chip = |id| {
        ambre_commands::find(COMMANDS, id)
            .and_then(Command::chip)
            .map(|c| c.to_string())
    };
    for (locale, table, separator) in [
        (Locale::En, "/table", "/separator"),
        (Locale::Fr, "/tableau", "/s\u{e9}parateur"),
    ] {
        show_locale(locale);
        let words = [chip(INSERT_TABLE), chip(INSERT_SEPARATOR)];
        let picked: Vec<_> = words
            .iter()
            .map(|word| {
                let query = word.as_deref().and_then(|w| w.strip_prefix('/'));
                crate::ui::slash::filter(query.unwrap_or_default())
                    .first()
                    .map(|item| item.label)
            })
            .collect();
        let none = chip(INSERT_PICTURE);
        show_locale(Locale::En);
        assert_eq!(
            words,
            [Some(table.to_owned()), Some(separator.to_owned())],
            "{locale:?}"
        );
        assert_eq!(
            picked,
            [Some(TABLE_ITEM), Some(SEPARATOR_ITEM)],
            "{locale:?}"
        );
        assert_eq!(none, None, "{locale:?}");
    }
}

/// `CHROME-575`: `Ctrl+K` runs the palette and arms the second step, and
/// `K` then runs Link. Link shows `Ctrl+K K` and names no chord of its
/// own, so `Ctrl+K` alone stays the palette's.
#[test]
fn link_runs_on_ctrl_k_then_k() {
    use ambre_commands::{Armed, Runs};
    let mut keymap = Keymap::new();
    bind_keys(&mut keymap);
    let first = keymap.read(Armed::Idle, LINK_CHORD.first);
    assert_eq!(first.runs, Runs::Chord(PALETTE));
    assert_eq!(first.armed, Armed::After(LINK_CHORD.first));
    assert_eq!(
        keymap.read(first.armed, LINK_CHORD.then).runs,
        Runs::SecondStep(LINK)
    );
    let link = ambre_commands::find(COMMANDS, LINK).expect("Link is declared");
    assert_eq!(link.chord(), None);
    assert_eq!(
        link.chip().map(|c| c.to_string()).as_deref(),
        Some("Ctrl+K K")
    );
}

/// `PROSE-UI-393`: the text mode reads Write text. The bar, the phone Insert
/// sheet and the palette each read the title of this one command.
#[test]
fn the_text_mode_reads_write_text() {
    let mode = ambre_commands::find(COMMANDS, INSERT_TEXT).expect("the text mode");
    assert_eq!(mode.title.en, "Write text");
    assert_eq!(mode.title.fr, "\u{c9}crire du texte");
    assert_eq!(mode.home, Home::CreationBar);
}

/// `PROSE-STYLE-023`: the palette lists each style command under its name,
/// homed in the context panel, Show the format source among them.
#[test]
fn the_palette_lists_each_style_command_homed_in_the_panel() {
    let titles: Vec<_> = STYLE_COMMANDS
        .iter()
        .map(|&id| {
            let command = ambre_commands::find(COMMANDS, id).expect("a row of the table");
            assert_eq!(command.home, Home::ContextPanel, "{}", id.as_str());
            command.title.en
        })
        .collect();
    assert_eq!(
        titles,
        [
            "New style from selection",
            "Update style to match selection",
            "Edit style",
            "Rename style",
            "Delete style",
            "Show the format source"
        ]
    );
}

/// `PROSE-UI-440`: the formatting marks are declared once, homed in the
/// status bar, and `Ctrl+Shift+8` resolves to them. No other command of
/// the table holds the chord, and no menu of the selection lists them.
#[test]
fn the_formatting_marks_home_in_the_status_bar_under_ctrl_shift_8() {
    let declared: Vec<&Command> = COMMANDS
        .iter()
        .filter(|c| c.id == FORMATTING_MARKS)
        .collect();
    assert_eq!(declared.len(), 1);
    assert_eq!(declared[0].home, Home::StatusBar);
    assert_eq!(FORMATTING_MARKS_CHORD.to_string(), "Ctrl+Shift+8");
    let mut keymap = Keymap::new();
    bind_keys(&mut keymap);
    assert_eq!(
        keymap.resolve(FORMATTING_MARKS_CHORD),
        Some(FORMATTING_MARKS)
    );
    let holders = COMMANDS
        .iter()
        .filter(|c| c.keybindings.contains(&FORMATTING_MARKS_CHORD))
        .count();
    assert_eq!(holders, 1, "no other command of the table holds the chord");
    assert!(!formats_selection(FORMATTING_MARKS));
    assert!(!CONTEXT_MENU.contains(&FORMATTING_MARKS));
    assert!(!BAR_MARKS.iter().any(|(id, _)| *id == FORMATTING_MARKS));
}

/// `PROSE-UI-561`: the headings list is declared once, homed in the status
/// bar, and holds no chord.
#[test]
fn the_headings_list_homes_in_the_status_bar_with_no_chord() {
    let declared: Vec<&Command> = COMMANDS.iter().filter(|c| c.id == HEADINGS).collect();
    assert_eq!(declared.len(), 1);
    assert_eq!(declared[0].home, Home::StatusBar);
    assert!(declared[0].keybindings.is_empty());
    assert!(!CONTEXT_MENU.contains(&HEADINGS));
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
        ambre_commands::shared::CUT,
        ambre_commands::shared::PASTE,
        INSERT_TABLE,
    ] {
        assert!(!READS.contains(&id), "{id:?}");
    }
}
