//! What a typed or pasted text says: a number, a percentage, an amount, a date
//! or a time (`ambre-spec-trame-number-formats.md` section 4).
//!
//! One reader serves a cell, a paste and a file, so a text means one thing
//! whatever way it came in. A text it does not know is `None`, and stays a text.

use super::forms::{NO_BREAK_SPACES, Parts, split_canonical};
use super::{
    Bounded, CalendarNames, CurrencyCode, DateAmbiguity, DateOrder, DocumentLocale, LongPart,
    Month, MonthDay, NumberForms, TypedDate, Validated, Year, currency,
};
use crate::decimal::DecimalPlace;
use ambre_core::StepDirection;
use ambre_core::index::Len;

/// The digits a whole number may take before an `f64` drops one.
const EXACT_DIGITS: usize = 15;
/// The places an amount with a fraction shows.
const CENTS: usize = 2;
/// The fewest letters that name a month.
const MONTH_LETTERS: usize = 3;
const SECONDS_OF_A_DAY: f64 = 86_400.0;

/// What a text says, its value as the canonical text a cell stores.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    /// A number.
    Number(String),
    /// A run of digits a number would cut: `007`, or a whole of sixteen digits.
    /// It is a code, so it stays a text.
    Code,
    /// A percentage, as the fraction it stands for.
    Percent {
        /// `0.125` for `12.5%`.
        value: String,
        /// The places it was written with.
        places: Len<DecimalPlace>,
    },
    /// An amount of a currency.
    Amount {
        /// `9.9` for `$9.90`.
        value: String,
        /// The currency its sign names.
        code: Validated<CurrencyCode>,
        /// None for a whole amount, two at least for another.
        places: Len<DecimalPlace>,
    },
    /// A calendar date.
    Date(TypedDate),
    /// A time of day, as the fraction of the day.
    Time(String),
}

impl NumberForms {
    /// What `typed` says in these forms. A sign shared by several currencies
    /// names the one of `document` when it has that sign. `None` for a text.
    #[must_use]
    pub fn read_entry(&self, typed: &str, document: &DocumentLocale) -> Option<Entry> {
        let typed = typed.trim_matches(is_space);
        // Most texts are words, and leave here.
        if !typed.contains(|c: char| c.is_ascii_digit()) {
            return None;
        }
        if let Some(number) = self.canonical(typed) {
            return Some(if drops_digits(&number) {
                Entry::Code
            } else {
                Entry::Number(number)
            });
        }
        self.signed(typed, document)
            .or_else(|| self.typed_date(typed).map(Entry::Date))
            .or_else(|| time_of_day(typed).map(Entry::Time))
    }

    /// A percentage, an amount, or a number in brackets.
    fn signed(&self, typed: &str, document: &DocumentLocale) -> Option<Entry> {
        let bracketed = typed
            .strip_prefix('(')
            .and_then(|rest| rest.strip_suffix(')'))
            .map(|inner| inner.trim_matches(is_space));
        let (sign, inner) = match bracketed {
            Some(inner) => ("-", inner),
            None => take_sign(typed),
        };
        if let Some(rest) = inner.strip_suffix('%') {
            let value = self.unsigned(rest)?;
            let places = places_of(&value);
            return Some(Entry::Percent {
                value: format!("{sign}{}", moved_two(&value, StepDirection::Backward)?),
                places: Len::<DecimalPlace>::of(places),
            });
        }
        if let Some((code, rest)) = currency::take_currency(inner, document) {
            // `$-5` and `-$5` are one amount. A second sign is no number.
            let (sign, rest) = match (sign, take_sign(rest)) {
                ("", taken) => taken,
                (sign, ("", rest)) => (sign, rest),
                _ => return None,
            };
            let value = self.unsigned(rest)?;
            let places = match places_of(&value) {
                0 => 0,
                places => places.max(CENTS),
            };
            return Some(Entry::Amount {
                value: format!("{sign}{value}"),
                code,
                places: Len::<DecimalPlace>::of(places),
            });
        }
        bracketed?;
        let value = self.unsigned(inner)?;
        (!drops_digits(&value)).then(|| Entry::Number(format!("-{value}")))
    }

    /// The canonical text of a number with no sign and no exponent.
    fn unsigned(&self, typed: &str) -> Option<String> {
        let typed = typed.trim_matches(is_space);
        let plain = !typed.starts_with(['-', '+']) && !typed.contains(['e', 'E']);
        plain.then(|| self.canonical(typed)).flatten()
    }

    /// The date `typed` spells in these forms, `None` when it is no date.
    ///
    /// * A date in digits takes three parts and one mark, `/` or `-`. The point
    ///   is a mark only where the language writes its dates so. Its parts come
    ///   in the order of the forms, or the year first when it has four digits.
    /// * A date in words takes a month name, a day and a year.
    ///
    /// A year of two digits counts behind one separator.
    #[must_use]
    pub fn typed_date(&self, typed: &str) -> Option<TypedDate> {
        let typed = typed.trim_matches(is_space);
        self.date_in_digits(typed)
            .or_else(|| self.date_in_words(typed))
    }

    fn date_in_digits(&self, typed: &str) -> Option<TypedDate> {
        let mark = typed.chars().find(|c| !c.is_ascii_digit())?;
        if !matches!(mark, '/' | '-') && !(mark == '.' && self.date_mark() == '.') {
            return None;
        }
        let parts: Vec<&str> = typed.split(mark).collect();
        let [a, b, c] = parts.as_slice() else {
            return None;
        };
        let order = if a.len() == 4 {
            DateOrder::YearMonthDay
        } else {
            self.date_order()
        };
        let (year, month, day) = match order {
            DateOrder::YearMonthDay => (a, b, c),
            DateOrder::DayMonthYear => (c, b, a),
            DateOrder::MonthDayYear => (c, a, b),
        };
        let month = Bounded::<Month>::numbered(i64::from(short_number(month)?))?;
        let day = Bounded::<MonthDay>::new(short_number(day)?)?;
        // A day and a month that both read as a month could be swapped by a
        // reader of the other order (`LOCALE-022`).
        let ambiguity = if order != DateOrder::YearMonthDay && day.get() <= 12 {
            DateAmbiguity::Swappable
        } else {
            DateAmbiguity::Plain
        };
        Some(TypedDate {
            year: year_of(year, YearDigits::TwoOrFour)?,
            month,
            day,
            ambiguity,
        })
    }

    fn date_in_words(&self, typed: &str) -> Option<TypedDate> {
        let mut parts: Vec<&str> = Vec::new();
        let mut marks: Vec<&str> = Vec::new();
        let mut rest = typed;
        // Cut into words and the runs of separators between them.
        while !rest.is_empty() {
            let end = rest.find(is_date_separator).unwrap_or(rest.len());
            let (word, tail) = rest.split_at_checked(end)?;
            let next = tail.find(|c| !is_date_separator(c)).unwrap_or(tail.len());
            let (mark, tail) = tail.split_at_checked(next)?;
            // The `de` of `4 de marzo de 2026` joins the separators.
            if self.is_date_filler(word) {
                marks.pop();
            } else {
                parts.push(word);
            }
            marks.push(mark);
            rest = tail;
        }
        let ([a, b, c], [first, second, _]) = (parts.as_slice(), marks.as_slice()) else {
            return None;
        };
        let names = self.names().or_else(NumberForms::english_names)?;
        let (year, month, day) = match (month_named(names, a), month_named(names, b)) {
            (Some(month), None) => (c, month, b),
            (None, Some(month)) if a.len() == 4 => (a, month, c),
            (None, Some(month)) => (c, month, a),
            _ => return None,
        };
        let digits = if first == second {
            YearDigits::TwoOrFour
        } else {
            YearDigits::Four
        };
        // German writes the day as an ordinal: `4. März 2026`.
        let day = day.strip_suffix('.').unwrap_or(day);
        Some(TypedDate {
            year: year_of(year, digits)?,
            month,
            day: Bounded::<MonthDay>::new(short_number(day)?)?,
            ambiguity: DateAmbiguity::Plain,
        })
    }

    /// Whether `word` only joins the parts of a date in these forms.
    fn is_date_filler(&self, word: &str) -> bool {
        let long = self.0.map_or(&[][..], |data| data.long);
        long.iter().any(|part| {
            matches!(part, LongPart::Text(text)
                if text.chars().all(char::is_alphabetic) && text.eq_ignore_ascii_case(word))
        })
    }

    /// `canonical`, a stored fraction, as the percentage a reader types.
    /// `None` for a text that is no plain number.
    #[must_use]
    pub fn typed_percent(&self, canonical: &str) -> Option<String> {
        let (sign, value) = take_sign(canonical);
        let shown = moved_two(value, StepDirection::Forward)?;
        let shown = self.localize(&format!("{sign}{shown}"), super::Grouping::Ungrouped);
        Some(format!("{shown}%"))
    }
}

/// How many digits the year of a date may take.
#[derive(Clone, Copy, PartialEq, Eq)]
enum YearDigits {
    Four,
    TwoOrFour,
}

/// The year `text` spells. Two digits count from 1930 to 2029, as a reader of
/// Excel expects.
fn year_of(text: &str, digits: YearDigits) -> Option<Year> {
    let year: i64 = all_digits(text).then(|| text.parse().ok()).flatten()?;
    match (text.len(), digits) {
        (4, _) => Some(Year::new(year)),
        (2, YearDigits::TwoOrFour) if year < 30 => Some(Year::new(2000 + year)),
        (2, YearDigits::TwoOrFour) => Some(Year::new(1900 + year)),
        _ => None,
    }
}

/// The month `word` names: whole, or its first letters when no other month
/// opens on them. A point may end a cut name.
fn month_named(names: &CalendarNames, word: &str) -> Option<Bounded<Month>> {
    let word = word.strip_suffix('.').unwrap_or(word).to_lowercase();
    if word.chars().count() < MONTH_LETTERS {
        return None;
    }
    let mut found = names
        .months
        .iter()
        .zip(1_i64..)
        .filter(|(name, _)| name.to_lowercase().starts_with(&word));
    let (_, number) = found.next()?;
    if found.next().is_some() {
        return None;
    }
    Bounded::<Month>::numbered(number)
}

/// A time of day, `14:30`, `14:30:15` or `2:30 PM`, as the fraction of the day.
fn time_of_day(typed: &str) -> Option<String> {
    let lower = typed.to_ascii_lowercase();
    let (clock, noon) = match (lower.strip_suffix("am"), lower.strip_suffix("pm")) {
        (Some(clock), _) => (clock.trim_end_matches(is_space), Some(0)),
        (_, Some(clock)) => (clock.trim_end_matches(is_space), Some(12)),
        _ => (lower.as_str(), None),
    };
    let mut parts = clock.split(':');
    let hours = short_number(parts.next()?)?;
    let sixtieth = |text: &str| {
        let whole = text.len() == 2;
        whole
            .then(|| short_number(text))
            .flatten()
            .filter(|n| *n < 60)
    };
    let minutes = sixtieth(parts.next()?)?;
    let seconds = match parts.next() {
        Some(text) => sixtieth(text)?,
        None => 0,
    };
    let hours = match noon {
        Some(noon) => (1..=12).contains(&hours).then_some(hours % 12 + noon)?,
        None => (hours < 24).then_some(hours)?,
    };
    if parts.next().is_some() {
        return None;
    }
    let total = u32::from(hours) * 3600 + u32::from(minutes) * 60 + u32::from(seconds);
    Some((f64::from(total) / SECONDS_OF_A_DAY).to_string())
}

/// `text` past one leading sign, and the sign. A plus says nothing.
fn take_sign(text: &str) -> (&'static str, &str) {
    match text.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", text.strip_prefix('+').unwrap_or(text)),
    }
}

/// Whether a number would drop a digit of the canonical text `number`.
fn drops_digits(number: &str) -> bool {
    let parts = Parts::of(number, '.');
    parts.fraction.is_none()
        && parts.exponent.is_empty()
        && (parts.whole.len() > EXACT_DIGITS
            || (parts.whole.len() > 1 && parts.whole.starts_with('0')))
}

/// The digits past the point of the canonical text `number`.
fn places_of(number: &str) -> usize {
    Parts::of(number, '.').fraction.map_or(0, str::len)
}

/// The unsigned canonical text `number` with its point two places on, or two
/// places back. The digits move as text, so no binary rounding shows. `None`
/// for a text with an exponent.
fn moved_two(number: &str, to: StepDirection) -> Option<String> {
    let digits = split_canonical(number)?;
    if !digits.exponent.is_empty() {
        return None;
    }
    let fraction = digits.fraction.unwrap_or("");
    let (whole, fraction) = match to {
        StepDirection::Forward => {
            let fraction = format!("{fraction:0<2}");
            let (moved, rest) = fraction.split_at_checked(2)?;
            (format!("{}{moved}", digits.whole), rest.to_owned())
        }
        StepDirection::Backward => {
            let whole = format!("{:0>2}", digits.whole);
            let (rest, moved) = whole.split_at_checked(whole.len() - 2)?;
            (rest.to_owned(), format!("{moved}{fraction}"))
        }
    };
    let whole = match whole.trim_start_matches('0') {
        "" => "0",
        whole => whole,
    };
    Some(match fraction.trim_end_matches('0') {
        "" => whole.to_owned(),
        fraction => format!("{whole}.{fraction}"),
    })
}

/// A number of one or two digits.
fn short_number(text: &str) -> Option<u8> {
    ((1..=2).contains(&text.len()) && all_digits(text))
        .then(|| text.parse().ok())
        .flatten()
}

fn all_digits(text: &str) -> bool {
    text.bytes().all(|b| b.is_ascii_digit())
}

/// A space a keyboard types, or one a locale writes in a number.
fn is_space(c: char) -> bool {
    c == ' ' || NO_BREAK_SPACES.contains(&c)
}

fn is_date_separator(c: char) -> bool {
    is_space(c) || matches!(c, '/' | '-' | ',')
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "entry_tests.rs"]
mod tests;
