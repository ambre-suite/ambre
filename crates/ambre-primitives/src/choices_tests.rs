use crate::commands::tests::{one, verdict};

const NONE: Vec<String> = Vec::new();

/// A command that sends a shape, and the three shapes it carries.
const DRAW: &[(&str, &str)] = &[
    ("command", "ToileCommand::Draw"),
    ("command-built", "ToileCommand::Draw view"),
    ("choice", "Shape::Line ToileCommand::Draw"),
];

/// The verdict on [`DRAW`] with `more`.
fn draw(more: &[(&str, &str)], lines: &str) -> Vec<String> {
    verdict(&[DRAW, more].concat(), lines)
}

#[test]
fn a_value_no_control_of_its_application_builds_is_refused() {
    one(&draw(&[], ""), "code.rs:7: no view");
    one(
        &draw(&[("choice-built", "Shape::Line none")], ""),
        "no view",
    );
    let prose = ("choice-built", "Shape::Line prose");
    one(&draw(&[prose], ""), "builds toile Shape::Line");
    for page in ["toile", "shared"] {
        let built = format!("Shape::Line {page}");
        assert_eq!(draw(&[("choice-built", &built)], ""), NONE, "{page}");
    }
}

#[test]
fn a_function_a_view_uses_is_a_control_of_what_it_builds() {
    let held = ("choice-held", "Shape::Line core::ALL");
    let used = ("choice-used", "core::ALL toile");
    assert_eq!(draw(&[held, used], ""), NONE);
    one(&draw(&[held], ""), "no view");
    one(
        &draw(&[held, ("choice-used", "core::ALL prose")], ""),
        "no view",
    );
}

/// An arm that turns a value into another is a control when a view builds
/// the first value. A value read back from an event is none.
#[test]
fn a_value_that_only_passes_through_is_no_control() {
    let arm = ("choice-mapped", "Shape::Line toile Tool::Line");
    let next = ("choice-mapped", "Tool::Line toile Key::L");
    one(&draw(&[arm], ""), "no view");
    one(&draw(&[arm, next], ""), "no view");
    assert_eq!(
        draw(&[arm, next, ("choice-built", "Key::L toile")], ""),
        NONE
    );
    let event = ("choice-mapped", "Shape::Line toile ToileEvent::Drawn");
    one(&draw(&[event], ""), "no view");
}

/// A view that asks for the default of a type builds the default value alone.
#[test]
fn the_default_a_view_asks_for_is_built() {
    let given = ("choice-fallback", "Shape toile");
    assert_eq!(draw(&[given, ("choice-default", "Shape::Line")], ""), NONE);
    one(
        &draw(&[given, ("choice-default", "Shape::Oval")], ""),
        "no view",
    );
    let prose = ("choice-fallback", "Shape prose");
    one(
        &draw(&[prose, ("choice-default", "Shape::Line")], ""),
        "no view",
    );
}

#[test]
fn an_excused_command_asks_for_no_value() {
    let sent = [("command", "ToileCommand::Draw"), DRAW[2]];
    let line = "ToileCommand::Draw\tstory\tA user locks a shape\n";
    assert_eq!(verdict(&sent, line), NONE);
}

#[test]
fn a_line_excuses_a_value_for_a_cause_that_holds() {
    let story = |name: &str| format!("toile Shape::Line\tstory\t{name}\n");
    assert_eq!(draw(&[], &story("A user locks a shape")), NONE);
    one(&draw(&[], &story("A user hides a shape")), "no open row");
    let engine = "toile Shape::Line\tengine\tan import draws it\n";
    assert_eq!(draw(&[("choice-held", "Shape::Line a::b")], engine), NONE);
    one(&draw(&[], engine), "its cause is not `engine`");
    let apart = "toile Shape::Line\tapart\ta board has no use for it\n";
    assert_eq!(draw(&[("choice-built", "Shape::Line prose")], apart), NONE);
    one(&draw(&[], apart), "its cause is not `apart`");
}

#[test]
fn a_stale_line_of_a_value_is_refused() {
    let line = "toile Shape::Line\tstory\tA user locks a shape\n";
    one(
        &draw(&[("choice-built", "Shape::Line toile")], line),
        "stale",
    );
    one(&verdict(&[], line), "names no value");
}

/// One line names an enum no view builds. It stops at the first value a view
/// builds, so a new control is never hidden behind it.
#[test]
fn a_line_of_a_whole_enum_holds_while_no_view_builds_one() {
    let round = ("choice", "Shape::Round ToileCommand::Draw");
    let line = "toile Shape::*\tstory\tA user locks a shape\n";
    assert_eq!(draw(&[round], line), NONE);
    let built = ("choice-built", "Shape::Round toile");
    one(&draw(&[round, built], line), "stale");
}

#[test]
fn an_event_no_view_reads_is_refused() {
    let event = ("event", "ToileEvent::Drawn");
    one(&verdict(&[event], ""), "reads ToileEvent::Drawn");
    let engine = ("event-read", "ToileEvent::Drawn none");
    one(&verdict(&[event, engine], ""), "reads ToileEvent::Drawn");
    let view = ("event-read", "ToileEvent::Drawn toile");
    assert_eq!(verdict(&[event, view], ""), NONE);
    let line = "ToileEvent::Drawn\tengine\tthe caret needs no word of it\n";
    assert_eq!(verdict(&[event], line), NONE);
    one(&verdict(&[event, view], line), "stale");
}
