//! The unit tests of the turn of a formula.

use super::*;

/// `raw`, copied at `from` and landing on `to` once turned.
fn turn(raw: &str, from: (u32, u32), to: (u32, u32)) -> String {
    let at = |(row, col)| CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(col));
    turn_formula(
        &CellText::<SourceForm>::new(raw.to_owned()),
        at(from),
        at(to),
    )
    .into_string()
}

/// `TRAME-UI-393`: a relative reference keeps its distance with the axes
/// exchanged, so a total under a column reads the row on its left.
#[test]
fn a_relative_reference_turns_with_its_block() {
    // A4 lands on D6: the total of A1:A3 becomes the total of A6:C6.
    assert_eq!(turn("=SUM(A1:A3)", (3, 0), (5, 3)), "=SUM(A6:C6)");
    assert_eq!(turn("=A1*2", (0, 1), (1, 0)), "=A1*2");
    assert_eq!(turn("=Sheet2!B1", (0, 0), (4, 4)), "=Sheet2!E6");
}

/// `TRAME-UI-393`: a reference anchored on both axes stays, and one anchored
/// on one axis keeps its mark on the other.
#[test]
fn an_anchored_reference_stays() {
    assert_eq!(turn("=$C$9", (0, 0), (4, 4)), "=$C$9");
    assert_eq!(turn("=SUM($A:$B)", (0, 3), (4, 4)), "=SUM($A:$B)");
    assert_eq!(turn("=$A1", (0, 1), (4, 4)), "=E$1");
}

/// `TRAME-UI-393`: whole columns become whole rows, and a reference that
/// leaves the grid reads `#REF!`.
#[test]
fn whole_columns_become_whole_rows() {
    assert_eq!(turn("=SUM(A:B)", (0, 3), (8, 0)), "=SUM(6:7)");
    assert_eq!(turn("=A1", (3, 0), (0, 0)), "=#REF!");
}
