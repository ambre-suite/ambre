use super::super::parser::parse_formula;
use super::super::render::render;
use super::super::test_index::index_with;
use super::*;

fn own<'a>(index: &'a SheetIndex) -> impl Fn(Option<&SheetQualifier>) -> Option<&'a SheetIndex> {
    move |q| q.is_none().then_some(index)
}

fn stored(text: &str, index: &SheetIndex) -> String {
    render(&bind(parse_formula(text).unwrap(), &own(index)))
}

fn shown(text: &str, index: &SheetIndex) -> String {
    render(&unbind(parse_formula(text).unwrap(), &own(index)))
}

#[test]
fn a_stored_formula_names_lines_and_reads_back_as_typed() {
    let index = index_with(5, 3);
    let text = stored("SUM(A1:B3)+C2", &index);
    assert!(!text.contains("A1"), "no position is stored: {text}");
    assert!(text.contains('{'), "each reference names its lines: {text}");
    assert_eq!(shown(&text, &index), "SUM(A1:B3)+C2");
}

#[test]
fn a_position_past_the_used_range_stays_a_position() {
    let index = index_with(5, 3);
    assert_eq!(stored("Z99", &index), "Z99");
    // The far corner keeps its row as a position and names its column.
    let text = stored("A1:A99", &index);
    assert!(text.contains(":{99|"), "{text}");
    assert_eq!(shown(&text, &index), "A1:A99");
}

#[test]
fn whole_lines_store_their_lines_and_read_back_as_typed() {
    let index = index_with(5, 3);
    let text = stored("SUM(A:B)+SUM(2:3)", &index);
    assert!(text.starts_with("SUM({*|"), "{text}");
    assert!(text.contains("|*}"), "{text}");
    assert_eq!(render(&parse_formula(&text).unwrap()), text);
    assert_eq!(shown(&text, &index), "SUM(A:B)+SUM(2:3)");
    // Past the used range a whole line stays a position.
    assert_eq!(stored("SUM(Z:Z)", &index), "SUM(Z:Z)");
}

#[test]
fn a_stored_reference_reparses_to_itself() {
    let index = index_with(5, 3);
    let text = stored("SUM(A1:B3)*C2", &index);
    assert_eq!(render(&parse_formula(&text).unwrap()), text);
}

/// The stored form holds the anchor of each axis beside the line it names, and
/// reads back as typed (`TRAME-370`).
#[test]
fn a_stored_reference_keeps_its_anchors() {
    let index = index_with(5, 3);
    for typed in [
        "$A$1",
        "$A1",
        "A$1",
        "SUM($A$1:B3)",
        "SUM(A$1:$B3)",
        "SUM($A:B)",
        "SUM(2:$3)",
        "$A$99",
        "SUM($A$1:A$99)",
    ] {
        let text = stored(typed, &index);
        assert_eq!(render(&parse_formula(&text).unwrap()), text, "{typed}");
        assert_eq!(shown(&text, &index), typed, "{text}");
    }
    let text = stored("$A1", &index);
    assert!(text.starts_with('{') && text.contains("|$"), "{text}");
}
