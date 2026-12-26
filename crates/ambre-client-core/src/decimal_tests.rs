use super::*;

fn fixed(value: f64, places: u32) -> String {
    Decimal::new(value).fixed(Delta::ZERO, Len::new(places))
}

/// A half goes away from zero, on the decimal and not on the
/// binary value.
#[test]
fn a_half_goes_away_from_zero() {
    assert_eq!(fixed(1234.5, 0), "1235");
    assert_eq!(fixed(-1234.5, 0), "-1235");
    assert_eq!(fixed(2.675, 2), "2.68");
    assert_eq!(fixed(1.1 * 1.15, 2), "1.27");
    assert_eq!(fixed(-0.004, 2), "0.00");
    assert_eq!(fixed(0.0, 0), "0");
}

/// A cut past the digits of a number pads it, and drops none.
#[test]
fn a_long_number_loses_no_digit() {
    assert_eq!(fixed(1e21, 1), "1000000000000000000000.0");
    assert_eq!(fixed(0.1, 20), "0.10000000000000000000");
    assert_eq!(fixed(9_007_199_254_740_991.0, 0), "9007199254740991");
    assert_eq!(fixed(f64::MAX, 0).len(), 309);
    assert_eq!(fixed(5e-324, 2), "0.00");
}

/// Away from a half, the text is the one the formatter writes.
#[test]
fn a_plain_number_keeps_its_text() {
    for step in 1..2_000_u32 {
        let value = f64::from(step) * std::f64::consts::SQRT_2 - 700.0;
        for places in 0..6_usize {
            let text = format!("{value:.places$}");
            let zero = text.bytes().all(|b| !(b'1'..=b'9').contains(&b));
            let text = if zero { text.replace('-', "") } else { text };
            assert_eq!(fixed(value, places as u32), text, "{value} at {places}");
        }
    }
}

/// An exponent form carries into its exponent.
#[test]
fn an_exponent_form_carries() {
    let form = |value, places| Decimal::new(value).scientific(Len::new(places));
    assert_eq!(form(9.96, 1), "1.0e1");
    assert_eq!(form(0.0, 2), "0.00e0");
    assert_eq!(form(-0.00125, 1), "-1.3e-3");
    assert_eq!(form(1.5, 20), "1.50000000000000000000e0");
}
