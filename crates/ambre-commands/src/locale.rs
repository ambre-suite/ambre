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
    // The interface language the page shows. The UI thread alone draws
    // labels, so the cell is the thread's own. `ambre_chrome` wakes the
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

/// The words of a label in English then in French, read in the interface
/// language of the page where the view draws them.
#[macro_export]
macro_rules! tr {
    ($en:literal, $fr:literal) => {
        $crate::shown(&$crate::words!($en, $fr))
    };
}

/// A sentence that names values, in English then in French: each language
/// keeps its own word order, and both name the same arguments.
#[macro_export]
macro_rules! trf {
    ($en:literal, $fr:literal $(, $arg:expr)* $(,)?) => {
        match $crate::shown_locale() {
            $crate::Locale::En => ::std::format!($en $(, $arg)*),
            $crate::Locale::Fr => ::std::format!($fr $(, $arg)*),
        }
    };
}

/// The words of a label in English then in French, as data: a constant
/// table holds them, and the view reads them through [`shown`].
#[macro_export]
macro_rules! words {
    ($en:literal, $fr:literal) => {
        $crate::TitleWords { en: $en, fr: $fr }
    };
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
