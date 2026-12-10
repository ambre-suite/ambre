//! The spell checker of the two spelling modules
//! (`4-Prose/features/ambre-spec-prose-spell-check.md`).
//!
//! Each module embeds one Hunspell dictionary and parses it on its first
//! request. The parsed dictionary stays in the instance for the next ones, so
//! a check after the first costs a lookup per word. The converter thread
//! runs these requests, never the Logic thread.

use std::cell::OnceCell;

use ambre_core::index::Pos;
use ambre_core::{FileRefusal, Validated};

use crate::spelling::{
    CheckedWord, Dictionary, MAX_SUGGESTIONS, SpellCheck, SpellSuggest, SpellWord,
};

thread_local! {
    /// The parsed English dictionary, once the first request asked for it.
    #[cfg(feature = "spell_en")]
    static ENGLISH: OnceCell<Option<spellbook::Dictionary>> = const { OnceCell::new() };
    /// The parsed French dictionary, once the first request asked for it.
    #[cfg(feature = "spell_fr")]
    static FRENCH: OnceCell<Option<spellbook::Dictionary>> = const { OnceCell::new() };
}

/// Run `read` over the parsed `dictionary`.
///
/// # Errors
///
/// [`FileRefusal::NotCarried`] when this build embeds no such dictionary, or
/// when the embedded one does not parse.
fn with<T>(
    dictionary: Dictionary,
    read: impl FnOnce(&spellbook::Dictionary) -> T,
) -> Result<T, FileRefusal> {
    let parsed = |cell: &OnceCell<Option<spellbook::Dictionary>>, aff: &str, dic: &str| {
        cell.get_or_init(|| spellbook::Dictionary::new(aff, dic).ok())
            .as_ref()
            .map(read)
            .ok_or(FileRefusal::NotCarried)
    };
    match dictionary {
        #[cfg(feature = "spell_en")]
        Dictionary::English => ENGLISH.with(|cell| {
            parsed(
                cell,
                include_str!("../../dictionaries/en_US.aff"),
                include_str!("../../dictionaries/en_US.dic"),
            )
        }),
        #[cfg(feature = "spell_fr")]
        Dictionary::French => FRENCH.with(|cell| {
            parsed(
                cell,
                include_str!("../../dictionaries/fr.aff"),
                include_str!("../../dictionaries/fr.dic"),
            )
        }),
        #[cfg(not(all(feature = "spell_en", feature = "spell_fr")))]
        _ => Err(FileRefusal::NotCarried),
    }
}

/// The positions of the words of `check` its dictionary does not know.
///
/// # Errors
///
/// [`FileRefusal::NotCarried`] when this build embeds no such dictionary.
pub(super) fn check(check: &SpellCheck) -> Result<Vec<Pos<CheckedWord>>, FileRefusal> {
    with(check.dictionary, |dictionary| {
        check
            .words
            .iter()
            .enumerate()
            // A typographic apostrophe reads as the straight one, the form
            // both dictionaries list.
            .filter(|(_, word)| !dictionary.check(&word.as_str().replace('\u{2019}', "'")))
            .map(|(at, _)| Pos::<CheckedWord>::from_usize(at))
            .collect()
    })
}

/// At most [`MAX_SUGGESTIONS`] corrections of the word of `suggest`, best
/// first.
///
/// # Errors
///
/// [`FileRefusal::NotCarried`] when this build embeds no such dictionary.
pub(super) fn suggest(suggest: &SpellSuggest) -> Result<Vec<Validated<SpellWord>>, FileRefusal> {
    with(suggest.dictionary, |dictionary| {
        let mut found = Vec::new();
        dictionary.suggest(&suggest.word.as_str().replace('\u{2019}', "'"), &mut found);
        let mut kept = Vec::new();
        for word in found
            .into_iter()
            .filter_map(|w| Validated::<SpellWord>::parse(w).ok())
        {
            if ambre_core::Count::of(kept.len()) >= MAX_SUGGESTIONS {
                break;
            }
            kept.push(word);
        }
        kept
    })
}

/// The tests of the spelling engine.
#[cfg(test)]
#[path = "spell_tests.rs"]
mod tests;
