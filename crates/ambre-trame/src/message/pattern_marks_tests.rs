use super::*;
use ambre_client_core::DocumentLocale;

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
