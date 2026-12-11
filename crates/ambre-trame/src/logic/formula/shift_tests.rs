use super::*;

/// `raw` shifted by `(dr, dc)`, as text.
fn shift(raw: &str, dr: Delta<Row>, dc: Delta<Col>) -> String {
    shift_formula(&CellText::<SourceForm>::new(raw.to_owned()), dr, dc).into_string()
}

#[test]
fn shifts_cell_and_range_down_right() {
    // Pasted 2 rows down, 1 column right.
    assert_eq!(
        shift("=A1", Delta::<Row>::new(2), Delta::<Col>::new(1)),
        "=B3"
    );
    assert_eq!(
        shift("=SUM(A1:B2)", Delta::<Row>::new(2), Delta::<Col>::new(1)),
        "=SUM(B3:C4)"
    );
}

#[test]
fn whole_lines_shift_along_their_own_axis() {
    assert_eq!(
        shift("=SUM(A:B)", Delta::<Row>::new(2), Delta::<Col>::new(1)),
        "=SUM(B:C)"
    );
    assert_eq!(
        shift("=SUM(2:3)", Delta::<Row>::new(2), Delta::<Col>::new(1)),
        "=SUM(4:5)"
    );
    assert_eq!(
        shift("=SUM(A:A)", Delta::<Row>::new(0), Delta::<Col>::new(-1)),
        "=SUM(#REF!)"
    );
}

#[test]
fn no_shift_is_verbatim() {
    assert_eq!(
        shift("=A1+B2", Delta::<Row>::new(0), Delta::<Col>::new(0)),
        "=A1+B2"
    );
}

#[test]
fn off_grid_reference_becomes_ref_error() {
    // A1 shifted up one row leaves the grid.
    assert_eq!(
        shift("=A1", Delta::<Row>::new(-1), Delta::<Col>::new(0)),
        "=#REF!"
    );
}

#[test]
fn keeps_operators_and_functions() {
    assert_eq!(
        shift(
            "=A1*2+SUM(C1:C3)",
            Delta::<Row>::new(1),
            Delta::<Col>::new(0)
        ),
        "=A2*2+SUM(C2:C4)"
    );
}

#[test]
fn ref_error_text_is_reparseable() {
    // The shifted text is written back to the CRDT and re-parsed by the
    // engine. If `#REF!` is not part of the grammar the pasted cell settles
    // on `#PARSE!(...)` instead of the `#REF!` the shift decided on.
    let shifted = shift("=A1+B1", Delta::<Row>::new(-1), Delta::<Col>::new(0));
    assert_eq!(shifted, "=#REF!+#REF!");
    let body = shifted.strip_prefix('=').unwrap();
    assert!(
        parse_formula(body).is_ok(),
        "the renderer must only emit text the parser accepts"
    );
}

#[test]
fn unparseable_left_verbatim() {
    assert_eq!(
        shift(
            "=this is not (a formula",
            Delta::<Row>::new(1),
            Delta::<Col>::new(1)
        ),
        "=this is not (a formula"
    );
}
