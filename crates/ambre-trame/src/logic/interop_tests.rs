use super::*;

/// `TRAME-IO-105`: each opening a desktop spreadsheet reads as a formula
/// takes an apostrophe, and a signed number as a format writes it does not.
#[test]
fn a_field_that_opens_a_formula_takes_an_apostrophe() {
    let inert = |field: &str| csv_inert(field.to_owned());
    for field in ["=1+1", "@SUM(1)", "\tx", "\rx", "+cmd|x!A0", "-A1", "-1+2"] {
        assert_eq!(inert(field), format!("'{field}"), "{field:?}");
    }
    for field in [
        "-5",
        "+1.5E+3",
        "-12.50 %",
        "-1,234.50",
        "-\u{20ac}3",
        "",
        "a=b",
    ] {
        assert_eq!(inert(field), field, "{field:?}");
    }
}
