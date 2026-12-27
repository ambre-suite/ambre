// ambre-trame/src/logic/number_format.rs
// The number formats that read a value as a calendar or through a pattern
// (`trame-number-formats`). They are the `Date` and `Time` families, and the
// `Custom` pattern language. `packing::format_number` dispatches here.
//
// The pattern language is the common subset of the spreadsheet formats. A
// pattern holds up to three `;`-separated sections: positive, negative, zero.
// A section holds the digit placeholders `0` and `#`, the decimal point, the
// thousands comma and `%`. It also holds quoted and escaped literals, and the
// date and time tokens `y m d h s AM/PM`. Any other character prints as it
// stands, so every pattern of a file renders. `check_pattern` holds back the
// ones a user types that could show no number.

use crate::logic::formula::text::LiteralText;
use crate::message::{CellFormat, DateParts, PatternRefusal};
use ambre_client_core::{Decimal, DecimalPlace, Grouping, MonthDay, NumberForms};
use ambre_core::index::{Delta, Len};
use ambre_core::{Bounded, Bounds, Instant, Refusal, SheetDateTime};

/// Month names, for `mmm` (the first three letters) and `mmmm`.
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Day names, for `ddd` (the first three letters) and `dddd`. Serial 1 is a
/// Sunday, so the index is the serial modulo seven, shifted by one.
const DAYS: [&str; 7] = [
    "Saturday",
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
];

/// What a date format shows for a number the calendar holds no day for: the
/// marks, as many as a date has characters (`TRAME-379`).
const NO_DATE: &str = "##########";

/// A day serial as a calendar date in `forms` (`TRAME-107`, `TRAME-110`):
/// `29/09/2026` in French. The neutral forms write the ISO date, the order no
/// locale misreads.
pub(crate) fn format_date(serial: Instant<SheetDateTime>, forms: &NumberForms) -> String {
    let Some(DateParts {
        year: y,
        month: m,
        day: d,
    }) = DateParts::at(serial)
    else {
        return NO_DATE.to_owned();
    };
    match u8::try_from(d.get())
        .ok()
        .and_then(Bounded::<MonthDay>::new)
    {
        Some(day) => forms.numeric_date(y, m, day),
        // A day a calendar count never yields: the ISO digits, unpadded past
        // their width, rather than a wrong date.
        None => format!("{:04}-{:02}-{:02}", y.get(), m.get(), d.get()),
    }
}

/// The marks a pattern's point and thousands comma print as, in one locale.
#[derive(Clone, Copy)]
struct Marks {
    /// What the pattern's `.` prints as.
    decimal: char,
    /// What the pattern's thousands `,` prints as.
    group: char,
}

impl Marks {
    /// The marks of `forms`. The neutral forms group nothing on their own,
    /// and a pattern that asks for a group gets the comma it wrote.
    fn of(forms: &NumberForms) -> Self {
        // Five digits, which every locale groups whatever its minimum.
        let probe = forms.localize("10000.5", Grouping::Grouped);
        let mut marks = probe.chars().filter(|c| !c.is_ascii_digit());
        match (marks.next(), marks.next()) {
            (Some(group), Some(decimal)) => Self { decimal, group },
            (Some(decimal), None) => Self {
                decimal,
                group: ',',
            },
            _ => Self {
                decimal: '.',
                group: ',',
            },
        }
    }
}

/// The time of day a serial carries in its fraction, `14:05:09` (`TRAME-107`).
pub(crate) fn format_time(serial: Instant<SheetDateTime>) -> String {
    let TimeOfDay {
        hours: h,
        minutes: m,
        seconds: s,
    } = hms(serial);
    format!("{h:02}:{m:02}:{s:02}")
}

/// A time of day on a clock face: hours from 0 to 23, minutes and seconds
/// from 0 to 59.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TimeOfDay {
    hours: Bounded<ClockHour>,
    minutes: Bounded<ClockSixtieth>,
    seconds: Bounded<ClockSixtieth>,
}

/// An hour on a clock face, from 0 to 23.
enum ClockHour {}

impl Bounds for ClockHour {
    type Repr = u8;
    const MIN: u8 = 0;
    const MAX: u8 = 23;
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ClockHour");
    const REFUSAL: Refusal = Refusal::new("an hour lies in 0..=23, not ", "");
}

/// A minute of an hour or a second of a minute, from 0 to 59.
enum ClockSixtieth {}

impl Bounds for ClockSixtieth {
    type Repr = u8;
    const MIN: u8 = 0;
    const MAX: u8 = 59;
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ClockSixtieth");
    const REFUSAL: Refusal = Refusal::new("a minute or a second lies in 0..=59, not ", "");
}

/// Hours, minutes and seconds of the fraction of `serial`, rounded to the
/// second. A fraction that rounds up to midnight reads `00:00:00`.
fn hms(serial: Instant<SheetDateTime>) -> TimeOfDay {
    let seconds = (serial.time_of_day().get() * 86_400.0).round() as u32 % 86_400;
    // The remainders keep each part in its bounds; the lowest stands in for
    // a value the arithmetic never computes.
    let part = |n: u32| u8::try_from(n).unwrap_or(0);
    TimeOfDay {
        hours: Bounded::new(part(seconds / 3600)).unwrap_or(Bounded::MIN),
        minutes: Bounded::new(part(seconds / 60 % 60)).unwrap_or(Bounded::MIN),
        seconds: Bounded::new(part(seconds % 60)).unwrap_or(Bounded::MIN),
    }
}

/// One lexed piece of a pattern section.
#[derive(Debug, Clone, PartialEq)]
enum Token {
    /// Printed as it stands.
    Literal(LiteralText),
    /// `0`: a digit, a zero when the number has none there.
    Zero,
    /// `#`: a digit, nothing when the number has none there.
    Hash,
    /// `.`: the decimal point.
    Point,
    /// `,` between digit placeholders: group the thousands.
    Comma,
    /// `%`: the value is shown times a hundred.
    Percent,
    /// A run of one date or time letter, with its length.
    Date(DateLetter, Run),
    /// `AM/PM`: a twelve-hour clock.
    AmPm,
}

/// How many times a date or time letter repeats in a run, held at four: the
/// widths a letter prints at. A longer run prints as four.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Run {
    /// `d`: the number with no padding.
    One,
    /// `dd`: the number on two digits.
    Two,
    /// `ddd`: the short name.
    Three,
    /// `dddd` or longer: the full name, or a four-digit year.
    Four,
}

impl Run {
    /// The run one letter longer, held at four.
    fn longer(self) -> Self {
        match self {
            Self::One => Self::Two,
            Self::Two => Self::Three,
            Self::Three | Self::Four => Self::Four,
        }
    }
}

/// The letter of a date or time token, in either case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DateLetter {
    /// `y`.
    Year,
    /// `m`: the month, or the minutes beside an hour or a second.
    Month,
    /// `d`.
    Day,
    /// `h`.
    Hour,
    /// `s`.
    Second,
}

/// Render `value` through `pattern` (`TRAME-109`).
pub(crate) fn format_custom(value: f64, pattern: &str, forms: &NumberForms) -> String {
    let sections = split_sections(pattern);
    // One section serves every value; two split off the negatives; a third
    // serves zero. A section chosen for its sign prints the magnitude.
    let pick = |i: usize| sections.get(i).map_or("", String::as_str);
    let (section, value) = match (sections.len(), value) {
        (2.., v) if v < 0.0 => (pick(1), -v),
        (3.., v) if v == 0.0 => (pick(2), v),
        (_, v) => (pick(0), v),
    };
    let tokens = lex(section);
    if tokens.iter().any(|t| matches!(t, Token::Date(..))) {
        render_date(&tokens, Instant::<SheetDateTime>::new(value), forms)
    } else {
        render_number(&tokens, value, Marks::of(forms))
    }
}

/// Whether `pattern` reads as one a user may give a cell (`TRAME-425`). A
/// pattern a file brings is not checked: it shows what it can.
pub(crate) fn check_pattern(pattern: &str) -> Result<(), PatternRefusal> {
    let mut quoted = false;
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => quoted = !quoted,
            // As the lexer reads it, a backslash in a quoted text is a letter.
            '\\' if !quoted => {
                chars.next();
            }
            _ => {}
        }
    }
    if quoted {
        return Err(PatternRefusal::OpenQuote);
    }
    let sections = split_sections(pattern);
    if sections.len() > 3 {
        return Err(PatternRefusal::TooManyParts);
    }
    let holds_a_place = sections
        .iter()
        .flat_map(|section| lex(section))
        .any(|t| matches!(t, Token::Zero | Token::Hash | Token::Date(..) | Token::AmPm));
    if holds_a_place {
        Ok(())
    } else {
        Err(PatternRefusal::NoPlace)
    }
}

/// What a cell shows its number as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShownAs {
    /// A plain value, a time of day or a text.
    Number,
    /// A calendar date.
    Date,
}

impl ShownAs {
    /// What `format` shows a number as. A pattern shows a date when its first
    /// section names a year or a day, or a month with no time beside it.
    /// `h:mm` names minutes.
    pub(crate) fn of(format: &CellFormat) -> Self {
        let pattern = match format {
            CellFormat::Date => return Self::Date,
            CellFormat::Custom(pattern) => pattern,
            _ => return Self::Number,
        };
        let tokens = split_sections(pattern)
            .first()
            .map(|section| lex(section))
            .unwrap_or_default();
        let has = |letters: &[DateLetter]| {
            tokens
                .iter()
                .any(|t| matches!(t, Token::Date(letter, _) if letters.contains(letter)))
        };
        if has(&[DateLetter::Year, DateLetter::Day])
            || has(&[DateLetter::Month]) && !has(&[DateLetter::Hour, DateLetter::Second])
        {
            Self::Date
        } else {
            Self::Number
        }
    }
}

/// Split a pattern on the `;` that sit outside a quote and are not escaped.
fn split_sections(pattern: &str) -> Vec<String> {
    let mut sections = vec![String::new()];
    let mut quoted = false;
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
        let current = sections.last_mut();
        match (c, current) {
            ('"', Some(cur)) => {
                quoted = !quoted;
                cur.push(c);
            }
            ('\\', Some(cur)) => {
                cur.push(c);
                if let Some(next) = chars.next() {
                    cur.push(next);
                }
            }
            (';', _) if !quoted => sections.push(String::new()),
            (_, Some(cur)) => cur.push(c),
            (_, None) => {}
        }
    }
    sections
}

/// Lex one section into tokens.
fn lex(section: &str) -> Vec<Token> {
    let chars: Vec<char> = section.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        i += 1;
        let token = match c {
            '"' => {
                let tail = chars.get(i..).unwrap_or_default();
                let len = tail.iter().position(|&q| q == '"').unwrap_or(tail.len());
                let text: String = tail.iter().take(len).collect();
                i += len + 1;
                Token::Literal(LiteralText::new(text))
            }
            '\\' => {
                let escaped = chars.get(i).map(char::to_string).unwrap_or_default();
                i += 1;
                Token::Literal(LiteralText::new(escaped))
            }
            '0' => Token::Zero,
            '#' => Token::Hash,
            '.' => Token::Point,
            ',' => Token::Comma,
            '%' => Token::Percent,
            'A' | 'a' if matches!(chars.get(i..i + 4), Some(rest) if rest.iter().collect::<String>().eq_ignore_ascii_case("M/PM")) =>
            {
                i += 4;
                Token::AmPm
            }
            'y' | 'Y' | 'm' | 'M' | 'd' | 'D' | 'h' | 'H' | 's' | 'S' => {
                let lower = c.to_ascii_lowercase();
                let letter = match lower {
                    'y' => DateLetter::Year,
                    'm' => DateLetter::Month,
                    'd' => DateLetter::Day,
                    'h' => DateLetter::Hour,
                    _ => DateLetter::Second,
                };
                let same = chars
                    .iter()
                    .skip(i)
                    .take_while(|n| n.to_ascii_lowercase() == lower)
                    .count();
                i += same;
                Token::Date(letter, (0..same).fold(Run::One, |run, _| run.longer()))
            }
            other => Token::Literal(LiteralText::new(other.to_string())),
        };
        tokens.push(token);
    }
    tokens
}

/// Render a numeric section: the placeholders take the digits, the literals
/// stay where they are.
fn render_number(tokens: &[Token], value: f64, marks: Marks) -> String {
    let percents = tokens.iter().filter(|t| **t == Token::Percent).count();
    let point = tokens.iter().position(|t| *t == Token::Point);
    let (int_tokens, frac_tokens) = match point {
        Some(p) => (
            tokens.get(..p).unwrap_or_default(),
            tokens.get(p + 1..).unwrap_or_default(),
        ),
        None => (tokens, &[][..]),
    };
    let is_digit = |t: &&Token| matches!(t, Token::Zero | Token::Hash);
    let frac_places = frac_tokens.iter().filter(is_digit).count();
    let thousands = if int_tokens.contains(&Token::Comma) {
        Thousands::Grouped
    } else {
        Thousands::Plain
    };
    // One rounding, at the precision the pattern shows.
    let fixed = Decimal::new(value.abs()).fixed(
        Delta::new(2 * percents as i64),
        Len::<DecimalPlace>::of(frac_places),
    );
    let (int_digits, frac_digits) = fixed.split_once('.').unwrap_or((fixed.as_str(), ""));
    let int_digits = int_digits.trim_start_matches('0');

    let mut out = String::new();
    if value < 0.0 && fixed.chars().any(|c| c.is_ascii_digit() && c != '0') {
        out.push('-');
    }
    out.push_str(&place_integer(int_tokens, int_digits, thousands, marks));
    if point.is_some() {
        out.push_str(&place_fraction(frac_tokens, frac_digits, marks));
    }
    out
}

/// How the integer part shows its thousands: a comma in the pattern groups
/// them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Thousands {
    /// A comma between each group of three digits.
    Grouped,
    /// The digits run on.
    Plain,
}

/// Fill the integer placeholders from the right. The leftmost one takes every
/// digit left over, so a pattern never truncates a number. Literals between
/// placeholders stay in place, which is how `(000) 000-0000` renders a phone
/// number. The thousands comma groups the digits when no literal sits among
/// the placeholders.
fn place_integer(tokens: &[Token], digits: &str, thousands: Thousands, marks: Marks) -> String {
    let placeholders = tokens
        .iter()
        .filter(|t| matches!(t, Token::Zero | Token::Hash))
        .count();
    let interleaved = {
        let first = tokens
            .iter()
            .position(|t| matches!(t, Token::Zero | Token::Hash));
        let last = tokens
            .iter()
            .rposition(|t| matches!(t, Token::Zero | Token::Hash));
        match (first, last) {
            (Some(f), Some(l)) => tokens
                .get(f..=l)
                .unwrap_or_default()
                .iter()
                .any(|t| matches!(t, Token::Literal(_))),
            _ => false,
        }
    };
    let mut digits: Vec<char> = digits.chars().collect();
    let mut out: Vec<String> = Vec::with_capacity(tokens.len());
    let mut seen = 0;
    for token in tokens.iter().rev() {
        match token {
            Token::Zero | Token::Hash => {
                seen += 1;
                let text = if seen == placeholders {
                    let rest: String = digits.drain(..).collect();
                    match (rest.is_empty(), token) {
                        (true, Token::Zero) => "0".to_owned(),
                        _ => rest,
                    }
                } else {
                    match (digits.pop(), token) {
                        (Some(d), _) => d.to_string(),
                        (None, Token::Zero) => "0".to_owned(),
                        (None, _) => String::new(),
                    }
                };
                out.push(text);
            }
            Token::Literal(text) => out.push(text.as_str().to_owned()),
            Token::Percent => out.push("%".to_owned()),
            Token::AmPm | Token::Date(..) | Token::Comma | Token::Point => {}
        }
    }
    out.reverse();
    let joined: String = out.concat();
    if thousands == Thousands::Grouped && !interleaved {
        group_thousands(&joined, marks.group)
    } else {
        joined
    }
}

/// Insert `mark` every three digits in the leading run of digits of `text`.
fn group_thousands(text: &str, mark: char) -> String {
    let start = text
        .find(|c: char| c.is_ascii_digit())
        .unwrap_or(text.len());
    let run = text[start..]
        .find(|c: char| !c.is_ascii_digit())
        .map_or(text.len(), |e| start + e);
    let digits = &text[start..run];
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push(mark);
        }
        grouped.push(d);
    }
    format!("{}{}{}", &text[..start], grouped, &text[run..])
}

/// Fill the fraction placeholders from the left. A `#` drops a trailing zero
/// that a `0` would print.
fn place_fraction(tokens: &[Token], digits: &str, marks: Marks) -> String {
    let digits: Vec<char> = digits.chars().collect();
    // The digits a `#` may drop: the trailing zeros after the last `0`.
    let last_zero = tokens
        .iter()
        .filter(|t| matches!(t, Token::Zero | Token::Hash))
        .enumerate()
        .filter(|(_, t)| **t == Token::Zero)
        .map(|(i, _)| i + 1)
        .last()
        .unwrap_or(0);
    let keep = digits
        .iter()
        .rposition(|&d| d != '0')
        .map_or(0, |p| p + 1)
        .max(last_zero);
    let mut out = String::from(marks.decimal);
    let mut place = 0;
    for token in tokens {
        match token {
            Token::Zero | Token::Hash => {
                if place < keep
                    && let Some(d) = digits.get(place)
                {
                    out.push(*d);
                }
                place += 1;
            }
            Token::Literal(text) => out.push_str(text.as_str()),
            Token::Percent => out.push('%'),
            Token::AmPm | Token::Date(..) | Token::Comma | Token::Point => {}
        }
    }
    if out.chars().eq([marks.decimal]) {
        String::new()
    } else {
        out
    }
}

/// Render a date or time section.
fn render_date(tokens: &[Token], serial: Instant<SheetDateTime>, forms: &NumberForms) -> String {
    let Some(DateParts {
        year: y,
        month: mo,
        day: d,
    }) = DateParts::at(serial)
    else {
        return NO_DATE.to_owned();
    };
    let month_of = mo;
    let (y, mo, d) = (y.get(), mo.get(), d.get());
    let TimeOfDay {
        hours: h,
        minutes: mi,
        seconds: s,
    } = hms(serial);
    let twelve_hour = tokens.contains(&Token::AmPm);
    let month = |run: Run| -> String {
        let name = match forms.names() {
            Some(names) => names.month(month_of),
            None => MONTHS
                .get((mo - 1).clamp(0, 11) as usize)
                .copied()
                .unwrap_or(""),
        };
        match run {
            Run::One => mo.to_string(),
            Run::Two => format!("{mo:02}"),
            Run::Three => name.chars().take(3).collect(),
            Run::Four => name.to_owned(),
        }
    };
    let mut out = String::new();
    for (i, token) in tokens.iter().enumerate() {
        match token {
            Token::Date(DateLetter::Year, run) => match run {
                Run::One | Run::Two => out.push_str(&format!("{:02}", y.rem_euclid(100))),
                Run::Three | Run::Four => out.push_str(&format!("{y:04}")),
            },
            Token::Date(DateLetter::Month, run) => {
                // `m` after an hour or before a second is the minutes.
                let after_hour = tokens
                    .iter()
                    .take(i)
                    .rev()
                    .find(|t| matches!(t, Token::Date(..)))
                    .is_some_and(|t| matches!(t, Token::Date(DateLetter::Hour, _)));
                let before_second = tokens
                    .iter()
                    .skip(i + 1)
                    .find(|t| matches!(t, Token::Date(..)))
                    .is_some_and(|t| matches!(t, Token::Date(DateLetter::Second, _)));
                if *run <= Run::Two && (after_hour || before_second) {
                    out.push_str(&pad(mi, *run));
                } else {
                    out.push_str(&month(*run));
                }
            }
            Token::Date(DateLetter::Day, run) => match run {
                Run::One | Run::Two => out.push_str(&pad(d, *run)),
                Run::Three | Run::Four => {
                    let name = match forms.names() {
                        Some(names) => names.weekday(serial.day()),
                        None => DAYS
                            .get(serial.day().get().rem_euclid(7) as usize)
                            .copied()
                            .unwrap_or(""),
                    };
                    let shown: String = if *run == Run::Three {
                        name.chars().take(3).collect()
                    } else {
                        name.to_owned()
                    };
                    out.push_str(&shown);
                }
            },
            Token::Date(DateLetter::Hour, run) => {
                let hour = match (twelve_hour, h.get() % 12) {
                    (true, 0) => 12,
                    (true, hour) => hour,
                    (false, _) => h.get(),
                };
                out.push_str(&pad(hour, *run));
            }
            Token::Date(DateLetter::Second, run) => out.push_str(&pad(s, *run)),
            Token::AmPm => out.push_str(if h.get() < 12 { "AM" } else { "PM" }),
            Token::Literal(text) => out.push_str(text.as_str()),
            Token::Zero => out.push('0'),
            Token::Hash => out.push('#'),
            Token::Point => out.push('.'),
            Token::Comma => out.push(','),
            Token::Percent => out.push('%'),
        }
    }
    out
}

/// `n` with no padding for a one-letter run, else on two digits.
fn pad(n: impl std::fmt::Display, run: Run) -> String {
    match run {
        Run::One => n.to_string(),
        Run::Two | Run::Three | Run::Four => format!("{n:02}"),
    }
}

/// The unit tests of the number_format module.
#[cfg(test)]
#[path = "number_format_tests.rs"]
mod tests;
