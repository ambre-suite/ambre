use super::*;

#[test]
fn word_dates_read_and_write_back() {
    let instant = parse("2009-07-24T15:05:00Z").expect("reads");
    assert_eq!(instant.get(), 1_248_447_900_000);
    assert_eq!(format(instant), "2009-07-24T15:05:00Z");
    assert_eq!(parse("2009-07-24T17:05:00+02:00"), Some(instant));
    assert_eq!(parse("2009-07-24T15:05:00"), Some(instant));
    assert_eq!(
        parse("2009-07-24T15:05:00.250Z").map(Instant::get),
        Some(1_248_447_900_250)
    );
    assert_eq!(
        format(parse("2100-02-28T23:59:59Z").expect("reads")),
        "2100-02-28T23:59:59Z"
    );
}

#[test]
fn a_word_date_reads_its_utc_instant_or_floats() {
    let wall = parse("2016-05-09T16:13:00Z");
    assert_eq!(
        word_date(Some("2016-05-09T16:13:00Z"), None),
        wall.map(WordDate::Floating)
    );
    assert_eq!(
        word_date(Some("2016-05-09T16:13:00Z"), Some("2016-05-09T14:13:00Z")),
        Some(WordDate::Zoned {
            utc: parse("2016-05-09T14:13:00Z").expect("a date"),
            wall: wall.expect("a date"),
        })
    );
    assert_eq!(
        word_date(Some("2016-05-09T16:13:00+02:00"), None),
        Some(WordDate::Zoned {
            utc: parse("2016-05-09T14:13:00Z").expect("a date"),
            wall: wall.expect("a date"),
        })
    );
    assert_eq!(word_date(None, None), None);
}

#[test]
fn text_that_is_no_date_reads_as_none() {
    for text in [
        "",
        "yesterday",
        "1969-12-31T23:59:59Z",
        "2009-13-01T00:00:00Z",
        "2009-07-24T25:00:00Z",
        // `W306`: numbers past the width read as no date, in a debug
        // build as in a release one.
        "2009-07-24T15:05:00-9999999999999999:00",
        "2009-07-24T15:05:00+00:9999999999999999",
        "9223372036854775807-07-24T15:05:00Z",
        "-9223372036854775808-01-24T15:05:00Z",
    ] {
        assert_eq!(parse(text), None, "{text}");
    }
}
