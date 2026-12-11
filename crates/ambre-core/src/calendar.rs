//! The year and the month of a proleptic-Gregorian date.
//!
//! Prose draws a date field from them, and Trame counts a date serial with
//! them. One type each, so a year never stands for a month. The day stays in
//! each application. Prose bounds it to a month. Trame lets it run past
//! either end of its month, as `DATE` reads it.

use crate::bounded::{Bounded, Bounds, Refusal};

/// A proleptic-Gregorian year. Year 0 is 1 BC, and any year reads as one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Year(i64);

impl Year {
    /// The year `year`.
    #[must_use]
    pub const fn new(year: i64) -> Self {
        Self(year)
    }

    /// The year as a number, for a date count or the text a date prints.
    #[must_use]
    pub const fn get(self) -> i64 {
        self.0
    }
}

/// A month of the year, from 1 for January to 12 for December. No other
/// value builds a [`Bounded<Month>`], and a decode refuses one.
pub enum Month {}

impl Bounds for Month {
    type Repr = u8;
    const MIN: u8 = 1;
    const MAX: u8 = 12;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Month");
    const REFUSAL: Refusal = Refusal::new("a month lies in 1..=12, not ", "");
}

impl Bounded<Month> {
    /// The first month of the year.
    pub const JANUARY: Self = Self::MIN;

    /// The month numbered `month`, `None` outside 1 to 12. A date count
    /// reckons the month in an `i64`, and a `const fn` builds it through
    /// this door.
    #[must_use]
    pub const fn numbered(month: i64) -> Option<Self> {
        if matches!(month, 1..=12) {
            // The range check above keeps the cast exact.
            Some(Self::at(month as u8))
        } else {
            None
        }
    }
}

impl std::fmt::Display for Year {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "calendar_tests.rs"]
mod tests;
