use crate::model::Value;
use crate::ods::read::cell::{PendingCell, duration_value};

#[test]
fn a_duration_reads_as_its_days() {
    assert_eq!(duration_value("PT12H00M00S"), Some(Value::Number(0.5)));
    assert_eq!(duration_value("PT36H"), Some(Value::Number(1.5)));
    assert_eq!(duration_value("P1DT6H"), Some(Value::Number(1.25)));
    assert_eq!(duration_value("-PT6H"), Some(Value::Number(-0.25)));
    assert_eq!(duration_value("12:00"), None);
}

#[test]
fn white_space_collapses_and_a_spaces_element_keeps_its_count() {
    let mut cell = PendingCell::default();
    cell.start_paragraph();
    cell.push_raw("  a  \n b ");
    cell.push_kept("  ");
    cell.push_raw("c ");
    cell.start_paragraph();
    cell.push_raw(" d");
    assert_eq!(cell.text, "a b   c\nd");
}
