//! What a typed text says, in each language and in each form.

use super::*;

fn locale(tag: &str) -> DocumentLocale {
    DocumentLocale::parse(tag).unwrap()
}

/// `text` as a reader of `tag` types it in a document of `document`.
fn read(tag: &str, document: &str, text: &str) -> Option<Entry> {
    locale(tag).forms().read_entry(text, &locale(document))
}

fn ymd(tag: &str, text: &str) -> Option<(i64, u8, u8)> {
    let date = locale(tag).forms().typed_date(text)?;
    Some((date.year.get(), date.month.get(), date.day.get()))
}

/// The ISO form reads in every language, and the order of the
/// reader behind `/` and `-`. The point is a mark where the language writes it.
#[test]
fn a_date_in_digits_takes_the_order_of_the_reader() {
    let the_day = Some((2026, 1, 10));
    for tag in ["en", "en-GB", "fr", "fr-CA", "de", "es", "it", "pt", "nl"] {
        assert_eq!(ymd(tag, "2026-01-10"), the_day, "{tag}");
        assert_eq!(ymd(tag, "2026/1/10"), the_day, "{tag}");
    }
    let neutral = NumberForms::NEUTRAL.typed_date("2026-01-10");
    assert_eq!(neutral.map(|date| date.year.get()), Some(2026));
    for text in ["1/10/2026", "1-10-2026", " 01/10/2026 "] {
        assert_eq!(ymd("en", text), the_day, "{text}");
    }
    for text in ["10/01/2026", "10-1-2026"] {
        assert_eq!(ymd("fr", text), the_day, "{text}");
        assert_eq!(ymd("de", text), the_day, "{text}");
    }
    assert_eq!(ymd("de", "10.1.2026"), the_day);
    assert_eq!(ymd("fr", "10.01.2026"), None, "French writes no point");
    assert_eq!(ymd("en", "1.10.2026"), None);
    for text in [
        "10/01-2026",
        "13/13/2026",
        "1/2/3/2026",
        "10/1/026",
        "a/1/2026",
    ] {
        assert_eq!(ymd("fr", text), None, "{text}");
    }
}

/// A month name reads with a day and a year, whole or cut, in the
/// order its reader writes.
#[test]
fn a_date_in_words_takes_a_day_and_a_year() {
    let the_day = Some((2026, 1, 10));
    for text in [
        "January 10, 2026",
        "Jan 10, 2026",
        "10 January 2026",
        "10-Jan-2026",
        "10 jan. 2026",
        "2026 Jan 10",
    ] {
        assert_eq!(ymd("en", text), the_day, "{text}");
    }
    assert_eq!(ymd("fr", "10 janvier 2026"), the_day);
    assert_eq!(ymd("fr", "10 janv. 2026"), the_day);
    assert_eq!(ymd("de", "10. Januar 2026"), the_day);
    assert_eq!(ymd("es", "10 de enero de 2026"), the_day);
    assert_eq!(ymd("fr", "4 D\u{c9}CEMBRE 2026"), Some((2026, 12, 4)));
    // `jui` opens on two months, and `Jan 5` lacks its year.
    for text in [
        "4 jui 2026",
        "4 ja 2026",
        "janv. 5",
        "janvier 2026",
        "4 lundi 2026",
    ] {
        assert_eq!(ymd("fr", text), None, "{text}");
    }
    let neutral = NumberForms::NEUTRAL.typed_date("Jan 10, 2026");
    assert_eq!(neutral.map(|date| date.day.get()), Some(10));
}

/// A year of two digits counts behind one separator, from 1930 to
/// 2029.
#[test]
fn a_year_of_two_digits_reads_from_1930_to_2029() {
    for (text, year) in [
        ("10/01/00", 2000),
        ("10/01/29", 2029),
        ("10/01/30", 1930),
        ("10-01-99", 1999),
        ("10-janv-26", 2026),
        ("10 janv 26", 2026),
    ] {
        assert_eq!(ymd("fr", text).map(|date| date.0), Some(year), "{text}");
    }
    assert_eq!(ymd("en", "Jan 10, 26"), None, "two separators");
    assert_eq!(ymd("en", "1/10/6"), None);
}

/// A percentage is the fraction it stands for, with no binary
/// rounding, and keeps the places it was typed with.
#[test]
fn a_percentage_moves_its_point_as_text() {
    let percent = |tag: &str, text: &str| match read(tag, "en", text) {
        Some(Entry::Percent { value, places }) => Some((value, places.get())),
        _ => None,
    };
    for (tag, text, value, places) in [
        ("en", "12.5%", "0.125", 1),
        ("en", "12%", "0.12", 0),
        ("en", "0.07%", "0.0007", 2),
        ("en", "100%", "1", 0),
        ("en", "1,250%", "12.5", 0),
        ("en", "-5%", "-0.05", 0),
        ("en", "(5%)", "-0.05", 0),
        ("fr", "12,5 %", "0.125", 1),
        ("fr", "12,5\u{202f}%", "0.125", 1),
        ("en", "29%", "0.29", 0),
    ] {
        assert_eq!(
            percent(tag, text),
            Some((value.to_owned(), places)),
            "{text}"
        );
    }
    for text in ["%", "a%", "5%%", "1e2%", "--5%"] {
        assert_eq!(read("en", "en", text), None, "{text}");
    }
    for value in ["0.125", "-0.05", "1", "12.5", "0.0007", "0"] {
        let shown = locale("fr").forms().typed_percent(value).unwrap();
        let (back, _) = percent("fr", &shown).unwrap();
        assert_eq!(back, value, "{shown}");
    }
}

/// An amount reads with the sign of its currency on either side. A
/// sign of several currencies names the one of the document.
#[test]
fn an_amount_names_its_currency() {
    let amount = |document: &str, text: &str| match read("en", document, text) {
        Some(Entry::Amount {
            value,
            code,
            places,
        }) => Some((value, code.into_string(), places.get())),
        _ => None,
    };
    for (document, text, value, code, places) in [
        ("en", "$9.90", "9.90", "USD", 2),
        ("en-CA", "$9.90", "9.90", "CAD", 2),
        ("en", "9.90 \u{20ac}", "9.90", "EUR", 2),
        ("en", "\u{a3}1,234", "1234", "GBP", 0),
        ("en", "$9.5", "9.5", "USD", 2),
        ("en", "$0.125", "0.125", "USD", 3),
        ("en", "-$5", "-5", "USD", 0),
        ("en", "$-5", "-5", "USD", 0),
        ("en", "($5)", "-5", "USD", 0),
        ("fr-CH", "CHF 5", "5", "CHF", 0),
        ("en", "\u{20b9}5", "5", "INR", 0),
    ] {
        let expected = Some((value.to_owned(), code.to_owned(), places));
        assert_eq!(amount(document, text), expected, "{text}");
    }
    for text in ["$", "$a", "-$-5", "TOP 10", "CHF 5", "Q1", "$1e5", "$1,2"] {
        assert_eq!(read("en", "en", text), None, "{text}");
    }
    assert_eq!(read("es", "es-GT", "Q1"), None, "a quarter, and no money");
}

/// A number in brackets is negative.
#[test]
fn a_number_in_brackets_is_negative() {
    let number = |text: &str| Some(Entry::Number(text.to_owned()));
    assert_eq!(read("en", "en", "(5)"), number("-5"));
    assert_eq!(read("en", "en", "(1,234.50)"), number("-1234.50"));
    for text in ["(-5)", "(5", "5)", "(a5)", "(007)"] {
        assert_eq!(read("en", "en", text), None, "{text}");
    }
}

/// A time of day is the fraction of the day it stands at.
#[test]
fn a_time_is_a_fraction_of_the_day() {
    let time = |text: &str| Some(Entry::Time(text.to_owned()));
    assert_eq!(read("en", "en", "12:00"), time("0.5"));
    assert_eq!(read("en", "en", "18:00:00"), time("0.75"));
    assert_eq!(read("en", "en", "6:00 PM"), time("0.75"));
    assert_eq!(read("en", "en", "6:00am"), time("0.25"));
    assert_eq!(read("en", "en", "12:00 am"), time("0"));
    for text in [
        "24:00",
        "12:60",
        "12:5",
        "13:00 pm",
        "0:30 am",
        "1:02:03:04",
        "1:2",
    ] {
        assert_eq!(read("en", "en", text), None, "{text}");
    }
}

/// A code, a score and a date with no year stay texts.
#[test]
fn a_code_and_a_score_stay_texts() {
    for text in ["1-2", "3/4", "Jan 5", "a1", "", "3 apples", "1.2.3", "10:1"] {
        assert_eq!(read("en", "en", text), None, "{text}");
    }
    for text in ["007", "00", "1234567890123456", "1,234,567,890,123,456"] {
        assert_eq!(read("en", "en", text), Some(Entry::Code), "{text}");
    }
    for text in ["0", "0.5", "123456789012345", "1e20", "00.5"] {
        let read = read("en", "en", text);
        assert!(matches!(read, Some(Entry::Number(_))), "{text}");
    }
}
