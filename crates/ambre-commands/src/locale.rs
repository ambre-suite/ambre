//! The interface language of the page, and the words of a label in every
//! language that ships.

use super::*;
use std::hash::Hash;

/// The interface language a person reads the chrome in: one variant per
/// language that ships (`SETTINGS-024`, `SETTINGS-033`). English is the
/// default, the language of every label at its declaration.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Locale {
    #[default]
    En,
    Fr,
}

impl Locale {
    /// Every language that ships, in the order a picker lists them.
    pub const ALL: [Self; 2] = [Self::En, Self::Fr];
}

thread_local! {
    // The interface language the page shows. The UI thread draws the
    // labels, so the cell is the thread's own. A file that holds words brings
    // the language to the thread that writes it. `ambre_chrome` wakes the
    // reactive views on a change (`SETTINGS-042`).
    static SHOWN: std::cell::Cell<Locale> = std::cell::Cell::new(Locale::default());
}

/// The interface language of the page, read with no reactive tracking.
#[must_use]
pub fn shown_locale() -> Locale {
    SHOWN.with(std::cell::Cell::get)
}

/// Make `locale` the interface language of the page. The caller wakes
/// what reads it.
pub fn show_locale(locale: Locale) {
    SHOWN.with(|shown| shown.set(locale));
}

/// The words of `words` in the interface language of the page, read once
/// where a view draws them. A view reads every word it shows through
/// [`tr!`], never as a literal of one language.
#[must_use]
pub fn shown(words: &TitleWords) -> &'static str {
    match shown_locale() {
        Locale::En => words.en,
        Locale::Fr => words.fr,
    }
}

/// The words of a label in the interface language of the page, read once
/// where a view draws them. `tr!("Close")` reads its French from the
/// catalogue `fr.po` (`SETTINGS-074`); `tr!(ctxt = "find", "Close")` names
/// the context of a text with two meanings.
///
/// The form `tr!("Close", "Fermer")`, French beside English, still compiles
/// while the branches written before the catalogue land. The catalogue gate
/// refuses it, and `scripts/po_catalogue.py --migrate` moves its French into
/// the catalogue (`SETTINGS-076`).
#[macro_export]
macro_rules! tr {
    (ctxt = $ctxt:literal, $en:literal) => {
        $crate::shown(&$crate::words!(ctxt = $ctxt, $en))
    };
    ($en:literal) => {
        $crate::shown(&$crate::words!($en))
    };
    ($en:literal, $fr:literal) => {
        $crate::shown(&$crate::words!($en, $fr))
    };
}

/// A sentence that names values, in the interface language. Each language
/// keeps its own word order: `trf!("Volume of {name}", name = who)` fills
/// `{name}` in the sentence the catalogue gives. A `{}` takes the next
/// value given without a name. The French must name the same values as the
/// English, or the word does not compile.
#[macro_export]
macro_rules! trf {
    ($en:literal, $fr:literal $(, $arg:expr)* $(,)?) => {
        match $crate::shown_locale() {
            $crate::Locale::En => ::std::format!($en $(, $arg)*),
            $crate::Locale::Fr => ::std::format!($fr $(, $arg)*),
        }
    };
    (ctxt = $ctxt:literal, $en:literal $(, $key:ident = $value:expr)* $(,)?) => {
        $crate::fill(
            $crate::shown(&$crate::words!(ctxt = $ctxt, $en)),
            &[$((::core::stringify!($key), &$value as &dyn ::core::fmt::Display)),*],
        )
    };
    ($en:literal $(, $key:ident = $value:expr)+ $(,)?) => {
        $crate::fill(
            $crate::shown(&$crate::words!($en)),
            &[$((::core::stringify!($key), &$value as &dyn ::core::fmt::Display)),+],
        )
    };
    ($en:literal $(, $value:expr)* $(,)?) => {
        $crate::fill(
            $crate::shown(&$crate::words!($en)),
            &[$(("", &$value as &dyn ::core::fmt::Display)),*],
        )
    };
}

/// A sentence that counts, in the interface language (`SETTINGS-075`):
/// `trn!("{count} item", "{count} items", n)` picks the form the language
/// gives `n`, then fills `{count}` and the other named values. The
/// catalogue holds the French forms under the English singular.
#[macro_export]
macro_rules! trn {
    ($one:literal, $other:literal, $count:expr $(, $key:ident = $value:expr)* $(,)?) => {{
        const WORDS: $crate::PluralWords = $crate::PluralWords {
            en: [$one, $other],
            fr: match $crate::french_plural($one, $other) {
                $crate::Found::Words(fr) => fr,
                $crate::Found::Missing => ::core::panic!("{}", ::core::concat!("fr.po holds no French for: ", $one)),
                $crate::Found::Differs => ::core::panic!("{}", ::core::concat!("fr.po holds another English plural for: ", $one)),
            },
        };
        let count = $count;
        let quantity = if count == 0 {
            $crate::Quantity::Zero
        } else if count == 1 {
            $crate::Quantity::One
        } else {
            $crate::Quantity::Many
        };
        $crate::fill(
            WORDS.shown(quantity),
            &[("count", &count as &dyn ::core::fmt::Display) $(, (::core::stringify!($key), &$value as &dyn ::core::fmt::Display))*],
        )
    }};
}

/// The words of a label in English and French, as data. They are read at
/// compile time, so a constant table holds them, and a view reads them
/// through [`shown`]. A word the catalogue lacks does not compile; the
/// build checks that each French names the values of its English.
#[macro_export]
macro_rules! words {
    (ctxt = $ctxt:literal, $en:literal) => {{
        const WORDS: $crate::TitleWords = $crate::TitleWords {
            en: $en,
            fr: match $crate::french(::core::concat!($ctxt, "\u{4}", $en)) {
                ::core::option::Option::Some(fr) => fr,
                ::core::option::Option::None => ::core::panic!(
                    "{}",
                    ::core::concat!("fr.po holds no French for: ", $ctxt, " | ", $en)
                ),
            },
        };
        WORDS
    }};
    ($en:literal) => {{
        const WORDS: $crate::TitleWords = $crate::TitleWords {
            en: $en,
            fr: match $crate::french($en) {
                ::core::option::Option::Some(fr) => fr,
                ::core::option::Option::None => {
                    ::core::panic!("{}", ::core::concat!("fr.po holds no French for: ", $en))
                }
            },
        };
        WORDS
    }};
    ($en:literal, $fr:literal) => {
        $crate::TitleWords { en: $en, fr: $fr }
    };
}

/// The single words of the catalogue, each French under its key, sorted by
/// key. `build.rs` writes the rows from `locales/fr.po`.
const SINGLES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/singles.rs"));

/// The counted sentences of the catalogue, under the key of their English
/// singular: the English plural, then the two French forms.
const PLURALS: &[(&str, (&str, &str, &str))] = include!(concat!(env!("OUT_DIR"), "/plurals.rs"));

/// What the catalogue holds for one counted sentence, read at compile time.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Found<T> {
    /// The French forms.
    Words(T),
    /// No reviewed French under that key.
    Missing,
    /// An English plural that differs from the one the code writes.
    Differs,
}

/// Order two texts by their bytes, at compile time.
const fn order(mut a: &[u8], mut b: &[u8]) -> std::cmp::Ordering {
    loop {
        match (a, b) {
            ([], []) => return std::cmp::Ordering::Equal,
            ([], _) => return std::cmp::Ordering::Less,
            (_, []) => return std::cmp::Ordering::Greater,
            ([x, rest_a @ ..], [y, rest_b @ ..]) => {
                if *x < *y {
                    return std::cmp::Ordering::Less;
                }
                if *x > *y {
                    return std::cmp::Ordering::Greater;
                }
                a = rest_a;
                b = rest_b;
            }
        }
    }
}

/// Whether two texts hold the same bytes, at compile time.
const fn same(a: &[u8], b: &[u8]) -> bool {
    matches!(order(a, b), std::cmp::Ordering::Equal)
}

/// The row of `rows` whose key is `key`, searched by halves at compile time.
const fn row_of<T: Copy>(mut rows: &[(&'static str, T)], key: &str) -> Option<T> {
    while let [_, ..] = rows {
        let Some((low, high)) = rows.split_at_checked(rows.len() / 2) else {
            return None;
        };
        let [(row_key, value), above @ ..] = high else {
            return None;
        };
        match order(row_key.as_bytes(), key.as_bytes()) {
            std::cmp::Ordering::Less => rows = above,
            std::cmp::Ordering::Greater => rows = low,
            std::cmp::Ordering::Equal => return Some(*value),
        }
    }
    None
}

/// The French under `key`, the English words or the context, the
/// separator and the English words. Each word reads it at compile time,
/// through [`words!`]. A word with no French stops the build there.
#[must_use]
pub const fn french(key: &'static str) -> Option<&'static str> {
    row_of(SINGLES, key)
}

/// The two French forms of a counted sentence, under its English singular.
/// Read at compile time, through [`trn!`], as [`french`] is.
#[must_use]
pub const fn french_plural(one: &'static str, other: &'static str) -> Found<[&'static str; 2]> {
    match row_of(PLURALS, one) {
        None => Found::Missing,
        Some((plural, fr_one, fr_other)) if same(plural.as_bytes(), other.as_bytes()) => {
            Found::Words([fr_one, fr_other])
        }
        Some(_) => Found::Differs,
    }
}

/// Fill the holes of `template` with `values`. A `{name}` takes the value
/// of that name, and a `{}` takes the next value given without one. A `{{`
/// and a `}}` write a brace. A hole no value fills stays as written, so a fault shows
/// on screen and never panics.
#[must_use]
pub fn fill(template: &str, values: &[(&str, &dyn std::fmt::Display)]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(template.len() + 16);
    let mut unnamed = values.iter().filter(|(name, _)| name.is_empty());
    let mut rest = template;
    while let Some(at) = rest.find(['{', '}']) {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        if tail.starts_with("{{") || tail.starts_with("}}") {
            out.push_str(&tail[..1]);
            rest = &tail[2..];
            continue;
        }
        let Some(close) = tail.find('}').filter(|_| tail.starts_with('{')) else {
            out.push_str(&tail[..1]);
            rest = &tail[1..];
            continue;
        };
        let name = &tail[1..close];
        let value = if name.is_empty() {
            unnamed.next().map(|(_, value)| *value)
        } else {
            values
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| *value)
        };
        match value {
            Some(value) => {
                let _ = write!(out, "{value}");
            }
            None => out.push_str(&tail[..=close]),
        }
        rest = &tail[close + 1..];
    }
    out.push_str(rest);
    out
}

/// How many things a sentence counts, as far as a plural rule reads it.
/// [`trn!`] reads it from the count it is given.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Quantity {
    /// Nothing.
    Zero,
    /// Exactly one.
    One,
    /// More than one, or a count below zero.
    Many,
}

/// The form a language gives a count.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PluralForm {
    /// The singular: one in English, zero and one in French.
    One,
    /// Every other count.
    Other,
}

impl Locale {
    /// The plural form this language gives `quantity`. The French rule is
    /// the one `fr.po` states in its header (`catalogue::FRENCH_PLURAL_FORMS`).
    #[must_use]
    pub fn plural(self, quantity: Quantity) -> PluralForm {
        let one = match self {
            Self::En => quantity == Quantity::One,
            Self::Fr => quantity != Quantity::Many,
        };
        if one {
            PluralForm::One
        } else {
            PluralForm::Other
        }
    }
}

/// The two forms of a counted sentence in each language that ships.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PluralWords {
    /// The English singular and plural.
    pub en: [&'static str; 2],
    /// The French forms, `msgstr[0]` and `msgstr[1]`.
    pub fr: [&'static str; 2],
}

impl PluralWords {
    /// The form the interface language gives `quantity`.
    #[must_use]
    pub fn shown(&self, quantity: Quantity) -> &'static str {
        let locale = shown_locale();
        let forms = match locale {
            Locale::En => self.en,
            Locale::Fr => self.fr,
        };
        match locale.plural(quantity) {
            PluralForm::One => forms[0],
            PluralForm::Other => forms[1],
        }
    }
}

/// The words of one label in every language that ships, as data. One
/// shared [`TitleWords::pick`] reads every label of the workspace: a
/// function per label cost Main about 50 bytes each (`ambre-spec-budgets.md`
/// section 5). Adding a language adds a field, so a table that forgets the
/// new language does not compile.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TitleWords {
    /// The English words, the language of the declaration.
    pub en: &'static str,
    /// The French words.
    pub fr: &'static str,
}

impl TitleWords {
    /// The title in `locale`, as a person reads it.
    #[must_use]
    pub fn pick(&self, locale: &Locale) -> ambre_core::Validated<CommandTitle> {
        ambre_core::Validated::new(match locale {
            Locale::En => self.en,
            Locale::Fr => self.fr,
        })
    }

    /// The same words as the description of a command (`CHROME-185`).
    #[must_use]
    pub fn describe(&self, locale: &Locale) -> ambre_core::Validated<CommandDescription> {
        ambre_core::Validated::new(match locale {
            Locale::En => self.en,
            Locale::Fr => self.fr,
        })
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "locale_tests.rs"]
mod tests;
