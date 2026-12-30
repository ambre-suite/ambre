use super::*;
use ambre_commands::{KeyBinding, KeyChar};
use ambre_core::{Categories, Icons};

const BOLD: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Bold",
    fr: "Bold",
};
const SORT_ASC: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Sort range ascending",
    fr: "Sort range ascending",
};
const EXPORT: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Export CSV",
    fr: "Export CSV",
};

const TABLE: &[Command] = &[
    Command {
        id: StaticKey::<Commands>::new("t.format.bold"),
        title: BOLD,
        icon: Some(StaticKey::<Icons>::new("format-bold")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::primary(KeyChar::B)],
        category: StaticKey::<Categories>::new("format"),
        home: ambre_commands::Home::ContextPanel,
        description: None,
    },
    Command {
        id: StaticKey::<Commands>::new("t.sort.asc"),
        title: SORT_ASC,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: StaticKey::<Categories>::new("sort"),
        home: ambre_commands::Home::ContextPanel,
        description: None,
    },
    Command {
        id: StaticKey::<Commands>::new("t.interop.export"),
        title: EXPORT,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: StaticKey::<Categories>::new("interop"),
        home: ambre_commands::Home::AmbreMenu,
        description: None,
    },
];

/// An opened palette lists the whole table: every command the application
/// declares, and not a subset (`CHROME-008`).
#[test]
fn an_empty_query_lists_every_declared_command() {
    assert_eq!(filter(TABLE, &|_| None, "", &Locale::En).len(), TABLE.len());
    // Whitespace is not a query either.
    assert_eq!(
        filter(TABLE, &|_| None, "   ", &Locale::En).len(),
        TABLE.len()
    );
}

#[test]
fn a_query_matches_any_case_and_any_position() {
    let hits = filter(TABLE, &|_| None, "RANGE", &Locale::En);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, StaticKey::<Commands>::new("t.sort.asc"));
    assert!(matches("Export CSV", "csv"));
    assert!(matches("Export CSV", "Export"));
}

#[test]
fn a_query_that_answers_nothing_lists_nothing() {
    assert!(filter(TABLE, &|_| None, "zzz", &Locale::En).is_empty());
}

fn entry(key: u8, label: &str) -> PaletteEntry {
    PaletteEntry {
        key: PaletteKey::Channel(Id::from_bytes([key; 16])),
        label: label.into(),
        hint: None,
    }
}

/// Each row as the label of its entry or the id of its command.
fn shown(entries: &[PaletteEntry], query: &str) -> Vec<String> {
    rows(entries, TABLE, &|_| None, &[], query, &Locale::En)
        .into_iter()
        .map(|row| match row {
            PaletteRow::Entry(e) => e.label.clone(),
            PaletteRow::Command(c) => c.id.as_str().to_owned(),
            PaletteRow::Shell(row) => row.title().en.to_owned(),
        })
        .collect()
}

/// The six rows of the shell follow the table in the mockup order. Each
/// row reads the words, the tag and the chord of the mockup
/// (`CHROME-008`, `CHROME-465` to `CHROME-469`).
#[test]
fn the_shell_rows_follow_the_table_in_the_mockup_order() {
    let listed = rows(&[], TABLE, &|_| None, &ShellRow::ALL, "", &Locale::En);
    assert_eq!(listed.len(), TABLE.len() + ShellRow::ALL.len());
    let shell: Vec<ShellRow> = listed
        .iter()
        .filter_map(|row| match row {
            PaletteRow::Shell(row) => Some(*row),
            PaletteRow::Entry(_) | PaletteRow::Command(_) => None,
        })
        .collect();
    assert_eq!(shell, ShellRow::ALL);
    assert!(
        listed
            .iter()
            .take(TABLE.len())
            .all(|row| matches!(row, PaletteRow::Command(_))),
        "the table comes first"
    );
    let words: Vec<&str> = ShellRow::ALL.iter().map(|row| row.title().en).collect();
    assert_eq!(
        words,
        [
            "Show the panel",
            "Back to home",
            "Version history",
            "Dark theme",
            "Settings",
            "Sign out"
        ]
    );
    let homes: Vec<Home> = ShellRow::ALL.iter().map(|row| row.home()).collect();
    assert_eq!(
        homes,
        [
            Home::StatusBar,
            Home::AmbreMenu,
            Home::AmbreMenu,
            Home::AvatarMenu,
            Home::AvatarMenu,
            Home::AvatarMenu
        ]
    );
    let chords: Vec<Option<String>> = ShellRow::ALL
        .iter()
        .map(|row| row.chord().map(|kb| kb.to_string()))
        .collect();
    assert_eq!(
        chords,
        [
            Some(KeyBinding::primary(KeyChar::new('.')).to_string()),
            None,
            None,
            None,
            Some(KeyBinding::primary(KeyChar::new(',')).to_string()),
            None
        ]
    );
    // A query narrows the rows of the shell as it narrows the table.
    let narrowed = rows(&[], TABLE, &|_| None, &ShellRow::ALL, "theme", &Locale::En);
    assert!(matches!(
        narrowed.as_slice(),
        [PaletteRow::Shell(ShellRow::DarkTheme)]
    ));
}

/// The entries an application supplies come before its commands, each
/// side filtered by the one query.
#[test]
fn the_entries_of_the_application_come_before_the_commands() {
    let entries = [entry(1, "budget"), entry(2, "general"), entry(3, "Bob")];
    assert_eq!(shown(&entries, "b"), ["budget", "Bob", "t.format.bold"]);
    // An application that supplies none sees the commands alone.
    assert_eq!(shown(&[], "").len(), TABLE.len());
}

/// A query that starts with `>` drops the entries, and what follows it
/// filters the commands.
#[test]
fn a_query_that_starts_with_a_chevron_lists_the_commands_alone() {
    let entries = [entry(1, "export-notes"), entry(2, "Bold ideas")];
    assert_eq!(
        shown(&entries, ">"),
        ["t.format.bold", "t.sort.asc", "t.interop.export"]
    );
    assert_eq!(shown(&entries, " > export"), ["t.interop.export"]);
}

/// The find row takes the typed text, trimmed (`CHROME-718`). A blank query
/// has none, and neither has one that asks for commands alone (`CHROME-094`).
#[test]
fn a_blank_query_and_a_chevron_seek_no_text() {
    assert_eq!(
        sought(" the budget "),
        FindText::new("the budget".to_owned())
    );
    for query in ["", "  ", ">", " > export"] {
        assert_eq!(sought(query), None, "{query:?}");
    }
}

/// Each home region names its own word to the stylesheet, so no two
/// regions share the colour of a tag (`CHROME-282`).
#[test]
fn each_home_region_names_its_own_tag() {
    let homes = [
        Home::StatusBar,
        Home::ContextPanel,
        Home::CreationBar,
        Home::ContextMenu,
        Home::AmbreMenu,
        Home::AvatarMenu,
    ];
    let slugs: std::collections::BTreeSet<&str> = homes.into_iter().map(Home::slug).collect();
    assert_eq!(slugs.len(), homes.len());
}

/// Rows keep the table's order, so they do not move under the user as the
/// query narrows.
#[test]
fn rows_keep_the_declaration_order() {
    let ids: Vec<StaticKey<Commands>> = filter(TABLE, &|_| None, "o", &Locale::En)
        .iter()
        .map(|c| c.id)
        .collect();
    assert_eq!(
        ids,
        vec![
            StaticKey::<Commands>::new("t.format.bold"),
            StaticKey::<Commands>::new("t.sort.asc"),
            StaticKey::<Commands>::new("t.interop.export"),
        ]
    );
}

/// `UI-THREAD-036`: a command that counts the selection answers under the name
/// it shows and under its plain one.
#[test]
fn a_counted_command_answers_under_both_its_names() {
    let counted = TABLE.first().expect("the table lists a command");
    let title = |id| (id == counted.id).then(|| ambre_core::Validated::new("Insert 3 rows above"));
    let plain = counted.title.pick(&Locale::En);
    for query in ["3 rows", plain.as_str()] {
        let hits = filter(TABLE, &title, query, &Locale::En);
        assert!(hits.iter().any(|c| c.id == counted.id), "{query}");
    }
    assert!(filter(TABLE, &|_| None, "3 rows", &Locale::En).is_empty());
}
