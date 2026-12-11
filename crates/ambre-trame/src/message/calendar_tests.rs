use super::*;

const fn date(year: i64, month: i64, day: i64) -> DateParts {
    DateParts::of_months(Year::new(year), TimeSpan::new(month - 1), DayOfMonth(day))
}

#[test]
fn the_epoch_and_a_known_day_read_their_serials() {
    assert_eq!(date(1899, 12, 30).serial(), Instant::<SheetDay>::new(0));
    assert_eq!(date(1970, 1, 1).serial(), Instant::<SheetDay>::new(25_569));
    assert_eq!(date(2026, 9, 29).serial(), Instant::<SheetDay>::new(46_294));
}

#[test]
fn a_serial_reads_back_the_date_it_came_from() {
    for days in -800_000..800_000 {
        let serial = Instant::<SheetDay>::new(days);
        assert_eq!(DateParts::of_day(serial).serial(), serial, "{days}");
    }
}

#[test]
fn the_next_month_of_december_opens_the_next_year() {
    assert_eq!(date(2024, 12, 31).next_month_start(), date(2025, 1, 1));
    assert_eq!(date(2024, 2, 10).next_month_start(), date(2024, 3, 1));
}

/// A month is numbered 1 to 12, and a count of months past either end
/// of a year carries into the year.
#[test]
fn a_month_runs_from_one_to_twelve_and_a_count_carries_into_the_year() {
    for refused in [0, 13, -1] {
        assert_eq!(Bounded::<Month>::numbered(refused), None, "{refused}");
    }
    assert_eq!(
        Bounded::<Month>::numbered(12).map(Bounded::<Month>::get),
        Some(12)
    );
    let carried = DateParts::of_months(
        Year::new(2024),
        TimeSpan::<Months>::new(12),
        DayOfMonth::new(5),
    );
    assert_eq!((carried.year.get(), carried.month.get()), (2025, 1));
    let back = DateParts::of_months(
        Year::new(2024),
        TimeSpan::<Months>::new(-1),
        DayOfMonth::new(5),
    );
    assert_eq!((back.year.get(), back.month.get()), (2023, 12));
    assert_eq!(
        date(2024, 3, 1).serial() - date(2024, 2, 1).serial(),
        TimeSpan::<Day>::new(29)
    );
}
