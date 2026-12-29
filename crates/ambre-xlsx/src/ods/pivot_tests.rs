use super::*;
use crate::pivot::tests::{book, by_region, counted, range};

#[test]
fn a_calc_file_holds_a_table_calc_works_out_again() {
    let mut pivot = by_region();
    // A filter alone stands over the table, in the cells Calc counts in.
    pivot.left_out = vec![(Pos::new(1), PivotLabel::Text("Milk".to_owned()))];
    pivot.shown = range("B4:C7");
    let workbook = book(pivot.clone());
    let mut report = Report::default();
    let tables = tables_xml(&workbook, &mut report);
    assert_eq!(counted(&report, Outcome::Carried), 1);
    assert!(tables.contains("target-range-address=\"$Table.B2:.C7\""));
    // The tables alone, as another program writes them back.
    let list = crate::ods::tree(tables.as_bytes()).expect("the tables");
    let mut sheets = workbook.sheets;
    sheets[1].pivots.clear();
    assert_eq!(
        read_pilots(list.children(), &mut sheets),
        ambre_core::Count::ZERO
    );
    pivot.origin = PivotOrigin::Elsewhere;
    assert_eq!(sheets[1].pivots, [pivot]);
}
