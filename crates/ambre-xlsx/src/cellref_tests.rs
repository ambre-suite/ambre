use proptest::prelude::*;

use super::*;

#[test]
fn a1_names_the_first_cell_and_xfd_the_last_column() {
    assert_eq!(
        CellRef::parse("A1"),
        Some(CellRef {
            row: Pos::new(0),
            col: Pos::new(0)
        })
    );
    assert_eq!(col_from_letters("XFD"), Some(LAST_COL));
    assert_eq!(col_from_letters("XFE"), None);
    assert_eq!(CellRef::parse("A1048577"), None);
    assert_eq!(
        CellRef::parse("$B$3").map(|c| c.to_string()),
        Some("B3".to_owned())
    );
    assert_eq!(CellRef::parse("A0"), None);
    assert_eq!(CellRef::parse("1A"), None);
}

#[test]
fn a_range_normalizes_its_corners() {
    let range = CellRange::parse("C4:A1");
    assert_eq!(range.map(|r| r.to_string()), Some("A1:C4".to_owned()));
    assert_eq!(
        CellRange::parse("B2").map(|r| r.to_string()),
        Some("B2".to_owned())
    );
}

proptest! {
    #[test]
    fn a_cell_reads_back_its_own_text(row in 0u32..=1_048_575, col in 0u32..=16_383) {
        let cell = CellRef { row: Pos::new(row), col: Pos::new(col) };
        prop_assert_eq!(CellRef::parse(&cell.to_string()), Some(cell));
    }
}
