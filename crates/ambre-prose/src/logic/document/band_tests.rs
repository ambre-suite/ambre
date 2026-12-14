use super::*;

/// 2026-03-05T12:00:00Z.
const MARCH_FIFTH: Instant<Authored> = Instant::<Authored>::new(1_772_712_000_000);

fn ymd(at: Instant<Authored>) -> (i64, u32, u32) {
    let date = civil_date(at);
    (
        date.year().get(),
        u32::from(date.month().get()),
        u32::from(date.day().get()),
    )
}

/// A month past twelve, or a day past 31, builds no date part.
#[test]
fn a_month_or_a_day_out_of_the_calendar_is_refused() {
    assert_eq!(Bounded::<Month>::numbered(0), None);
    assert_eq!(Bounded::<Month>::numbered(13), None);
    assert_eq!(
        Bounded::<Month>::numbered(12).map(Bounded::<Month>::get),
        Some(12)
    );
    assert_eq!(Bounded::<MonthDay>::new(0), None);
    assert_eq!(Bounded::<MonthDay>::new(32), None);
    assert_eq!(Bounded::<MonthDay>::new(31).map(Bounded::get), Some(31));
}

/// The stored marks are document bytes: each field keeps the pair it
/// has always written.
#[test]
fn each_field_stores_the_mark_it_always_stored() {
    let stored = [
        (HeaderField::PageNumber, ("f:pn", "")),
        (HeaderField::PageCount, ("f:pc", "")),
        (HeaderField::Title, ("f:ti", "")),
        (HeaderField::Date(DateFieldFormat::Short), ("f:dt", "short")),
        (HeaderField::Date(DateFieldFormat::Long), ("f:dt", "long")),
        (HeaderField::Date(DateFieldFormat::Iso), ("f:dt", "iso")),
    ];
    for (field, pair) in stored {
        let mark = FieldMark::of(field);
        assert_eq!((mark.key(), mark.value()), pair);
    }
}

#[test]
fn every_field_reads_back_from_the_mark_it_writes() {
    let fields = [
        HeaderField::PageNumber,
        HeaderField::PageCount,
        HeaderField::Title,
        HeaderField::Date(DateFieldFormat::Short),
        HeaderField::Date(DateFieldFormat::Long),
        HeaderField::Date(DateFieldFormat::Iso),
    ];
    for field in fields {
        let mark = FieldMark::of(field);
        assert_eq!(
            field_of(mark.key(), &LoroValue::from(mark.value())),
            Some(field)
        );
    }
    assert_eq!(field_of("b", &LoroValue::from("")), None);
}

fn tag(text: &str) -> Option<Validated<LangTag>> {
    Validated::parse(text).ok()
}

#[test]
fn a_stamp_reads_as_its_utc_calendar_date() {
    assert_eq!(ymd(Instant::<Authored>::new(0)), (1970, 1, 1));
    assert_eq!(ymd(MARCH_FIFTH), (2026, 3, 5));
    assert_eq!(ymd(Instant::<Authored>::new(86_399_999)), (1970, 1, 1));
    assert_eq!(
        ymd(Instant::<Authored>::new(951_782_400_000)),
        (2000, 2, 29)
    );
    assert_eq!(civil_date(MARCH_FIFTH).to_string(), "2026-03-05");
}

#[test]
fn the_date_follows_the_document_language() {
    assert_eq!(
        format_date(MARCH_FIFTH, DateFieldFormat::Long, tag("en").as_ref()),
        "March 5, 2026"
    );
    assert_eq!(
        format_date(MARCH_FIFTH, DateFieldFormat::Long, tag("fr-CA").as_ref()),
        "5 mars 2026"
    );
    assert_eq!(
        format_date(MARCH_FIFTH, DateFieldFormat::Long, tag("de").as_ref()),
        "5. M\u{e4}rz 2026"
    );
    assert_eq!(
        format_date(MARCH_FIFTH, DateFieldFormat::Short, tag("en-US").as_ref()),
        "3/5/2026"
    );
    assert_eq!(
        format_date(MARCH_FIFTH, DateFieldFormat::Short, tag("fr").as_ref()),
        "05/03/2026"
    );
    assert_eq!(
        format_date(MARCH_FIFTH, DateFieldFormat::Iso, tag("fr").as_ref()),
        "2026-03-05"
    );
}

#[test]
fn a_language_without_names_draws_the_calendar_form() {
    assert_eq!(
        format_date(MARCH_FIFTH, DateFieldFormat::Long, tag("ja").as_ref()),
        "2026-03-05"
    );
    assert_eq!(
        format_date(MARCH_FIFTH, DateFieldFormat::Short, None),
        "2026-03-05"
    );
}
