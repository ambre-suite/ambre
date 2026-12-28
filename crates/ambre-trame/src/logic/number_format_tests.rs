use super::*;

#[test]
fn date_and_time_render_the_calendar() {
    // 46294 is 2026-09-29; .5 is noon.
    assert_eq!(
        format_date(
            Instant::<SheetDateTime>::new(46294.0),
            &NumberForms::NEUTRAL
        ),
        "2026-09-29"
    );
    assert_eq!(
        format_date(
            Instant::<SheetDateTime>::new(46294.75),
            &NumberForms::NEUTRAL
        ),
        "2026-09-29"
    );
    assert_eq!(
        format_time(Instant::<SheetDateTime>::new(46294.5)),
        "12:00:00"
    );
    assert_eq!(
        format_time(Instant::<SheetDateTime>::new(0.25 + 5.0 / 86_400.0)),
        "06:00:05"
    );
}

#[test]
fn custom_numeric_patterns() {
    let f = |value, pattern| format_custom(value, pattern, &NumberForms::NEUTRAL);
    assert_eq!(f(1234.5, "#,##0.00"), "1,234.50");
    assert_eq!(f(1234567.0, "#,##0"), "1,234,567");
    assert_eq!(f(0.5, "0.0%"), "50.0%");
    assert_eq!(f(1.23456, "0.00"), "1.23");
    assert_eq!(f(3.1, "0.###"), "3.1");
    assert_eq!(f(0.25, "#.00"), ".25");
    assert_eq!(f(7.0, "000"), "007");
    assert_eq!(
        f(123456.0, "0"),
        "123456",
        "the leftmost placeholder takes every digit"
    );
    assert_eq!(f(-42.0, "0"), "-42");
}

#[test]
fn custom_literals_and_interleaved_digits() {
    let f = |value, pattern| format_custom(value, pattern, &NumberForms::NEUTRAL);
    assert_eq!(f(5551234567.0, "(000) 000-0000"), "(555) 123-4567");
    assert_eq!(f(75001.0, "00000"), "75001");
    assert_eq!(f(42.0, "0 \"kg\""), "42 kg");
    assert_eq!(f(42.0, "\\$0"), "$42");
}

#[test]
fn custom_sections_choose_by_sign() {
    let f = |value, pattern| format_custom(value, pattern, &NumberForms::NEUTRAL);
    assert_eq!(f(-5.0, "0;(0)"), "(5)");
    assert_eq!(f(5.0, "0;(0)"), "5");
    assert_eq!(f(0.0, "0;(0);\"zero\""), "zero");
}

#[test]
fn custom_date_and_time_tokens() {
    let f = |value, pattern| format_custom(value, pattern, &NumberForms::NEUTRAL);
    let serial = 46294.0 + (14.0 * 3600.0 + 5.0 * 60.0 + 9.0) / 86_400.0;
    assert_eq!(f(serial, "dd/mm/yyyy"), "29/09/2026");
    assert_eq!(f(serial, "d mmm yy"), "29 Sep 26");
    assert_eq!(f(serial, "dddd d mmmm"), "Tuesday 29 September");
    assert_eq!(f(serial, "hh:mm:ss"), "14:05:09");
    assert_eq!(f(serial, "h:mm AM/PM"), "2:05 PM");
}

/// `TRAME-425`: a pattern closes its quotes and holds at most three parts. One of
/// them has a place for a digit, a date or a time.
#[test]
fn a_pattern_says_why_it_does_not_read() {
    for pattern in [
        "#,##0.00",
        "0;(0);\"none; at all\"",
        "0\\\"",
        "\"No. \"0000",
        "d mmm",
        "h:mm AM/PM",
        ";;0",
        "0 \"C:\\\"",
    ] {
        assert_eq!(check_pattern(pattern), Ok(()), "{pattern}");
    }
    for (pattern, why) in [
        ("0 \"kg", PatternRefusal::OpenQuote),
        ("0;0;0;0", PatternRefusal::TooManyParts),
        ("", PatternRefusal::NoPlace),
        ("kg", PatternRefusal::NoPlace),
        ("\"0\"", PatternRefusal::NoPlace),
        ("\\0", PatternRefusal::NoPlace),
    ] {
        assert_eq!(check_pattern(pattern), Err(why), "{pattern}");
    }
}

/// The literal part of a format is document content: the Debug form of
/// its token holds a length alone.
#[test]
fn a_literal_token_prints_its_length_alone() {
    let tokens = lex(r#"0 "salary""#);
    let printed = format!("{tokens:?}");
    assert!(!printed.contains("salary"), "{printed}");
    assert!(printed.contains("6 chars"), "{printed}");
}

/// A run of a date letter prints at one of four widths, and a run past
/// four prints as four.
#[test]
fn a_date_run_past_four_letters_prints_as_four() {
    let f = |value, pattern| format_custom(value, pattern, &NumberForms::NEUTRAL);
    let serial = 46294.0;
    assert_eq!(f(serial, "d|dd|ddd"), "29|29|Tue");
    assert_eq!(f(serial, "ddddd"), f(serial, "dddd"));
    assert_eq!(f(serial, "mmmmmm"), "September");
    assert_eq!(f(serial, "yyyyyy"), "2026");
}

/// `TRAME-110`: a pattern's point and thousands comma print the marks of
/// the workbook's locale, and its month names its language.
#[test]
fn a_pattern_prints_the_marks_and_names_of_its_locale() {
    let fr = ambre_client_core::DocumentLocale::parse("fr")
        .unwrap()
        .forms();
    let de = ambre_client_core::DocumentLocale::parse("de")
        .unwrap()
        .forms();
    assert_eq!(format_custom(1234.5, "#,##0.00", &fr), "1\u{202f}234,50");
    assert_eq!(format_custom(1234.5, "#,##0.00", &de), "1.234,50");
    assert_eq!(format_custom(0.25, "#.00", &de), ",25");
    assert_eq!(
        format_custom(46294.0, "d mmmm yyyy", &fr),
        "29 septembre 2026"
    );
    assert_eq!(format_custom(46294.0, "dddd", &de), "Dienstag");
    assert_eq!(
        format_date(Instant::<SheetDateTime>::new(46294.0), &fr),
        "29/09/2026"
    );
}
