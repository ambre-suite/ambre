//! The word a spell check reads, and the personal dictionary of a reader
//! (`4-Prose/features/ambre-spec-prose-spell-check.md`,
//! `ambre-spec-user-settings.md`).
//!
//! The word lives here, below the converter crate, because the personal
//! dictionary is a setting of the account and the settings know no converter.
//! `ambre_convert::spelling` re-exports it for the spelling modules.

use std::collections::BTreeSet;

use ambre_core::{Count, NarrowCount, Rule, Validated};

use crate::settings::{SettingWord, SettingsSection};

/// The rule of a word a module checks or suggests: a text of one to
/// [`MAX_WORD_CHARS`] code points with no control character. A suggestion
/// may hold a space or a hyphen, as `he lo` does, so the rule admits both.
#[derive(Debug, PartialEq, Eq)]
pub enum SpellWord {}

/// The code points of a word.
pub enum WordChars {}

impl NarrowCount for WordChars {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("WordCharCount");
}

/// The longest word the checker reads, in code points. A longer run of
/// letters is no word of any dictionary, and a check skips it.
pub const MAX_WORD_CHARS: Count<WordChars> = Count::new(64);

/// A text that is no word: empty, too long, or holding a control character.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("a word holds one to 64 characters and no control character")]
pub struct NotAWord;

impl Rule for SpellWord {
    type Error = NotAWord;

    fn admit(text: String) -> Result<String, NotAWord> {
        let chars = Count::<WordChars>::of(text.chars().count());
        if !chars.is_zero() && chars <= MAX_WORD_CHARS && !text.chars().any(char::is_control) {
            Ok(text)
        } else {
            Err(NotAWord)
        }
    }
}

/// The words of a personal dictionary.
pub enum DictionaryWords {}

impl NarrowCount for DictionaryWords {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("DictionaryWordCount");
}

/// The most words a personal dictionary holds (`SETTINGS-070`).
pub const MAX_DICTIONARY_WORDS: Count<DictionaryWords> = Count::new(1000);

/// The section that holds the personal dictionary (`SETTINGS-069`).
pub const DICTIONARY_SECTION: SettingsSection = SettingsSection::Prose;

/// The frozen prefix of the key of each word. No static key of the Prose
/// section starts with it.
pub const DICTIONARY_PREFIX: &str = "dictionary.";

/// Whether a word is in the personal dictionary: one entry per word, the
/// later write of the CRDT order winning (`SETTINGS-069`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DictionaryEntry {
    /// The reader added the word.
    Added,
    /// The reader removed it.
    Removed,
}

impl DictionaryEntry {
    /// The word the settings document stores.
    #[must_use]
    pub fn to_word(self) -> SettingWord {
        SettingWord::new(match self {
            Self::Added => "added",
            Self::Removed => "removed",
        })
    }

    /// The entry a stored word spells. An unknown word reads as removed, the
    /// default (`SETTINGS-021`).
    #[must_use]
    pub fn from_word(word: &SettingWord) -> Self {
        match word.as_str() {
            "added" => Self::Added,
            _ => Self::Removed,
        }
    }
}

/// The key a word takes in the Prose section.
#[must_use]
pub fn key_of(word: &Validated<SpellWord>) -> String {
    format!("{DICTIONARY_PREFIX}{}", word.as_str())
}

/// The word a key of the Prose section names, `None` for a key of another
/// setting.
#[must_use]
pub fn word_of(key: &str) -> Option<Validated<SpellWord>> {
    key.strip_prefix(DICTIONARY_PREFIX)
        .and_then(|word| Validated::<SpellWord>::parse(word).ok())
}

/// Why an add changed nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DictionaryRefusal {
    /// The dictionary holds [`MAX_DICTIONARY_WORDS`] already (`SETTINGS-070`).
    Full,
}

/// The words one reader added, in alphabetical order (`SETTINGS-069`).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PersonalDictionary(BTreeSet<Validated<SpellWord>>);

impl PersonalDictionary {
    /// Adds `word`. A word already in it changes nothing.
    ///
    /// # Errors
    /// [`DictionaryRefusal::Full`] past [`MAX_DICTIONARY_WORDS`], and the
    /// dictionary stays as it was (`SETTINGS-070`).
    pub fn insert(&mut self, word: Validated<SpellWord>) -> Result<(), DictionaryRefusal> {
        if !self.0.contains(&word) && !self.has_room() {
            return Err(DictionaryRefusal::Full);
        }
        self.0.insert(word);
        Ok(())
    }

    /// Whether one more word fits.
    #[must_use]
    pub fn has_room(&self) -> bool {
        Count::<DictionaryWords>::of(self.0.len()) < MAX_DICTIONARY_WORDS
    }

    /// Takes `word` out.
    pub fn remove(&mut self, word: &Validated<SpellWord>) {
        self.0.remove(word);
    }

    /// Whether the reader added this very word.
    #[must_use]
    pub fn contains(&self, word: &Validated<SpellWord>) -> bool {
        self.0.contains(word)
    }

    /// The words, in alphabetical order.
    pub fn iter(&self) -> impl Iterator<Item = &Validated<SpellWord>> {
        self.0.iter()
    }

    /// How many words it holds.
    #[must_use]
    pub fn len(&self) -> Count<DictionaryWords> {
        Count::of(self.0.len())
    }

    /// Whether it holds no word.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether `word` reads as known, as a Hunspell entry accepts it (the
    /// Prose spell-check spec, the personal dictionary). An entry in lower case accepts its capitalized
    /// and its upper-case forms; a capitalized entry its upper-case form.
    #[must_use]
    pub fn accepts(&self, word: &Validated<SpellWord>) -> bool {
        if self.0.contains(word) {
            return true;
        }
        let text = word.as_str();
        let mut chars = text.chars();
        let Some(first) = chars.next() else {
            return false;
        };
        let rest = chars.as_str();
        // A capitalized word: its entry in lower case.
        if first.is_uppercase() && !rest.chars().any(char::is_uppercase) {
            let lowered: String = first.to_lowercase().chain(rest.chars()).collect();
            if Validated::<SpellWord>::parse(lowered).is_ok_and(|entry| self.0.contains(&entry)) {
                return true;
            }
        }
        // A word in upper case: any entry whose upper case it is.
        let all_caps =
            text.chars().any(char::is_uppercase) && !text.chars().any(char::is_lowercase);
        all_caps
            && self
                .0
                .iter()
                .any(|entry| entry.as_str().to_uppercase() == text)
    }
}

impl FromIterator<Validated<SpellWord>> for PersonalDictionary {
    fn from_iter<I: IntoIterator<Item = Validated<SpellWord>>>(words: I) -> Self {
        let mut dictionary = Self::default();
        for word in words {
            // A stored dictionary past the cap keeps its first words: a
            // later release may raise the cap, and nothing is lost on disk.
            let _ = dictionary.insert(word);
        }
        dictionary
    }
}

/// The unit tests of the dictionary.
#[cfg(test)]
#[path = "dictionary_tests.rs"]
mod tests;
