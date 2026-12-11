use super::*;

#[test]
fn fraction_format_keeps_the_sign_and_carries() {
    let fraction = CellStyle {
        format: CellFormat::Fraction,
        ..CellStyle::default()
    };
    let frac = |v: f64| format_number(v, &fraction, &NumberForms::NEUTRAL, "");
    // A value below 1 has a zero integer part, which cannot carry the sign.
    assert_eq!(frac(-0.5), "-8/16");
    assert_eq!(frac(0.5), "8/16");
    // Rounding to the nearest sixteenth must carry, not print "16/16".
    assert_eq!(frac(0.97), "1");
    assert_eq!(frac(-0.97), "-1");
    assert_eq!(frac(-1.5), "-1 8/16");
    assert_eq!(frac(2.0), "2");
}
