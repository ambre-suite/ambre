use super::*;
use crate::message::{PatternMarks, PatternRefusal};
use ambre_client_core::DocumentLocale;
use ambre_core::{Instant, SheetDateTime};

fn marks(tag: &str) -> PatternMarks {
    let locale = DocumentLocale::parse(tag).expect("a language");
    PatternMarks::of(&locale.forms())
}

/// `TRAME-436`: a pattern typed with the marks of the document is stored in
/// one form.
#[test]
fn a_pattern_typed_in_the_marks_of_the_document_is_stored_in_one_form() {
    for (tag, typed, stored) in [
        ("fr", "# ##0,00", "#,##0.00"),
        ("fr", "#\u{202f}##0,00", "#,##0.00"),
        ("fr", "0 000 000", "0,000,000"),
        // A point is no mark in French, so it keeps the sense of a keypad.
        ("fr", "0.00", "0.00"),
        // A phone number: its spaces open no group of three.
        ("fr", "00 00 00 00 00", "00 00 00 00 00"),
        ("fr", "0,0\" kg, net 0,5\"", "0.0\" kg, net 0,5\""),
        ("fr", "0\\ 000", "0\\ 000"),
        ("de", "#.##0,00;(#.##0,00)", "#,##0.00;(#,##0.00)"),
        ("de", "dd.mm.yyyy", "dd.mm.yyyy"),
        ("en", "#,##0.00", "#,##0.00"),
    ] {
        assert_eq!(marks(tag).stored(typed), stored, "{tag} {typed}");
    }
    assert_eq!(PatternMarks::default().stored("#,##0.00"), "#,##0.00");
}

/// `TRAME-436`: the field shows a stored pattern in the marks of the document,
/// and what it shows is stored as it was.
#[test]
fn a_stored_pattern_reads_in_the_marks_of_the_document_and_comes_back() {
    assert_eq!(marks("fr").shown("#,##0.00"), "#\u{202f}##0,00");
    assert_eq!(marks("de").shown("#,##0.00"), "#.##0,00");
    for tag in ["fr", "de", "en", "de-CH"] {
        let marks = marks(tag);
        for stored in [
            "#,##0.00",
            "0.0%",
            "0\" kg\"",
            "#,##0;(#,##0)",
            "\"No. \"0000",
            "0,0",
            "00 00 00 00 00",
            "dd.mm.yyyy",
            "hh:mm:ss.00",
        ] {
            assert_eq!(marks.stored(&marks.shown(stored)), stored, "{tag} {stored}");
        }
    }
    // The space of a file prints as it stands, so the field escapes it.
    assert_eq!(marks("fr").shown("0 000"), "0\\ 000");
    assert_eq!(marks("en").shown("0 000"), "0 000");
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

/// `TRAME-110`: a pattern's point and thousands comma print the marks of
/// the workbook's locale, and its month names its language.
#[test]
fn a_pattern_prints_the_marks_and_names_of_its_locale() {
    let fr = DocumentLocale::parse("fr").unwrap().forms();
    let de = DocumentLocale::parse("de").unwrap().forms();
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
