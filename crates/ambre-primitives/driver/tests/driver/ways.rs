//! The entries of the command tables, and the places that show one
//! (`ARCH-154`).

use crate::harness::{Build, Workspace, facts};

const CORE: &str = "\
    pub enum Commands {}\n\
    pub enum Other {}\n\
    pub struct StaticKey<K> { text: &'static str, of: std::marker::PhantomData<fn() -> K> }\n\
    impl<K> StaticKey<K> {\n\
        pub const fn new(text: &'static str) -> Self { Self { text, of: std::marker::PhantomData } }\n\
    }\n\
    impl<K> Copy for StaticKey<K> {}\n\
    impl<K> Clone for StaticKey<K> { fn clone(&self) -> Self { *self } }\n\
    impl<K> PartialEq for StaticKey<K> { fn eq(&self, o: &Self) -> bool { self.text == o.text } }\n";

const COMMANDS: &str = "\
    use ambre_core::{Commands, StaticKey};\n\
    #[derive(Clone, Copy)] pub struct Words { pub en: &'static str, pub fr: &'static str }\n\
    #[derive(Clone, Copy)] pub struct Mods { pub bits: u8 }\n\
    #[derive(Clone, Copy)] pub struct KeyChar(char);\n\
    #[derive(Clone, Copy)] pub enum FunctionKey { F4, F5 }\n\
    #[derive(Clone, Copy)] pub enum Key { Char(KeyChar), F(FunctionKey), Delete }\n\
    #[derive(Clone, Copy)] pub struct Chord { pub mods: Mods, pub key: Key }\n\
    impl Chord {\n\
        pub const fn ctrl(c: char) -> Self { Self { mods: Mods { bits: 1 }, key: Key::Char(KeyChar(c)) } }\n\
        pub const fn bare(key: Key) -> Self { Self { mods: Mods { bits: 0 }, key } }\n\
    }\n\
    #[derive(Clone, Copy)] pub struct Steps { pub first: Chord, pub then: Chord }\n\
    #[derive(Clone, Copy)] pub enum Trigger { None, TwoStep(Steps), Slash(Words) }\n\
    #[derive(Clone, Copy)] pub enum Home { ContextMenu, AmbreMenu }\n\
    #[derive(Clone, Copy)] pub struct Command {\n\
        pub id: StaticKey<Commands>, pub title: Words, pub home: Home,\n\
        pub keybindings: &'static [Chord], pub trigger: Trigger,\n\
    }\n\
    pub struct Property { pub id: StaticKey<Commands>, pub title: Words }\n";

const TABLE: &str = "\
    use ambre_commands::*;\n\
    use ambre_core::{Commands, Other, StaticKey};\n\
    pub const CUT: StaticKey<Commands> = StaticKey::new(\"toile.cut\");\n\
    pub const LINK: StaticKey<Commands> = StaticKey::new(\"toile.link\");\n\
    pub const NOTE: StaticKey<Other> = StaticKey::new(\"toile.note\");\n\
    const fn w(en: &'static str) -> Words { Words { en, fr: \"\" } }\n\
    pub const CUT_COMMAND: Command = Command {\n\
        id: CUT, title: w(\"Cut\"), home: Home::ContextMenu,\n\
        keybindings: &[Chord::ctrl('x'), Chord::bare(Key::Delete), Chord::bare(Key::F(FunctionKey::F5))],\n\
        trigger: Trigger::None,\n\
    };\n\
    pub const COMMANDS: &[Command] = &[\n\
        CUT_COMMAND,\n\
        Command {\n\
            id: LINK, title: w(\"Link\"), home: Home::AmbreMenu, keybindings: &[],\n\
            trigger: Trigger::TwoStep(Steps { first: Chord::ctrl('k'), then: Chord::ctrl('l') }),\n\
        },\n\
        Command { trigger: Trigger::Slash(w(\"Table\")), keybindings: &[], ..CUT_COMMAND },\n\
    ];\n\
    pub const PROPERTIES: &[Property] = &[Property { id: LINK, title: w(\"Fill\") }];\n";

/// The records of a board with [`TABLE`] and `chrome` as its page.
fn board(name: &str, chrome: &str, build: Build) -> Vec<String> {
    let ws = Workspace::new(name);
    ws.file("crates/ambre-core/src/lib.rs", CORE);
    ws.file("crates/ambre-commands/src/lib.rs", COMMANDS);
    ws.file(
        "crates/ambre-toile/src/lib.rs",
        "pub mod table;\npub mod chrome;\n",
    );
    ws.file("crates/ambre-toile/src/table.rs", TABLE);
    ws.file("crates/ambre-toile/src/chrome.rs", chrome);
    ws.compile("ambre_core", "ambre-core", &[], Build::Shipped);
    ws.compile(
        "ambre_commands",
        "ambre-commands",
        &["ambre_core"],
        Build::Shipped,
    );
    ws.compile(
        "ambre_toile",
        "ambre-toile",
        &["ambre_core", "ambre_commands"],
        build,
    )
}

/// A chord a function builds, a struct update and each trigger read as the
/// page reads them. A test build records nothing.
#[test]
fn a_table_gives_the_name_the_home_and_the_keys_of_each_command() {
    let found = board("ways-table", "", Build::Shipped);
    assert_eq!(
        facts(&found, "way-command"),
        [
            "COMMANDS | toile.cut | Cut | ContextMenu | 1 Char x | 0 Delete | 0 F F5",
            "COMMANDS | toile.cut | Cut | ContextMenu | slash Table",
            "COMMANDS | toile.link | Link | AmbreMenu | 1 Char k then 1 Char l",
        ]
    );
    assert_eq!(
        facts(&found, "way-property"),
        ["PROPERTIES | toile.link | Fill"]
    );
    let test = board("ways-table-test", "", Build::Test);
    assert_eq!(facts(&test, "way-command"), Vec::<String>::new());
}

/// A place counts by a constant id, a constant command, an id written in a
/// list or a comparison. A pattern shows nothing, and an id of another kind
/// is no command.
#[test]
fn a_place_that_names_a_command_is_recorded_with_its_item() {
    let chrome = "\
        use crate::table::*;\n\
        use ambre_core::{Commands, StaticKey};\n\
        pub struct Menu { pub edit: &'static [StaticKey<Commands>] }\n\
        pub const MENU: Menu = Menu { edit: &[CUT, StaticKey::new(\"toile.link\")] };\n\
        pub fn bar() -> &'static str { CUT_COMMAND.title.en }\n\
        pub fn find() -> bool { COMMANDS.iter().any(|c| c.id == LINK) }\n\
        pub fn other() -> StaticKey<ambre_core::Other> { NOTE }\n";
    assert_eq!(
        facts(&board("ways-shown", chrome, Build::Shipped), "way-shown"),
        [
            "toile.cut | crates/ambre-toile/src/chrome.rs#MENU.edit",
            "toile.cut | crates/ambre-toile/src/chrome.rs#bar",
            "toile.link | crates/ambre-toile/src/chrome.rs#MENU.edit",
            "toile.link | crates/ambre-toile/src/chrome.rs#find",
        ]
    );
}
