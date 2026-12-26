use super::{HEADER, TYPES, judge, shipped};
use crate::records::Records;
use crate::run::Compile;

/// The roadmap of the tests: one open story, one ticked.
const ROADMAP: &str = "| `[ ]` A user locks a shape | MVP | why |\n\
    | `[x]` A user hides a shape | MVP | why |\n";

/// Records that declare one sent variant, one value and one event per type,
/// then `facts`.
pub fn records(facts: &[(&str, &str)]) -> Records {
    let mut records = Records::default();
    for name in TYPES {
        records.add(&format!("fact\tcommand\t{name}::Undo\tmessage.rs:1"));
        records.add(&format!("fact\tcommand-built\t{name}::Undo view\tui.rs:1"));
    }
    for app in ["Prose", "Trame", "Toile", "Murmure"] {
        records.add(&format!(
            "fact\tchoice\tKind::A {app}Command::Undo\tmessage.rs:1"
        ));
        records.add(&format!("fact\tevent\t{app}Event::Undone\tmessage.rs:1"));
        records.add(&format!("fact\tevent-read\t{app}Event::Undone shared\t-"));
    }
    records.add("fact\tevent\tUiEvent::Undone\tui.rs:1");
    records.add("fact\tevent-read\tUiEvent::Undone shared\t-");
    records.add("fact\tchoice-built\tKind::A shared\t-");
    for (name, value) in facts {
        records.add(&format!("fact\t{name}\t{value}\tcode.rs:7"));
    }
    records
}

/// The verdict on `facts` with `lines` in the exceptions file.
pub fn verdict(facts: &[(&str, &str)], lines: &str) -> Vec<String> {
    judge(
        &records(facts),
        Some(&format!("# why\n{HEADER}\n{lines}")),
        Some(ROADMAP),
    )
}

/// Asserts one defect that holds `part`.
pub fn one(found: &[String], part: &str) {
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].contains(part), "{part}\n{found:#?}");
}

const LOCK: (&str, &str) = ("command", "ToileCommand::Lock");
const BY_VIEW: (&str, &str) = ("command-built", "ToileCommand::Lock view");
const BY_ENGINE: (&str, &str) = ("command-built", "ToileCommand::Lock engine");

#[test]
fn a_command_no_view_builds_is_refused() {
    assert_eq!(verdict(&[LOCK, BY_VIEW], ""), Vec::<String>::new());
    one(&verdict(&[LOCK], ""), "code.rs:7: no view");
    one(&verdict(&[LOCK, BY_ENGINE], ""), "the Logic side does");
}

#[test]
fn the_caller_of_a_message_function_is_the_sender() {
    let helper = ("command-helper", "ToileCommand::Lock message::lock");
    let called = ("command-called", "message::lock view");
    let other = ("command-called", "message::hide view");
    assert_eq!(verdict(&[LOCK, helper, called], ""), Vec::<String>::new());
    one(&verdict(&[LOCK, helper, other], ""), "no view");
}

#[test]
fn an_engine_line_needs_an_engine_sender() {
    let line = "ToileCommand::Lock\tengine\tthe replay sends it\n";
    assert_eq!(verdict(&[LOCK, BY_ENGINE], line), Vec::<String>::new());
    one(&verdict(&[LOCK], line), "its cause is not `engine`");
}

#[test]
fn a_story_line_needs_an_open_story() {
    let open = "ToileCommand::Lock\tstory\tA user locks a shape\n";
    assert_eq!(verdict(&[LOCK], open), Vec::<String>::new());
    let ticked = "ToileCommand::Lock\tstory\tA user hides a shape\n";
    one(&verdict(&[LOCK], ticked), "no open row");
    let unknown = "ToileCommand::Lock\tstory\tA user paints a shape\n";
    one(&verdict(&[LOCK], unknown), "no open row");
}

#[test]
fn a_sibling_is_a_command_a_view_builds() {
    let line =
        |sibling: &str| format!("ToileCommand::Lock\tstory\tA user locks a shape\t{sibling}\n");
    let sent = verdict(&[LOCK], &line("ToileCommand::Undo"));
    assert_eq!(sent, Vec::<String>::new());
    let unsent = ("command-built", "ToileCommand::Hide engine");
    let hide = verdict(&[LOCK, unsent], &line("ToileCommand::Hide"));
    one(&hide, "no view builds ToileCommand::Hide");
    let unknown = verdict(&[LOCK], &line("ToileCommand::Paint"));
    one(&unknown, "no view builds ToileCommand::Paint");
}

#[test]
fn a_stale_line_is_refused() {
    let line = "ToileCommand::Lock\tengine\tthe replay sends it\n";
    one(&verdict(&[LOCK, BY_VIEW, BY_ENGINE], line), "stale");
    one(&verdict(&[], line), "names no variant");
}

#[test]
fn a_line_out_of_format_is_refused() {
    one(&verdict(&[], "ToileCommand::Lock\tengine\n"), "2 fields");
    one(&verdict(&[], "ToileCommand::Lock\tengine\t\n"), "empty");
    one(&verdict(&[], "ToileCommand::Lock\tengine\ta\t\n"), "fourth");
    one(
        &verdict(&[], "ToileCommand::Lock\tengine\ta\tb\tc\n"),
        "fourth",
    );
    one(&verdict(&[], "ToileCommand::Lock\tlater\twhy\n"), "none of");
    let twice = "ToileCommand::Lock\tengine\ta\nToileCommand::Lock\tengine\tb\n";
    one(&verdict(&[LOCK, BY_ENGINE], twice), "a second line");
    one(&judge(&records(&[]), Some(""), Some(ROADMAP)), "header");
}

#[test]
fn a_source_the_gate_cannot_read_fails_closed() {
    one(&judge(&records(&[]), None, Some(ROADMAP)), "cannot read");
    one(&judge(&records(&[]), Some(HEADER), None), "cannot read");
    let empty = judge(&Records::default(), Some(HEADER), Some(ROADMAP));
    // The five command types, the values of the four applications and the
    // five event types.
    assert_eq!(empty.len(), TYPES.len() + 4 + 5, "{empty:#?}");
}

#[test]
fn the_gate_reads_the_shipped_wasm_line_alone() {
    let line = |args: &str| Compile {
        rustflags: None,
        args: args.split_whitespace().map(str::to_owned).collect(),
    };
    assert!(shipped(&line(
        "--target wasm32-unknown-unknown --workspace --lib"
    )));
    assert!(!shipped(&line("--workspace --all-targets")));
    assert!(!shipped(&line(
        "--target wasm32-unknown-unknown -p ambre-app --lib"
    )));
}
