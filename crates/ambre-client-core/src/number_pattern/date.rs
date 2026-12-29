//! The spreadsheet calendar: the date parts between the two serials a date
//! travels as.
//!
//! A sheet and a chart read a date as a number of days from 1899-12-30. A
//! whole-day count is an `Instant<SheetDay>`; a date with its time of day in
//! the fraction is an `Instant<SheetDateTime>`.
//!
//! The day stays here, apart from the year and the month of `ambre-core`: it
//! runs past either end of its month, as `DATE` reads it.

use ambre_core::{Bounded, Day, Instant, Months, SheetDateTime, SheetDay, TimeSpan};
use ambre_core::{Month, Year};

/// A day of a month, counted from 1 on the first.
///
/// It may run past either end of its month. [`DateParts::serial`] counts it
/// on from the first, so day 0 is the last day of the month before, as `DATE`
/// reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DayOfMonth(i64);

impl DayOfMonth {
    /// The day `day` of a month.
    pub const fn new(day: i64) -> Self {
        Self(day)
    }

    /// The day's number.
    pub const fn get(self) -> i64 {
        self.0
    }

    /// The last day of a month that holds `days` days.
    pub const fn last_of(days: TimeSpan<Day>) -> Self {
        Self(days.get())
    }
}

/// The year, the month and the day of a proleptic-Gregorian date, before the
/// day is checked against its month.
///
/// The month always runs from 1 to 12. The day may run past either end of
/// its month, and [`DateParts::serial`] counts it on from the first. So a
/// value need not name a valid date: the Prose `CivilDate` does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateParts {
    pub year: Year,
    pub month: Bounded<Month>,
    pub day: DayOfMonth,
}

impl DateParts {
    /// The first day a sheet names: 1 January of the year 1.
    const FIRST: Instant<SheetDay> = Instant::<SheetDay>::new(-693_593);
    /// The last day a sheet names: 31 December 9999, the bound of Excel.
    const LAST: Instant<SheetDay> = Instant::<SheetDay>::new(2_958_465);

    /// The date `at` falls on, or `None` outside the years 1 to 9999. A cell
    /// holds any number, and the arithmetic of a far one overflows
    ///.
    pub fn at(at: Instant<SheetDateTime>) -> Option<Self> {
        let day = at.day();
        (Self::FIRST <= day && day <= Self::LAST).then(|| Self::of_day(day))
    }

    /// The date a user typed. A day past the end of its month gives `None`:
    /// `31/02/2026` is no date, rather than the 3rd of March.
    pub fn of_typed(date: crate::TypedDate) -> Option<Self> {
        let parts = Self {
            year: date.year,
            month: date.month,
            day: DayOfMonth::new(i64::from(date.day.get())),
        };
        (Self::of_day(parts.serial()) == parts).then_some(parts)
    }

    /// The proleptic-Gregorian date of the day `day`. The inverse of
    /// [`DateParts::serial`], after Howard Hinnant's `civil_from_days`.
    pub const fn of_day(day: Instant<SheetDay>) -> Self {
        let z = day.get() - Instant::<SheetDay>::UNIX_EPOCH.get() + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = doy - (153 * mp + 2) / 5 + 1;
        let month = if mp < 10 { mp + 3 } else { mp - 9 };
        debug_assert!(matches!(month, 1..=12), "civil_from_days gives a month");
        Self {
            year: Year::new(if month <= 2 { y + 1 } else { y }),
            // The arithmetic keeps the month in 1 to 12; January stands in
            // for a value it never computes.
            month: match Bounded::<Month>::numbered(month) {
                Some(month) => month,
                None => Bounded::<Month>::JANUARY,
            },
            day: DayOfMonth(day),
        }
    }

    /// The date `months` months after January of `year`, on `day`. The count
    /// runs past either end of the year and carries into it, as `DATE` and
    /// `EDATE` read a month out of range. Twelve months after January 2024
    /// is January 2025.
    pub const fn of_months(year: Year, months: TimeSpan<Months>, day: DayOfMonth) -> Self {
        debug_assert!(
            matches!(months.get().rem_euclid(12) + 1, 1..=12),
            "a remainder of twelve gives a month"
        );
        Self {
            year: Year::new(year.get() + months.get().div_euclid(12)),
            // The remainder keeps the month in 1 to 12. A count of months
            // past either end of a year is a `TimeSpan<Months>`.
            month: match Bounded::<Month>::numbered(months.get().rem_euclid(12) + 1) {
                Some(month) => month,
                None => Bounded::<Month>::JANUARY,
            },
            day,
        }
    }

    /// The day this date names, after Howard Hinnant's `days_from_civil`.
    pub const fn serial(self) -> Instant<SheetDay> {
        let (year, month, day) = (self.year.get(), self.month.get() as i64, self.day.0);
        let yy = year - if month <= 2 { 1 } else { 0 };
        let era = if yy >= 0 { yy } else { yy - 399 } / 400;
        let yoe = yy - era * 400;
        let doy = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        let unix_days = era * 146_097 + doe - 719_468;
        Instant::new(unix_days + Instant::<SheetDay>::UNIX_EPOCH.get())
    }

    /// The first day of the month after this date's month.
    pub const fn next_month_start(self) -> Self {
        Self::of_months(
            self.year,
            TimeSpan::new(self.month.get() as i64),
            DayOfMonth(1),
        )
    }

    /// The last day of this date's month.
    pub fn last_day(self) -> DayOfMonth {
        let first = Self {
            day: DayOfMonth(1),
            ..self
        };
        DayOfMonth::last_of(first.next_month_start().serial() - first.serial())
    }

    /// The date `months` months away, on the same day. A month too short for
    /// that day gives its last one.
    pub fn plus_months(self, months: TimeSpan<Months>) -> Self {
        let from_january = TimeSpan::<Months>::new(i64::from(self.month.get()) - 1);
        let moved = Self::of_months(self.year, from_january.plus(months), self.day);
        Self {
            day: moved.day.min(moved.last_day()),
            ..moved
        }
    }
}

/// The unit tests of the calendar module.
#[cfg(test)]
#[path = "date_tests.rs"]
mod tests;
