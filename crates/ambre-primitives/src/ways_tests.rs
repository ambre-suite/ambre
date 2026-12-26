use crate::choices::Application;
use crate::records::Records;

use super::{HEADER, Judgement, MAP, judge, page_path};

const BOARD: &str = "crates/ambre-toile/src/ui/commands.rs:9";
const MENU: &str = "crates/ambre-toile/src/chrome/menu.rs";

/// The facts of a board of three commands and a value. A menu shows the first
/// command.
const FACTS: &[(&str, &str)] = &[
    (
        "way-command",
        "COMMANDS | toile.cut | Cut | ContextMenu | 1 Char x | 4 Delete",
    ),
    (
        "way-command",
        "COMMANDS | toile.undo | Undo | AmbreMenu | 5 Char z",
    ),
    ("way-command", "COMMANDS | toile.mouse | Mouse | AvatarMenu"),
    ("way-property", "PROPERTIES | toile.fill | Fill"),
    (
        "way-shown",
        "toile.cut | crates/ambre-toile/src/chrome/menu.rs#entries",
    ),
];

/// The judgement of the board on `facts` and the lines of a map. The other
/// applications hold no table, which each run refuses.
fn board(facts: &[(&str, &str)], lines: &str) -> Judgement {
    let facts = facts
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned(), BOARD.to_owned()));
    let records = Records {
        facts: facts.collect(),
        ..Records::default()
    };
    let map = format!("{HEADER}\n{lines}");
    let read = |path: &str| match path {
        MAP => Some(map.clone()),
        "bar.rs" => Some("fn bar() {}".to_owned()),
        _ => None,
    };
    let mut told = judge(&records, &read);
    told.problems
        .retain(|p| !p.contains("so the gate fails closed") && !p.contains("is stale"));
    // The facts home two commands in menus no line shows. One test reads that.
    if !lines.contains("\tgap\t") {
        told.problems
            .retain(|p| !p.contains("which does not show it"));
    }
    told
}

fn page(facts: &[(&str, &str)], lines: &str) -> String {
    let told = board(facts, lines);
    assert_eq!(told.problems, Vec::<String>::new());
    told.pages[&page_path(Application::Toile)].clone()
}

fn refused(lines: &str, why: &str) {
    let told = board(FACTS, lines).problems;
    assert!(told.len() == 1 && told[0].contains(why), "{told:?}");
}

/// The page names the menu that shows a command, its keys as the page draws
/// them, and sets apart what one way reaches.
#[test]
fn a_page_names_each_way_in() {
    let page = page(FACTS, &format!("{MENU}\tmenu\tContext menu"));
    let part = |from: &str, to: &str| {
        let rest = page.split_once(from).expect(from).1;
        rest.split_once(to)
            .map_or(rest, |(part, _)| part)
            .to_owned()
    };
    let one = part("## 1.", "## 2.");
    assert!(one.contains("| Mouse | Command palette |"), "{one}");
    assert!(!one.contains("Undo") && !one.contains("Cut"), "{one}");
    let unseen = part("## 2.", "## 3.");
    assert!(unseen.contains("| Undo | Ctrl+Shift+Z |"), "{unseen}");
    assert!(!unseen.contains("Mouse"), "{unseen}");
    let every = part("## 3.", "## 4.");
    assert!(
        every.contains("| Cut | Context menu |  | Ctrl+X, Shift+Del | yes |"),
        "{every}"
    );
    assert!(part("## 4.", "## 5.").contains("| Fill | nowhere |"));
}

/// Only the table of the palette gives a palette entry. A second step and a
/// slash word read as the page writes them.
#[test]
fn a_list_beside_the_table_is_out_of_the_palette() {
    let facts = [
        (
            "way-command",
            "COMMANDS | toile.a | A | ContextPanel | 1 Char k then 0 F F5",
        ),
        (
            "way-command",
            "COMMANDS | toile.b | B | CreationBar | slash Table",
        ),
        (
            "way-command",
            "PICKS | toile.c | C | ContextMenu | 2 ArrowUp",
        ),
    ];
    let page = page(&facts, "");
    assert!(page.contains("| A | Ctrl+K then F5 |"), "{page}");
    assert!(page.contains("| B | /table |"), "{page}");
    assert!(page.contains("| C |  |  | Alt+Up | no |"), "{page}");
}

/// The longest line wins, so one item of a file may differ from the file.
#[test]
fn a_place_takes_the_line_nearest_to_it() {
    let lines = format!("{MENU}\tnothing\ta list\n{MENU}#entries\tbutton\tSelection bar");
    let told = board(FACTS, &lines);
    assert!(told.pages[&page_path(Application::Toile)].contains("| Cut |  | Selection bar |"));
    assert!(
        told.problems[0].contains("names a command. Remove the line"),
        "{:?}",
        told.problems
    );
}

#[test]
fn a_place_no_line_names_and_a_line_that_names_no_place_are_refused() {
    refused("", "chrome/menu.rs#entries names a command, and no line of");
    let lines = format!("{MENU}\tmenu\tContext menu\ncrates/ambre-toile/src/old.rs\tnothing\tx");
    refused(
        &lines,
        "ways-in.tsv:3: no code at crates/ambre-toile/src/old.rs",
    );
}

/// A control that names no command has a line by its id or by the home its bar
/// shows. Its code must exist, and must not name the command by now.
#[test]
fn a_control_that_names_no_command_has_a_line_of_its_own() {
    let menu = format!("{MENU}\tmenu\tContext menu");
    let bar = format!("{menu}\ntoile.undo\tbutton\tHeader\tbar.rs#bar");
    assert!(page(FACTS, &bar).contains("| Undo |  | Header | Ctrl+Shift+Z | yes |"));
    let home = format!("{menu}\nhome AvatarMenu\tmenu\tAvatar menu\tbar.rs#bar");
    assert!(page(FACTS, &home).contains("| Mouse | Avatar menu |  |  | yes |"));
    let state = format!("{menu}\ntoile.mouse\tnothing\ta state\tbar.rs#bar");
    assert!(!page(FACTS, &state).contains("Mouse"));
    let two = format!("{bar}\ntoile.undo\tbutton\tStatus bar\tbar.rs#bar");
    assert!(page(FACTS, &two).contains("| Undo |  | Header, Status bar |"));
    refused(
        &format!("{menu}\ntoile.undo\tbutton\tHeader\tbar.rs#gone"),
        "no function \"gone\"",
    );
    refused(
        &format!("{menu}\ntoile.gone\tbutton\tHeader\tbar.rs#bar"),
        "no command table holds",
    );
    refused(
        &format!("{menu}\ntoile.cut\tmenu\tContext menu\tbar.rs#bar"),
        "names the command by now",
    );
}

/// The palette sends the user to the home of a command. So a home that does not
/// show it is refused, unless `UNTAGGED` holds the command, and a command its
/// home shows leaves that list. A menu of the region counts as the region.
#[test]
fn a_home_that_does_not_show_its_command_is_refused() {
    let list = |id: &'static str| ("way-shown", id);
    let undo = list("toile.undo | crates/ambre-toile/src/ui/commands.rs#UNTAGGED");
    let mouse = list("toile.mouse | crates/ambre-toile/src/ui/commands.rs#UNTAGGED");
    let cut = list("toile.cut | crates/ambre-toile/src/ui/commands.rs#UNTAGGED");
    let lines = |menu: &str| {
        format!(
            "{MENU}\tmenu\t{menu}\ncrates/ambre-toile/src/ui/commands.rs#UNTAGGED\tgap\tno home"
        )
    };
    let told = |more: &[(&'static str, &'static str)], lines: &str| {
        board(&[FACTS, more].concat(), lines).problems
    };
    let context = lines("Context menu");
    assert_eq!(told(&[undo, mouse], &context), Vec::<String>::new());
    let one = told(&[undo], &context);
    assert!(
        one.len() == 1 && one[0].contains("(toile.mouse) is in the Avatar menu, which does not"),
        "{one:?}"
    );
    let stale = told(&[undo, mouse, cut], &context);
    assert!(
        stale.len() == 1 && stale[0].contains("Take it out of UNTAGGED"),
        "{stale:?}"
    );
    let cell = lines("Cell menu");
    assert_eq!(told(&[undo, mouse], &cell).len(), 1, "a menu of no region");
    let part = format!("{cell}\nin ContextMenu\tmenu\tCell menu");
    assert_eq!(told(&[undo, mouse], &part), Vec::<String>::new());
}

#[test]
fn a_malformed_line_is_refused() {
    let menu = format!("{MENU}\tmenu\tContext menu");
    for (line, why) in [
        ("a\tmenu", "2 fields"),
        ("a\tpanel\tPanel", "is none of"),
        ("a\tmenu\t", "is empty"),
        (&menu, "a second line for"),
    ] {
        refused(&format!("{menu}\n{line}"), why);
    }
}

/// A page that differs, an entry the compiler does not read and an application
/// with no table each fail the gate.
#[test]
fn a_stale_page_and_a_table_nothing_reads_are_refused() {
    let unread = (
        "way-unread".to_owned(),
        "COMMANDS".to_owned(),
        BOARD.to_owned(),
    );
    let records = Records {
        facts: [unread].into(),
        ..Records::default()
    };
    let told = judge(&records, &|path| (path == MAP).then(|| HEADER.to_owned())).problems;
    let holds = |why: &str| told.iter().filter(|p| p.contains(why)).count();
    assert_eq!(holds("does not read an entry of COMMANDS"), 1, "{told:?}");
    assert_eq!(holds("so the gate fails closed"), 4, "{told:?}");
    assert_eq!(holds("is stale. Run `just ways-in-write`"), 4, "{told:?}");
}
