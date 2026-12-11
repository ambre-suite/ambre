use super::*;
use ambre_core::Categories;

const TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Entry",
    fr: "Entry",
};

const fn entry(id: &'static str, home: Home) -> Command {
    Command {
        id: StaticKey::<Commands>::new(id),
        title: TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: StaticKey::<Categories>::new("t"),
        home,
        description: None,
    }
}

static TABLE: [Command; 4] = [
    entry("t.picture", Home::CreationBar),
    entry("t.bold", Home::ContextPanel),
    entry("t.save", Home::AmbreMenu),
    entry("t.table", Home::CreationBar),
];

/// `CHROME-152`: the bar keeps every command its table homes there, in
/// the order of the table, and no other.
#[test]
fn the_bar_keeps_the_creation_entries_of_its_table_alone() {
    let ids: Vec<&str> = creation_entries(&TABLE)
        .iter()
        .map(|c| c.id.as_str())
        .collect();
    assert_eq!(ids, ["t.picture", "t.table"]);
}
