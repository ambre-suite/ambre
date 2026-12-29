//! Which cells of a source make one group, and the order of the groups.
//!
//! Two labels are one when `=` says so in a formula: a case is ignored, and a
//! number never equals a text. The order of two texts reads the letters first,
//! then the accents, so `É` stands beside `E`. It is the same in every
//! language, since a formula can read a figure by its place.

use std::cmp::Ordering;

use icu_normalizer::DecomposingNormalizerBorrowed;

use super::settings::Part;
use super::total::is_empty;
use crate::logic::formula::text::fold_char;
use crate::logic::formula::types::{CellValue, FormulaError};
use crate::message::{DateParts, SortOrder};
use ambre_core::{Instant, SheetDateTime};

/// The label of a group, as the source spells it in the first of its rows.
#[derive(Clone, PartialEq)]
pub(in crate::logic) enum Label {
    Number(f64),
    Text(String),
    Boolean(bool),
    Error(FormulaError),
    /// The rows with an empty cell there.
    Empty,
}

/// The length of a text alone: a label is document content.
impl std::fmt::Debug for Label {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.value().fmt(f)
    }
}

/// What two cells of one group share.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(in crate::logic) enum LabelKey {
    /// The bits of the number, on fifteen digits.
    Number(u64),
    /// The text, its case folded.
    Text(String),
    Boolean(bool),
    /// The error as a cell shows it.
    Error(String),
    Empty,
}

impl std::fmt::Debug for LabelKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Number(bits) => write!(f, "Number({})", f64::from_bits(*bits)),
            Self::Text(text) => write!(f, "Text({} chars)", text.chars().count()),
            Self::Boolean(b) => write!(f, "Boolean({b})"),
            Self::Error(_) => write!(f, "Error"),
            Self::Empty => write!(f, "Empty"),
        }
    }
}

impl Label {
    /// The label `part` of `value` gives. A number that is no date, or a cell
    /// that holds none, gives its whole value.
    pub(super) fn of(value: Option<&CellValue>, part: Part) -> Self {
        match value {
            Some(CellValue::Number(n)) => Self::Number(part_of(*n, part)),
            Some(CellValue::Text(text)) if !text.is_empty() => Self::Text(text.clone()),
            Some(CellValue::Boolean(b)) => Self::Boolean(*b),
            Some(CellValue::Error(error)) => Self::Error(error.clone()),
            _ => Self::Empty,
        }
    }

    /// What it shares with the other cells of its group.
    pub(in crate::logic) fn key(&self) -> LabelKey {
        match self {
            Self::Number(n) => LabelKey::Number(fifteen_digits(*n).to_bits()),
            Self::Text(text) => LabelKey::Text(text.chars().flat_map(fold_char).collect()),
            Self::Boolean(b) => LabelKey::Boolean(*b),
            Self::Error(error) => LabelKey::Error(error.to_string()),
            Self::Empty => LabelKey::Empty,
        }
    }

    /// The value a formula reads in the cell that shows it.
    pub(in crate::logic) fn value(&self) -> CellValue {
        match self {
            Self::Number(n) => CellValue::Number(*n),
            Self::Text(text) => CellValue::Text(text.clone()),
            Self::Boolean(b) => CellValue::Boolean(*b),
            Self::Error(error) => CellValue::Error(error.clone()),
            Self::Empty => CellValue::Empty,
        }
    }
}

/// `n`, or the part of the date it stands for.
fn part_of(n: f64, part: Part) -> f64 {
    if part == Part::Whole {
        return n;
    }
    let Some(date) = DateParts::at(Instant::<SheetDateTime>::new(n)) else {
        return n;
    };
    let month = f64::from(date.month.get());
    match part {
        Part::Whole => n,
        Part::Year => date.year.get() as f64,
        Part::Quarter => ((month - 1.0) / 3.0).floor() + 1.0,
        Part::Month => month,
        Part::Day => n.floor(),
    }
}

/// `n` on the fifteen digits a cell can show, so 0.3 and 0.1 + 0.2 make one
/// group. A whole number that fits them is itself.
fn fifteen_digits(n: f64) -> f64 {
    if n == 0.0 {
        return 0.0;
    }
    if n.fract() == 0.0 && n.abs() < 1e15 {
        return n;
    }
    format!("{n:.14e}").parse().unwrap_or(n)
}

/// Where a label stands among the others of its field.
pub(super) struct Rank {
    key: LabelKey,
    /// The text with its accents taken off, then the text with them.
    letters: String,
    accents: String,
}

impl Rank {
    pub(super) fn of(label: &Label) -> Self {
        let key = label.key();
        let (letters, accents) = match &key {
            LabelKey::Text(folded) => {
                let accents: String = decomposed(folded).collect();
                let letters = accents
                    .chars()
                    .filter(|ch| !is_accent(*ch))
                    .flat_map(base_letters)
                    .collect();
                (letters, accents)
            }
            _ => Default::default(),
        };
        Self {
            key,
            letters,
            accents,
        }
    }

    /// The order of two labels under `order`. The empty one is last in both.
    pub(super) fn cmp(&self, other: &Self, order: SortOrder) -> Ordering {
        let empty = |rank: &Self| rank.key == LabelKey::Empty;
        empty(self).cmp(&empty(other)).then_with(|| {
            let ascending = self.ascending(other);
            match order {
                SortOrder::Ascending => ascending,
                SortOrder::Descending => ascending.reverse(),
            }
        })
    }

    fn ascending(&self, other: &Self) -> Ordering {
        match (&self.key, &other.key) {
            (LabelKey::Number(a), LabelKey::Number(b)) => {
                f64::from_bits(*a).total_cmp(&f64::from_bits(*b))
            }
            (LabelKey::Text(a), LabelKey::Text(b)) => self
                .letters
                .cmp(&other.letters)
                .then_with(|| self.accents.cmp(&other.accents))
                .then_with(|| a.cmp(b)),
            (LabelKey::Boolean(a), LabelKey::Boolean(b)) => a.cmp(b),
            (LabelKey::Error(a), LabelKey::Error(b)) => a.cmp(b),
            (a, b) => kind(a).cmp(&kind(b)),
        }
    }
}

/// The kinds of labels, in the order they stand.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Number,
    Text,
    Boolean,
    Error,
    Empty,
}

const fn kind(key: &LabelKey) -> Kind {
    match key {
        LabelKey::Number(_) => Kind::Number,
        LabelKey::Text(_) => Kind::Text,
        LabelKey::Boolean(_) => Kind::Boolean,
        LabelKey::Error(_) => Kind::Error,
        LabelKey::Empty => Kind::Empty,
    }
}

/// `text` with each accent after its letter, by the table of Unicode.
fn decomposed(text: &str) -> impl Iterator<Item = char> {
    const NFD: DecomposingNormalizerBorrowed<'static> = DecomposingNormalizerBorrowed::new_nfd();
    NFD.normalize_iter(text.chars())
}

/// Whether `ch` is an accent on the letter before it, in the blocks Unicode
/// keeps for them.
const fn is_accent(ch: char) -> bool {
    matches!(
        ch,
        '\u{300}'..='\u{36F}'
            | '\u{1AB0}'..='\u{1AFF}'
            | '\u{1DC0}'..='\u{1DFF}'
            | '\u{20D0}'..='\u{20FF}'
            | '\u{FE20}'..='\u{FE2F}'
    )
}

/// The plain letters a folded letter sorts with, for the ones Unicode gives
/// no accent of their own.
fn base_letters(ch: char) -> impl Iterator<Item = char> {
    let (first, second) = match ch {
        'œ' => ('o', Some('e')),
        'æ' => ('a', Some('e')),
        'ß' => ('s', Some('s')),
        'ø' => ('o', None),
        'ł' => ('l', None),
        'đ' | 'ð' => ('d', None),
        'þ' => ('t', Some('h')),
        'ı' => ('i', None),
        other => (other, None),
    };
    std::iter::once(first).chain(second)
}

/// Whether a filter can leave `value` out of a pivot table by its key.
pub(super) fn filter_key(value: Option<&CellValue>) -> LabelKey {
    match value {
        Some(value) if !is_empty(value) => Label::of(Some(value), Part::Whole).key(),
        _ => LabelKey::Empty,
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "label_tests.rs"]
mod tests;
