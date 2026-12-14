use super::*;

fn locale(text: &str) -> DocumentLocale {
    DocumentLocale::parse(text).unwrap()
}

fn day(d: u8) -> Bounded<MonthDay> {
    Bounded::new(d).unwrap()
}

fn month(m: i64) -> Bounded<Month> {
    Bounded::<Month>::numbered(m).unwrap()
}

/// `LOCALE-002`, `LOCALE-010`: a well-formed tag parses as written, and
/// any other text is refused, the empty one included.
#[test]
fn a_locale_is_a_well_formed_tag_or_refused() {
    assert_eq!(locale("fr-CA").as_str(), Some("fr-CA"));
    for text in ["", "fr_FR", "french!", "-", "en--us"] {
        assert_eq!(DocumentLocale::parse(text), Err(LocaleError), "{text:?}");
    }
    assert_eq!(
        DocumentLocale::from_register(Some("fr_FR")),
        DocumentLocale::NONE
    );
    assert_eq!(DocumentLocale::from_register(None), DocumentLocale::NONE);
    assert_eq!(DocumentLocale::from_register(Some("de")), locale("de"));
}

/// A region CLDR prints on Letter takes Letter, and any
/// other tag, a bare language or no language takes A4.
#[test]
fn a_letter_region_prints_on_letter_and_any_other_on_a4() {
    for tag in ["en-US", "fr-CA", "es-MX", "en-PH"] {
        assert!(locale(tag).uses_letter_paper(), "{tag}");
    }
    for tag in ["en", "en-GB", "fr-FR", "de", "zh-Hant-TW", "es-419"] {
        assert!(!locale(tag).uses_letter_paper(), "{tag}");
    }
    assert!(!DocumentLocale::NONE.uses_letter_paper());
}

/// A region CLDR measures in US units reads inches, and any other tag, a
/// bare language or no language reads the metric system.
#[test]
fn a_us_measure_region_reads_inches_and_any_other_the_metric_system() {
    for tag in ["en-US", "my-MM", "en-LR"] {
        assert_eq!(
            locale(tag).measure_system(),
            MeasureSystem::UsCustomary,
            "{tag}"
        );
    }
    for tag in ["en", "en-GB", "fr-CA", "es-MX", "fr-FR", "zh-Hant-TW"] {
        assert_eq!(locale(tag).measure_system(), MeasureSystem::Metric, "{tag}");
    }
    assert_eq!(DocumentLocale::NONE.measure_system(), MeasureSystem::Metric);
}

/// `LOCALE-011`, `LOCALE-013`: the request wins, then the document, then
/// none, carried as none.
#[test]
fn resolution_takes_the_request_then_the_document_then_none() {
    let (fr, en) = (locale("fr"), locale("en"));
    assert_eq!(resolve(Some(&en), &fr), en);
    assert_eq!(resolve(None, &fr), fr);
    assert_eq!(resolve(Some(&DocumentLocale::NONE), &fr), fr);
    assert_eq!(resolve(None, &DocumentLocale::NONE), DocumentLocale::NONE);
    assert!(resolve(None, &DocumentLocale::NONE).forms().is_neutral());
}

/// `LOCALE-015`, `LOCALE-016`: three conventions, and a reader who picked
/// none sees the document's locale and types in their own.
#[test]
fn each_convention_picks_the_locale_of_each_half() {
    let (doc, own) = (locale("en"), locale("fr"));
    let reader = |convention| ReaderLocale {
        own: own.clone(),
        convention,
    };
    let halves = |convention| {
        let r = reader(convention);
        (r.shown(&doc).clone(), r.typed(&doc).clone())
    };
    assert_eq!(
        halves(NumberConvention::Document),
        (doc.clone(), doc.clone())
    );
    assert_eq!(
        halves(NumberConvention::TypeMine),
        (doc.clone(), own.clone())
    );
    assert_eq!(
        halves(NumberConvention::AllMine),
        (own.clone(), own.clone())
    );
    assert_eq!(
        ReaderLocale::default().convention,
        NumberConvention::TypeMine
    );
    assert_eq!(
        halves(ReaderLocale::default().convention),
        halves(NumberConvention::TypeMine)
    );
}

/// `LOCALE-021`: only a reader shown another locale than the document's
/// is told so.
#[test]
fn a_reader_shown_another_locale_is_told() {
    let doc = locale("en");
    let reader = |own: &str, convention| ReaderLocale {
        own: locale(own),
        convention,
    };
    assert!(reader("fr", NumberConvention::AllMine).shows_another(&doc));
    assert!(!reader("en", NumberConvention::AllMine).shows_another(&doc));
    assert!(!reader("fr", NumberConvention::TypeMine).shows_another(&doc));
    assert!(!reader("fr", NumberConvention::Document).shows_another(&doc));
}

#[test]
fn each_locale_writes_its_own_separators() {
    let shown = |tag: &str| {
        locale(tag)
            .forms()
            .localize("-1234567.5", Grouping::Grouped)
    };
    assert_eq!(shown("en"), "-1,234,567.5");
    assert_eq!(shown("fr"), "-1\u{202f}234\u{202f}567,5");
    assert_eq!(shown("de"), "-1.234.567,5");
    assert_eq!(shown("de-CH"), "-1'234'567.5");
    // Spanish groups no whole of four digits (CLDR's minimum grouping).
    assert_eq!(
        locale("es").forms().localize("1234.5", Grouping::Grouped),
        "1234,5"
    );
    assert_eq!(
        locale("es").forms().localize("12345.5", Grouping::Grouped),
        "12.345,5"
    );
    // A region the table lacks takes its language's forms.
    assert_eq!(shown("fr-BE"), shown("fr"));
    assert_eq!(shown("sw"), "-1234567.5");
    assert_eq!(
        DocumentLocale::NONE
            .forms()
            .localize("-1234567.5", Grouping::Grouped),
        "-1234567.5"
    );
    assert_eq!(
        locale("fr").forms().localize("3.5", Grouping::Ungrouped),
        "3,5"
    );
    assert_eq!(
        locale("fr").forms().localize("1.5e10", Grouping::Grouped),
        "1,5e10"
    );
    assert_eq!(
        locale("fr").forms().localize("#DIV/0!", Grouping::Grouped),
        "#DIV/0!"
    );
}

/// `LOCALE-014`: a number typed in a locale's forms becomes
/// the canonical text, and a text that is no number there stays none.
#[test]
fn a_typed_number_reads_back_canonical() {
    let fr = locale("fr").forms();
    assert_eq!(fr.canonical("3,5").as_deref(), Some("3.5"));
    assert_eq!(fr.canonical("1 234,5").as_deref(), Some("1234.5"));
    assert_eq!(fr.canonical("-1\u{202f}234").as_deref(), Some("-1234"));
    assert_eq!(fr.canonical("3.5").as_deref(), Some("3.5"));
    assert_eq!(fr.canonical("12 34"), None);
    let en = locale("en").forms();
    assert_eq!(en.canonical("1,234.5").as_deref(), Some("1234.5"));
    assert_eq!(en.canonical("3,5"), None);
    let de = locale("de").forms();
    assert_eq!(de.canonical("1.234,5").as_deref(), Some("1234.5"));
    assert_eq!(de.canonical("2,5e3").as_deref(), Some("2.5e3"));
    assert_eq!(de.canonical("abc"), None);
    let swiss = locale("de-CH").forms();
    assert_eq!(swiss.canonical("1'234.5").as_deref(), Some("1234.5"));
    assert_eq!(swiss.canonical("1\u{2019}234.5").as_deref(), Some("1234.5"));
    assert_eq!(NumberForms::NEUTRAL.canonical("3,5"), None);
    assert_eq!(
        NumberForms::NEUTRAL.canonical(" 42 ").as_deref(),
        Some("42")
    );
}

#[test]
fn a_localized_number_reads_back_as_the_canonical_one() {
    for tag in [
        "en", "en-GB", "fr", "fr-CA", "fr-CH", "de", "de-AT", "de-CH", "es", "it", "it-CH", "pt",
        "nl",
    ] {
        let forms = locale(tag).forms();
        for canonical in ["0", "3.5", "-1234567.25", "1000", "12.0001"] {
            for grouping in [Grouping::Grouped, Grouping::Ungrouped] {
                let shown = forms.localize(canonical, grouping);
                assert_eq!(
                    forms.canonical(&shown).as_deref(),
                    Some(canonical),
                    "{tag} {shown:?}"
                );
            }
        }
    }
}

#[test]
fn the_currency_follows_the_region_of_the_locale_and_else_is_the_euro() {
    assert_eq!(locale("en-US").currency_symbol(), "$");
    assert_eq!(locale("en-GB").currency_symbol(), "\u{a3}");
    assert_eq!(locale("fr-CH").currency_symbol(), "CHF");
    assert_eq!(locale("de-AT").currency_symbol(), EURO);
    assert_eq!(locale("fr-CA").currency_symbol(), "$");
    // A language alone names no region, so no currency.
    assert_eq!(locale("en").currency_symbol(), EURO);
    assert_eq!(locale("fr").currency_symbol(), EURO);
    assert_eq!(DocumentLocale::NONE.currency_symbol(), EURO);
}

#[test]
fn a_currency_sits_where_its_locale_puts_it() {
    let money = |tag: &str, amount: &str| {
        let forms = locale(tag).forms();
        forms.currency(&forms.localize(amount, Grouping::Grouped), "\u{20ac}")
    };
    assert_eq!(money("fr", "1234.50"), "1\u{202f}234,50\u{a0}\u{20ac}");
    assert_eq!(money("en", "-1234.50"), "-\u{20ac}1,234.50");
    assert_eq!(money("nl", "1234.50"), "\u{20ac}\u{a0}1.234,50");
    assert_eq!(money("nl", "-1234.50"), "\u{20ac}\u{a0}-1.234,50");
    assert_eq!(money("de-CH", "-1234.50"), "\u{20ac}-1'234.50");
    assert_eq!(money("pt", "1234.50"), "\u{20ac}\u{a0}1.234,50");
    assert_eq!(
        NumberForms::NEUTRAL.currency("1234.50", "\u{20ac}"),
        "1234.50 \u{20ac}"
    );
}

#[test]
fn each_locale_orders_a_date() {
    let date = |tag: &str| {
        locale(tag)
            .forms()
            .numeric_date(Year::new(2026), month(9), day(5))
    };
    assert_eq!(date("en"), "9/5/2026");
    assert_eq!(date("en-GB"), "05/09/2026");
    assert_eq!(date("fr"), "05/09/2026");
    assert_eq!(date("de"), "05.09.2026");
    assert_eq!(date("fr-CA"), "2026-09-05");
    assert_eq!(date("fr-CH"), "05.09.2026");
    assert_eq!(date("es"), "5/9/2026");
    assert_eq!(date("nl"), "05-09-2026");
    assert_eq!(date("sw"), "2026-09-05");
    let long = |tag: &str| {
        locale(tag)
            .forms()
            .long_date(Year::new(2026), month(3), day(4))
    };
    assert_eq!(long("en"), "March 4, 2026");
    assert_eq!(long("fr"), "4 mars 2026");
    assert_eq!(long("de"), "4. M\u{e4}rz 2026");
    assert_eq!(long("es"), "4 de marzo de 2026");
    assert_eq!(long("pt"), "4 de mar\u{e7}o de 2026");
    assert_eq!(long("sw"), "2026-03-04");
}

/// `LOCALE-022`: a typed date whose day and month could swap says so.
#[test]
fn a_typed_date_whose_parts_could_swap_is_flagged() {
    let fr = locale("fr").forms();
    let swappable = fr.typed_date("03/04/2026").unwrap();
    assert_eq!(swappable.month, month(4));
    assert_eq!(swappable.day, day(3));
    assert_eq!(swappable.ambiguity, DateAmbiguity::Swappable);
    assert_eq!(
        fr.typed_date("13/04/2026").unwrap().ambiguity,
        DateAmbiguity::Plain
    );
    let en = locale("en").forms();
    assert_eq!(en.typed_date("3/4/2026").unwrap().month, month(3));
    assert_eq!(en.typed_date("13/4/2026"), None);
    assert_eq!(
        NumberForms::NEUTRAL
            .typed_date("2026-03-04")
            .unwrap()
            .ambiguity,
        DateAmbiguity::Plain
    );
    assert_eq!(fr.typed_date("3,5"), None);
    // A cut year, a mixed mark and a decimal number are no date.
    assert_eq!(fr.typed_date("03/04/26"), None);
    assert_eq!(fr.typed_date("03/04.2026"), None);
    assert_eq!(locale("de").forms().typed_date("1.5"), None);
}

#[test]
fn names_follow_the_language() {
    let names = locale("fr").forms().names().unwrap();
    assert_eq!(names.month(month(8)), "ao\u{fb}t");
    assert_eq!(names.weekday(Instant::<SheetDay>::new(1)), "dimanche");
    assert!(NumberForms::NEUTRAL.names().is_none());
}

/// The register travels as its bare tag, and a malformed one is refused
/// at the decode.
#[test]
fn the_locale_travels_as_its_tag() {
    assert_eq!(serde_json::to_string(&locale("fr")).unwrap(), "\"fr\"");
    assert_eq!(
        serde_json::to_string(&DocumentLocale::NONE).unwrap(),
        "null"
    );
    assert!(serde_json::from_str::<DocumentLocale>("\"fr_FR\"").is_err());
}
