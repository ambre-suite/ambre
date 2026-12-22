//! The personal dictionary in the settings document: one entry per word,
//! under a key of its own (`SETTINGS-071`).

use ambre_client_core::dictionary::{self, DictionaryEntry};
use ambre_client_core::{PersonalDictionary, SettingWord, SpellWord};
use ambre_core::Validated;
use loro::LoroValue;

use super::{SettingsDoc, SettingsKind, SettingsRefusal};

impl SettingsDoc {
    /// Adds a word to the personal dictionary. A full dictionary takes no
    /// new word (`SETTINGS-072`).
    pub(super) fn add_word(&mut self, word: &Validated<SpellWord>) -> Result<(), SettingsRefusal> {
        let dictionary = self.dictionary();
        if !dictionary.contains(word) && !dictionary.has_room() {
            return Ok(());
        }
        self.write_word(word, DictionaryEntry::Added)
    }

    /// Writes the entry of one word of the personal dictionary, under a key
    /// of its own (`SETTINGS-071`).
    pub(super) fn write_word(
        &mut self,
        word: &Validated<SpellWord>,
        entry: DictionaryEntry,
    ) -> Result<(), SettingsRefusal> {
        if self.kind() != SettingsKind::Settings {
            return Err(SettingsRefusal::Foreign);
        }
        self.doc
            .get_map(dictionary::DICTIONARY_SECTION.word())
            .insert(&dictionary::key_of(word), entry.to_word().as_str())
            .map_err(|_| SettingsRefusal::Foreign)?;
        Ok(())
    }

    /// The words of the personal dictionary: each key under the prefix whose
    /// entry reads `added` (`SETTINGS-071`).
    #[must_use]
    pub fn dictionary(&self) -> PersonalDictionary {
        let mut words = Vec::new();
        if self.kind() != SettingsKind::Settings {
            return PersonalDictionary::default();
        }
        self.doc
            .get_map(dictionary::DICTIONARY_SECTION.word())
            .for_each(|key, value| {
                let (Some(word), loro::ValueOrContainer::Value(LoroValue::String(stored))) =
                    (dictionary::word_of(key), value)
                else {
                    return;
                };
                if DictionaryEntry::from_word(&SettingWord::new(stored.as_str()))
                    == DictionaryEntry::Added
                {
                    words.push(word);
                }
            });
        words.sort_unstable();
        words.into_iter().collect()
    }
}
