// ambre-xlsx/src/rules_tests.rs
// The quoted list and the alert style of a data validation.

use super::*;

/// A quoted list reads as its values, and writes back as the same text.
#[test]
fn a_list_formula_reads_and_writes_its_values() {
    let values = list_values("\"a, b,c\"").expect("a quoted list");
    assert_eq!(values, ["a", "b", "c"]);
    assert_eq!(list_formula(&values).as_deref(), Some("\"a,b,c\""));
    assert_eq!(list_values("$A$1:$A$3"), None, "a range is no list");
    assert_eq!(list_formula(&["a,b".to_owned()]), None);
}

/// A validation that shows no alert refuses nothing.
#[test]
fn a_silent_validation_reads_as_information() {
    assert_eq!(ErrorStyle::parse(None, Some("1")), ErrorStyle::Stop);
    assert_eq!(
        ErrorStyle::parse(Some("warning"), Some("1")),
        ErrorStyle::Warning
    );
    assert_eq!(
        ErrorStyle::parse(Some("stop"), None),
        ErrorStyle::Information
    );
    assert_eq!(
        ErrorStyle::parse(Some("stop"), Some("0")),
        ErrorStyle::Information
    );
}
