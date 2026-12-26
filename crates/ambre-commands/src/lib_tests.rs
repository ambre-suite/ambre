use super::*;
use ambre_core::{Categories, Commands, Count, Icons, Properties, StaticKey};

/// `ZOOM-004`, `ZOOM-005`: the zoom chords are one decision, read by
/// every application. A plain key and another modifier are no zoom.
/// Shift is free for a step, and `Ctrl+Shift+0` stays Fit to window
/// (`CHROME-387`).
#[test]
fn the_zoom_chords_step_the_zoom_in_every_application() {
    use ambre_core::ZoomStep;
    let ctrl = ModifierKeys::PRIMARY;
    for (c, step) in [
        ('=', ZoomStep::In),
        ('+', ZoomStep::In),
        ('-', ZoomStep::Out),
        ('0', ZoomStep::Reset),
    ] {
        let key = Key::Char(KeyChar::new(c));
        assert_eq!(shared::zoom_step(key, ctrl), Some(step), "{c}");
        let shifted = (step != ZoomStep::Reset).then_some(step);
        assert_eq!(
            shared::zoom_step(key, ctrl.with(ModifierKeys::SHIFT)),
            shifted
        );
        assert_eq!(shared::zoom_step(key, ModifierKeys::NONE), None);
        assert_eq!(shared::zoom_step(key, ctrl.with(ModifierKeys::ALT)), None);
    }
    assert_eq!(shared::zoom_step(Key::Char(KeyChar::Z), ctrl), None);
    let fit = shared::FIT_SHIFT_CHORD;
    assert_eq!(shared::zoom_step(fit.key, fit.mods), None);
}

const BOLD_TITLE: crate::TitleWords = crate::TitleWords {
    en: "Bold",
    fr: "Gras",
};

const ITALIC_TITLE: crate::TitleWords = crate::TitleWords {
    en: "Italic",
    fr: "Italique",
};

const FORMAT: StaticKey<Categories> = StaticKey::<Categories>::new("format");

const COMMANDS: &[Command] = &[
    Command {
        id: StaticKey::<Commands>::new("prose.format.bold"),
        title: BOLD_TITLE,
        icon: Some(StaticKey::<Icons>::new("bold")),
        trigger: Trigger::Chords,
        keybindings: &[KeyBinding::primary(KeyChar::B)],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: StaticKey::<Commands>::new("prose.format.italic"),
        title: ITALIC_TITLE,
        icon: Some(StaticKey::<Icons>::new("italic")),
        trigger: Trigger::Chords,
        keybindings: &[KeyBinding::primary(KeyChar::I)],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
];

/// A table shaped like a real application's clipboard and history rows. It
/// holds the shared identities and the shared chords, which is what every
/// table declares once this crate owns them.
const EDITING: &[Command] = &[
    Command {
        id: StaticKey::<Commands>::new("prose.history.redo"),
        title: BOLD_TITLE,
        icon: None,
        trigger: Trigger::Chords,
        keybindings: shared::REDO_CHORDS,
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: shared::COPY,
        title: BOLD_TITLE,
        icon: None,
        trigger: Trigger::Chords,
        keybindings: shared::COPY_CHORDS,
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: shared::PASTE,
        title: BOLD_TITLE,
        icon: None,
        trigger: Trigger::Chords,
        keybindings: shared::PASTE_CHORDS,
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
];

#[test]
fn find_returns_matching_command() {
    let cmd = find(COMMANDS, StaticKey::<Commands>::new("prose.format.italic")).unwrap();
    assert_eq!(cmd.title.pick(&Locale::Fr).as_str(), "Italique");
    assert_eq!(cmd.title.pick(&Locale::En).as_str(), "Italic");
    assert!(find(COMMANDS, StaticKey::<Commands>::new("prose.format.unknown")).is_none());
}

#[test]
fn keymap_resolves_default_bindings() {
    let km = Keymap::from_commands([COMMANDS]);
    assert_eq!(km.len().get(), 2);
    assert_eq!(
        km.resolve(KeyBinding::primary(KeyChar::B)),
        Some(StaticKey::<Commands>::new("prose.format.bold"))
    );
    // Shift state matters: Ctrl+Shift+B is not bound.
    assert_eq!(km.resolve(KeyBinding::primary_shift(KeyChar::B)), None);
    assert_eq!(km.resolve(KeyBinding::primary(KeyChar::Z)), None);
}

/// A table where `Ctrl+K` runs a command of its own and begins a
/// two-step chord, as the palette and Link of Prose do.
const TWO_STEPS: &[Command] = &[
    Command {
        id: StaticKey::<Commands>::new("prose.palette"),
        title: BOLD_TITLE,
        icon: None,
        trigger: Trigger::Chords,
        keybindings: &[KeyBinding::primary(KeyChar::K)],
        category: FORMAT,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: StaticKey::<Commands>::new("prose.format.link"),
        title: ITALIC_TITLE,
        icon: None,
        trigger: Trigger::TwoStep(LINK_STEPS),
        keybindings: &[],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
];

const LINK_STEPS: TwoStepChord = TwoStepChord {
    first: KeyBinding::primary(KeyChar::K),
    then: KeyBinding::new(ModifierKeys::NONE, Key::Char(KeyChar::K)),
};

/// `UI-THREAD-073`, `UI-THREAD-074`, `UI-THREAD-075`: the first step
/// runs its own command and arms; the second step runs the two-step
/// chord and disarms. Any other chord, Escape included, disarms and
/// resolves alone.
#[test]
fn a_two_step_chord_runs_on_its_second_step() {
    let palette = StaticKey::<Commands>::new("prose.palette");
    let link = StaticKey::<Commands>::new("prose.format.link");
    let km = Keymap::from_commands([TWO_STEPS]);
    let k = LINK_STEPS.then;
    let first = km.read(Armed::Idle, LINK_STEPS.first);
    assert_eq!(
        first.runs,
        Runs::Chord(palette),
        "the first step runs its own"
    );
    assert_eq!(first.armed, Armed::After(LINK_STEPS.first));
    let second = km.read(first.armed, k);
    assert_eq!(second.runs, Runs::SecondStep(link));
    assert_eq!(second.armed, Armed::Idle, "the second step disarms");
    assert_eq!(
        km.read(Armed::Idle, k).runs,
        Runs::Nothing,
        "K alone runs nothing"
    );
    let escape = KeyBinding::new(ModifierKeys::NONE, Key::Escape);
    let b = KeyBinding::new(ModifierKeys::NONE, Key::Char(KeyChar::B));
    for other in [escape, b, KeyBinding::primary_shift(KeyChar::K)] {
        let read = km.read(first.armed, other);
        assert_eq!(read.runs, km.read(Armed::Idle, other).runs, "{other}");
        assert_eq!(read.armed, Armed::Idle, "{other} disarms");
        assert_eq!(km.read(read.armed, k).runs, Runs::Nothing, "{other}");
    }
    let again = km.read(first.armed, LINK_STEPS.first);
    assert_eq!(again.runs, Runs::Chord(palette), "the first step again");
    assert_eq!(again.armed, first.armed, "arms once more");
}

/// `UI-THREAD-076`, `UI-THREAD-078`: the chip is the first chord, else
/// the two-step chord, else the slash word, lowercased after a slash in
/// the interface language.
#[test]
fn the_chip_of_a_command_is_its_chord_its_two_steps_or_its_slash_word() {
    let chip = |id: &'static str| {
        find(TWO_STEPS, StaticKey::<Commands>::new(id))
            .and_then(Command::chip)
            .map(|c| c.to_string())
    };
    assert_eq!(chip("prose.palette").as_deref(), Some("Ctrl+K"));
    assert_eq!(chip("prose.format.link").as_deref(), Some("Ctrl+K K"));
    let table = Command {
        id: StaticKey::<Commands>::new("prose.insert.table"),
        title: BOLD_TITLE,
        icon: None,
        trigger: Trigger::Slash(words!("Table")),
        keybindings: &[],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    };
    assert_eq!(table.chord(), None, "no chord for aria-keyshortcuts");
    let slash = table.chip().map(|c| c.to_string());
    assert_eq!(slash.as_deref(), Some("/table"));
    show_locale(Locale::Fr);
    let slash = table.chip().map(|c| c.to_string());
    show_locale(Locale::En);
    assert_eq!(slash.as_deref(), Some("/tableau"));
    assert_eq!(
        COMMANDS.first().and_then(Command::chip),
        Some(Chip::Chord(KeyBinding::primary(KeyChar::B)))
    );
}

#[test]
fn rebinding_reports_the_displaced_command() {
    let mut km = Keymap::from_commands([COMMANDS]);
    let displaced = km.bind(
        KeyBinding::primary(KeyChar::B),
        StaticKey::<Commands>::new("prose.format.italic"),
    );
    assert_eq!(
        displaced,
        Some(StaticKey::<Commands>::new("prose.format.bold"))
    );
    assert_eq!(
        km.resolve(KeyBinding::primary(KeyChar::B)),
        Some(StaticKey::<Commands>::new("prose.format.italic"))
    );
    assert_eq!(
        km.unbind(KeyBinding::primary(KeyChar::B)),
        Some(StaticKey::<Commands>::new("prose.format.italic"))
    );
    assert!(km.resolve(KeyBinding::primary(KeyChar::B)).is_none());
}

/// A rebinding reaches its own chord and no other: every chord it did not
/// name resolves to the command it resolved to before (`UI-THREAD-042`).
#[test]
fn a_rebinding_leaves_every_other_chord_alone() {
    let mut km = Keymap::from_commands([COMMANDS, EDITING]);
    let chords: Vec<KeyBinding> = COMMANDS
        .iter()
        .chain(EDITING)
        .flat_map(|c| c.keybindings.iter().copied())
        .chain([
            KeyBinding::primary(KeyChar::Q),
            KeyBinding::primary_shift(KeyChar::B),
        ])
        .collect();
    let before: Vec<Option<StaticKey<Commands>>> =
        chords.iter().map(|&kb| km.resolve(kb)).collect();

    let rebound = KeyBinding::primary(KeyChar::B);
    km.bind(rebound, StaticKey::<Commands>::new("prose.format.italic"));
    km.bind(
        KeyBinding::primary(KeyChar::Q),
        StaticKey::<Commands>::new("prose.format.bold"),
    );

    for (kb, was) in chords.iter().zip(before) {
        if *kb == rebound || *kb == KeyBinding::primary(KeyChar::Q) {
            continue;
        }
        assert_eq!(km.resolve(*kb), was, "{kb} moved");
    }
}

const BLANK: crate::TitleWords = crate::TitleWords { en: "", fr: "" };

const BLANK_DESCRIPTION: crate::TitleWords = crate::TitleWords { en: " ", fr: " " };

const ENGLISH_ONLY: crate::TitleWords = crate::TitleWords {
    en: "Bold",
    fr: " ",
};

/// A command on the file outside the Ambre menu is a defect of the table.
/// So is a command on the account outside the avatar menu. A
/// command of another group may live in any region (`CHROME-154`,
/// `CHROME-156`).
#[test]
fn a_command_on_the_file_or_the_account_homed_away_is_a_defect() {
    let save = StaticKey::<Commands>::new("t.file.save");
    let theme = StaticKey::<Commands>::new("t.account.theme");
    let bold = StaticKey::<Commands>::new("t.format.bold");
    let entry = |id, category, home| Command {
        id,
        title: BOLD_TITLE,
        icon: None,
        trigger: Trigger::Chords,
        keybindings: &[],
        category,
        home,
        description: None,
    };
    let homed = [
        entry(save, shared::FILE, Home::AmbreMenu),
        entry(theme, shared::ACCOUNT, Home::AvatarMenu),
        entry(bold, FORMAT, Home::AvatarMenu),
    ];
    assert_eq!(table_defects(&homed), []);
    let away = [
        entry(save, shared::FILE, Home::ContextPanel),
        entry(theme, shared::ACCOUNT, Home::AmbreMenu),
    ];
    assert_eq!(
        table_defects(&away),
        [
            TableDefect::HomedAway(save, Home::ContextPanel),
            TableDefect::HomedAway(theme, Home::AmbreMenu),
        ]
    );
}

/// Each command on the file takes one place in the file menu. That is the
/// import, an export row that names its extension, or the palette alone
/// (`CHROME-300`, `CHROME-307`).
#[test]
fn a_file_menu_places_each_command_on_the_file_once() {
    const IMPORT: StaticKey<Commands> = StaticKey::<Commands>::new("t.file.import");
    const SAVE: StaticKey<Commands> = StaticKey::<Commands>::new("t.file.save");
    let (import, csv, save, bold) = (IMPORT, CSV, SAVE, BOLD);
    let entry = |id, category, home| Command {
        id,
        title: BOLD_TITLE,
        icon: None,
        trigger: Trigger::Chords,
        keybindings: &[],
        category,
        home,
        description: None,
    };
    let table = [
        entry(import, shared::FILE, Home::AmbreMenu),
        entry(csv, shared::FILE, Home::AmbreMenu),
        entry(save, shared::FILE, Home::AmbreMenu),
        entry(bold, FORMAT, Home::ContextPanel),
    ];
    const fn row(command: StaticKey<Commands>, en: &'static str) -> ExportRow {
        ExportRow {
            command,
            label: crate::TitleWords { en, fr: en },
            glyph: ExportGlyph::Download,
        }
    }
    const CSV: StaticKey<Commands> = StaticKey::<Commands>::new("t.file.export_csv");
    const BOLD: StaticKey<Commands> = StaticKey::<Commands>::new("t.format.bold");
    const NAMED: &[ExportRow] = &[row(CSV, "Comma-separated values (.csv)")];
    const BARE: &[ExportRow] = &[row(CSV, "CSV"), row(BOLD, "PDF (.pdf)...")];
    let good = FileMenu {
        find: StaticKey::<Commands>::new("t.find"),
        import,
        exports: NAMED,
        palette_only: &[SAVE],
        view_rows: &[],
        setup_rows: &[],
    };
    assert_eq!(file_menu_defects(&good, &table), []);
    let bad = FileMenu {
        find: StaticKey::<Commands>::new("t.find"),
        import,
        exports: BARE,
        palette_only: &[IMPORT],
        view_rows: &[],
        setup_rows: &[],
    };
    assert_eq!(
        file_menu_defects(&bad, &table),
        [
            FileMenuDefect::NotOnTheFile(bold),
            FileMenuDefect::PlacedTwice(import),
            FileMenuDefect::Unplaced(save),
            FileMenuDefect::NoExtension(csv, Locale::En),
            FileMenuDefect::NoExtension(csv, Locale::Fr),
        ]
    );
}

/// `CHROME-369`: Print runs the first row of Export that shows a
/// printer, and a menu with no paged file has no Print.
#[test]
fn print_runs_the_first_paged_row_of_export() {
    const fn row(command: &'static str, glyph: ExportGlyph) -> ExportRow {
        ExportRow {
            command: StaticKey::<Commands>::new(command),
            label: words!("A (.a)", "A (.a)"),
            glyph,
        }
    }
    const PAGED: &[ExportRow] = &[
        row("t.file.export_png", ExportGlyph::Image),
        row("t.file.export_pdf", ExportGlyph::Print),
        row("t.file.export_selection_pdf", ExportGlyph::Print),
    ];
    const FLAT: &[ExportRow] = &[row("t.file.export_csv", ExportGlyph::Download)];
    let import = StaticKey::<Commands>::new("t.file.import");
    let menu = |exports| FileMenu {
        find: StaticKey::<Commands>::new("t.find"),
        import,
        exports,
        palette_only: &[],
        view_rows: &[],
        setup_rows: &[],
    };
    assert_eq!(
        menu(PAGED).print(),
        Some(StaticKey::<Commands>::new("t.file.export_pdf"))
    );
    assert_eq!(menu(FLAT).print(), None);
}

/// `CHROME-386`: Export splits after the three rows of the mockup, and
/// a menu of three rows or fewer keeps one group.
#[test]
fn the_export_rows_split_after_the_three_of_the_mockup() {
    const fn row(command: &'static str) -> ExportRow {
        ExportRow {
            command: StaticKey::<Commands>::new(command),
            label: words!("A (.a)", "A (.a)"),
            glyph: ExportGlyph::Download,
        }
    }
    const FIVE: &[ExportRow] = &[
        row("t.file.export_a"),
        row("t.file.export_b"),
        row("t.file.export_c"),
        row("t.file.export_d"),
        row("t.file.export_e"),
    ];
    let ids = |rows: &[ExportRow]| rows.iter().map(|r| r.command.as_str()).collect::<Vec<_>>();
    let menu = |exports| FileMenu {
        find: StaticKey::<Commands>::new("t.find"),
        import: StaticKey::<Commands>::new("t.file.import"),
        exports,
        palette_only: &[],
        view_rows: &[],
        setup_rows: &[],
    };
    let five = menu(FIVE).export_groups();
    assert_eq!(
        ids(five.mockup),
        ["t.file.export_a", "t.file.export_b", "t.file.export_c"]
    );
    assert_eq!(ids(five.others), ["t.file.export_d", "t.file.export_e"]);
    let Some(three) = FIVE.get(..3) else {
        return;
    };
    let three = menu(three).export_groups();
    assert_eq!(three.mockup.len(), 3);
    assert!(three.others.is_empty());
    let Some(two) = FIVE.get(..2) else {
        return;
    };
    assert_eq!(menu(two).export_groups().mockup.len(), 2);
}

/// `CHROME-152`: a command that inserts an object or arms a tool lives in
/// the creation bar, and the bar homes no other command.
#[test]
fn the_creation_bar_homes_every_insert_and_tool_and_nothing_else() {
    let picture = StaticKey::<Commands>::new("t.insert.picture");
    let pen = StaticKey::<Commands>::new("t.tool.pen");
    let bold = StaticKey::<Commands>::new("t.format.bold");
    let entry = |id, category, home| Command {
        id,
        title: BOLD_TITLE,
        icon: None,
        trigger: Trigger::Chords,
        keybindings: &[],
        category,
        home,
        description: None,
    };
    let homed = [
        entry(picture, shared::INSERT, Home::CreationBar),
        entry(pen, shared::TOOL, Home::CreationBar),
        entry(bold, FORMAT, Home::ContextPanel),
    ];
    assert_eq!(table_defects(&homed), []);
    let away = [
        entry(picture, shared::INSERT, Home::ContextPanel),
        entry(pen, shared::TOOL, Home::StatusBar),
        entry(bold, FORMAT, Home::CreationBar),
    ];
    assert_eq!(
        table_defects(&away),
        [
            TableDefect::HomedAway(picture, Home::ContextPanel),
            TableDefect::HomedAway(pen, Home::StatusBar),
            TableDefect::CreatesNothing(bold),
        ]
    );
}

/// A whole table has no defect, and each part of a description that goes
/// missing is named (`UI-THREAD-019`, `UI-THREAD-037`).
#[test]
fn a_table_names_each_missing_part_of_a_description() {
    assert_eq!(table_defects(COMMANDS), []);
    assert_eq!(table_defects(EDITING), []);

    let bold = StaticKey::<Commands>::new("prose.format.bold");
    let other = StaticKey::<Commands>::new("prose.format.other");
    const CHORD: &[KeyBinding] = &[KeyBinding::primary(KeyChar::B)];
    let broken = [
        Command {
            id: bold,
            title: BLANK,
            icon: Some(StaticKey::<Icons>::new(" ")),
            trigger: Trigger::Chords,
            keybindings: CHORD,
            category: StaticKey::<Categories>::new(""),
            home: Home::ContextPanel,
            description: Some(BLANK_DESCRIPTION),
        },
        Command {
            id: other,
            title: ENGLISH_ONLY,
            icon: None,
            trigger: Trigger::Chords,
            keybindings: CHORD,
            category: FORMAT,
            home: Home::ContextPanel,
            description: None,
        },
        Command {
            id: bold,
            title: BOLD_TITLE,
            icon: None,
            trigger: Trigger::Chords,
            keybindings: &[],
            category: FORMAT,
            home: Home::ContextPanel,
            description: None,
        },
    ];
    assert_eq!(
        table_defects(&broken),
        [
            TableDefect::Unlabelled(bold, Locale::Fr),
            TableDefect::Unlabelled(bold, Locale::En),
            TableDefect::Ungrouped(bold),
            TableDefect::BlankIcon(bold),
            TableDefect::BlankDescription(bold, Locale::Fr),
            TableDefect::BlankDescription(bold, Locale::En),
            TableDefect::Unlabelled(other, Locale::Fr),
            TableDefect::SharedChord(KeyBinding::primary(KeyChar::B), bold, other),
            TableDefect::DescribedTwice(bold),
        ]
    );
}

#[test]
fn both_redo_chords_reach_the_same_command() {
    let km = Keymap::from_commands([EDITING]);
    let redo = Some(StaticKey::<Commands>::new("prose.history.redo"));
    assert_eq!(km.resolve(KeyBinding::primary_shift(KeyChar::Z)), redo);
    assert_eq!(km.resolve(KeyBinding::primary(KeyChar::Y)), redo);
}

#[test]
fn the_keymap_binds_no_browser_serviced_chord() {
    // The table declares the four clipboard chords, so a surface announces
    // them. The keymap resolves none, so the browser's own event stays the
    // one path (`UI-THREAD-011`, `CHROME-021`).
    let km = Keymap::from_commands([EDITING]);
    for chord in shared::COPY_CHORDS
        .iter()
        .chain(shared::PASTE_CHORDS)
        .chain(shared::PASTE_PLAIN_CHORDS)
    {
        assert_eq!(km.resolve(*chord), None, "{chord} must reach no command");
    }
    assert_eq!(km.len(), Count::of(shared::REDO_CHORDS.len()));
}

#[test]
fn a_command_announces_the_first_chord_it_declares() {
    let redo = find(EDITING, StaticKey::<Commands>::new("prose.history.redo")).unwrap();
    assert_eq!(redo.chord(), Some(KeyBinding::primary_shift(KeyChar::Z)));
    let bold = find(COMMANDS, StaticKey::<Commands>::new("prose.format.bold")).unwrap();
    assert_eq!(bold.chord(), Some(KeyBinding::primary(KeyChar::B)));
}

#[test]
fn command_state_default_is_enabled_visible_untoggled() {
    let s = CommandState::default();
    assert_eq!(s.enabled, ambre_core::Availability::Enabled);
    assert_eq!(s.visible, Listing::Listed);
    assert_eq!(s.toggled, ambre_core::Toggle::Off);
}

const T: crate::TitleWords = crate::TitleWords { en: "x", fr: "x" };

const BOLD: StaticKey<Commands> = StaticKey::<Commands>::new("t.bold");
const SAVE: StaticKey<Commands> = StaticKey::<Commands>::new("t.save");
const FILL: StaticKey<Properties> = StaticKey::<Properties>::new("t.fill");

const TABLE: &[Command] = &[
    Command {
        id: BOLD,
        title: T,
        icon: None,
        trigger: Trigger::Chords,
        keybindings: &[],
        category: StaticKey::<Categories>::new("format"),
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: SAVE,
        title: T,
        icon: None,
        trigger: Trigger::Chords,
        keybindings: &[],
        category: StaticKey::<Categories>::new("file"),
        home: Home::AmbreMenu,
        description: None,
    },
];

const PROPS: &[Property] = &[Property {
    id: FILL,
    title: T,
    icon: None,
}];

#[test]
fn a_bar_of_panel_commands_and_properties_has_no_defect() {
    let bar = [Reach::Command(BOLD), Reach::Property(FILL)];
    assert!(bar_defects(&bar, TABLE, PROPS).is_empty());
}

#[test]
fn a_bar_refuses_the_clipboard_and_a_command_of_another_home() {
    let bar = [Reach::Command(shared::COPY), Reach::Command(SAVE)];
    assert_eq!(
        bar_defects(&bar, TABLE, PROPS),
        vec![
            ReachDefect::ClipboardInBar(shared::COPY),
            ReachDefect::NotPanelHomed(SAVE, Home::AmbreMenu),
        ]
    );
}

#[test]
fn a_menu_opens_on_cut_copy_paste_then_reaches_the_panel_alone() {
    let mut menu = MENU_CLIPBOARD.to_vec();
    menu.push(Reach::Command(BOLD));
    assert!(menu_defects(&menu, TABLE, PROPS).is_empty());
    // A menu that shows copy and paste alone keeps them first.
    let locked = [
        Reach::Command(shared::COPY),
        Reach::Command(shared::PASTE),
        Reach::Command(BOLD),
    ];
    assert!(menu_defects(&locked, TABLE, PROPS).is_empty());
    let late = [Reach::Command(BOLD), Reach::Command(shared::PASTE)];
    assert_eq!(
        menu_defects(&late, TABLE, PROPS),
        vec![ReachDefect::ClipboardNotFirst]
    );
    let swapped = [
        Reach::Command(shared::COPY),
        Reach::Command(shared::CUT),
        Reach::Command(shared::PASTE),
        Reach::Command(SAVE),
    ];
    assert_eq!(
        menu_defects(&swapped, TABLE, PROPS),
        vec![
            ReachDefect::ClipboardNotFirst,
            ReachDefect::NotPanelHomed(SAVE, Home::AmbreMenu),
        ]
    );
}

#[test]
fn a_reach_marker_reads_back_as_its_entry_alone() {
    let cmd = Reach::Command(BOLD);
    let prop = Reach::Property(FILL);
    assert!(cmd.matches_marker(&cmd.marker()));
    assert!(prop.matches_marker(&prop.marker()));
    assert!(!cmd.matches_marker(&prop.marker()));
    assert!(!Reach::Property(StaticKey::<Properties>::new("t.bold")).matches_marker(&cmd.marker()));
}
