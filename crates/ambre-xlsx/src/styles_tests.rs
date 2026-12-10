use super::*;

#[test]
fn a_family_code_reads_as_its_family_and_any_other_as_a_pattern() {
    let d = |n: u8| Bounded::<Decimals>::new(n).unwrap_or(Bounded::MIN);
    assert_eq!(number_format_of("0.00"), NumberFormat::Number(d(2)));
    assert_eq!(number_format_of("0%"), NumberFormat::Percent(d(0)));
    assert_eq!(
        number_format_of("0.000E+00"),
        NumberFormat::Scientific(d(3))
    );
    assert_eq!(number_format_of("@"), NumberFormat::Text);
    assert!(matches!(
        number_format_of("#,##0.00"),
        NumberFormat::Custom(_)
    ));
    for format in [
        NumberFormat::Number(d(3)),
        NumberFormat::Percent(d(1)),
        NumberFormat::Scientific(d(2)),
        NumberFormat::Date,
        NumberFormat::Time,
        NumberFormat::Text,
        NumberFormat::Fraction,
        NumberFormat::General,
    ] {
        assert_eq!(number_format_of(&code_of(&format).0), format);
    }
}

#[test]
fn a_date_pattern_is_a_calendar_date_and_a_duration_is_not() {
    let custom = |c: &str| {
        NumberFormat::Custom(
            Validated::<FormatCode>::parse(c.to_owned()).unwrap_or_else(|_| panic!("{c}")),
        )
    };
    assert!(is_calendar_date(&custom("d-mmm-yy")));
    assert!(!is_calendar_date(&custom("0.00 \"days\"")));
    assert!(!is_calendar_date(&custom("[Red]0.00")));
    assert!(!is_calendar_date(&custom("[h]:mm:ss")));
    assert!(!is_calendar_date(&NumberFormat::Time));
}

#[test]
fn a_tint_lightens_or_darkens_the_colour() {
    let blue = Rgb::from_bits(0x4472C4);
    assert_eq!(apply_tint(blue, 0.0), blue);
    let lighter = apply_tint(blue, 0.8).channels();
    let darker = apply_tint(blue, -0.5).channels();
    assert!(lighter.iter().zip(blue.channels()).all(|(l, b)| *l >= b));
    assert!(darker.iter().zip(blue.channels()).all(|(d, b)| *d <= b));
    assert_eq!(
        apply_tint(Rgb::from_bits(0x000000), 1.0),
        Rgb::from_bits(0xFFFFFF)
    );
}
