// ambre-xlsx/src/conditional_tests.rs
// The string literals and the implied formulas of a conditional format.

use super::*;

/// A text leaves in quotes and reads back the same, quotes and all.
#[test]
fn a_quoted_text_reads_back_the_same() {
    for text in ["plain", "say \"hi\"", ""] {
        assert_eq!(unquoted(&quoted(text)).as_deref(), Some(text));
    }
    assert_eq!(unquoted("A1"), None, "a reference is no literal");
    assert_eq!(unquoted("\"a\"&\"b\""), None, "two literals are no literal");
}

/// Each text or blank test names the cell it is written for; a comparison
/// carries its own formulas.
#[test]
fn a_text_test_implies_its_formula() {
    let at = CellRef::parse("B2").expect("a cell");
    assert_eq!(
        Condition::Contains("x".into())
            .implied_formula(at)
            .as_deref(),
        Some("NOT(ISERROR(SEARCH(\"x\",B2)))")
    );
    assert_eq!(
        Condition::BeginsWith("ab".into())
            .implied_formula(at)
            .as_deref(),
        Some("LEFT(B2,LEN(\"ab\"))=\"ab\"")
    );
    assert_eq!(
        Condition::Error.implied_formula(at).as_deref(),
        Some("ISERROR(B2)")
    );
    assert_eq!(
        Condition::Expression("B2>1".into()).implied_formula(at),
        None
    );
}
