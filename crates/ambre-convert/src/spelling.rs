//! The request types of the two spelling modules
//! (`4-Prose/features/ambre-spec-prose-spell-check.md`).
//!
//! A spelling module holds the spell checker and one dictionary. A check
//! hands it the words of some paragraphs and gets back those the dictionary
//! does not know. A suggestion hands it one word. The module never sees a
//! paragraph, a position or a document: the application keeps where each
//! word sits.

use ambre_core::index::Axis;
use ambre_core::{ConverterFamily, Count, NarrowCount, Validated};
use serde::{Deserialize, Serialize};

/// The dictionaries the suite ships, one spelling module each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Dictionary {
    /// American English, from SCOWL.
    English,
    /// French, from Grammalecte.
    French,
}

impl Dictionary {
    /// The family whose module holds this dictionary.
    #[must_use]
    pub const fn family(self) -> ConverterFamily {
        match self {
            Self::English => ConverterFamily::SpellEn,
            Self::French => ConverterFamily::SpellFr,
        }
    }

    /// The dictionary of the language `tag` names, by its primary subtag:
    /// `en-GB` reads English, `fr-CA` French. Any other language has none.
    #[must_use]
    pub fn of_language(tag: &Validated<ambre_core::lang::LangTag>) -> Option<Self> {
        match ambre_core::lang::primary_subtag(tag).as_str() {
            "en" => Some(Self::English),
            "fr" => Some(Self::French),
            _ => None,
        }
    }
}

/// The word a module checks or suggests, its count and its limit. They live
/// below this crate, because the personal dictionary of the user settings
/// holds the same word (`SETTINGS-069`).
pub use ambre_client_core::dictionary::{MAX_WORD_CHARS, NotAWord, SpellWord, WordChars};

/// The position of a word in the list a check hands the module.
#[derive(Debug, PartialEq, Eq)]
pub enum CheckedWord {}

impl Axis for CheckedWord {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("CheckedWord");
}

/// The suggestions a module answers for one word.
pub enum Suggested {}

impl NarrowCount for Suggested {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("SuggestionCount");
}

/// The most suggestions a module answers for one word.
pub const MAX_SUGGESTIONS: Count<Suggested> = Count::new(5);

/// A check: the words to look up, under one dictionary. Answered by
/// [`crate::Converted::Misspelled`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpellCheck {
    pub dictionary: Dictionary,
    pub words: Vec<Validated<SpellWord>>,
}

/// A suggestion: the word to correct, under one dictionary. Answered by
/// [`crate::Converted::Suggestions`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpellSuggest {
    pub dictionary: Dictionary,
    pub word: Validated<SpellWord>,
}

/// The tests of the spelling requests.
#[cfg(test)]
#[path = "spelling_tests.rs"]
mod tests;
