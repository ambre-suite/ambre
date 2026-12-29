//! The case of the letters of a text, by the rules of its language
//! (`features/ambre-spec-prose-letter-case.md section 3`).
//!
//! Everything here reads one text and writes nothing. The command cuts the
//! answer into writes, so a letter that keeps its case is never written.

use unicode_segmentation::UnicodeSegmentation;

use ambre_core::Validated;
use ambre_core::lang::LangTag;

use crate::message::LetterCase;

/// The languages with a rule of their own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum CaseRules {
    #[default]
    Common,
    /// Turkish and Azerbaijani: a dotted and a dotless I.
    Dotted,
    /// Dutch: `ij` opens a word as one letter.
    Dutch,
    /// Greek: capitals carry no tonos, but for the first letter of a word.
    Greek,
}

impl CaseRules {
    /// The rules of the language `tag` names, by its primary subtag.
    #[must_use]
    pub(crate) fn of_language(tag: &Validated<LangTag>) -> Self {
        match ambre_core::lang::primary_subtag(tag).as_str() {
            "tr" | "az" => Self::Dotted,
            "nl" => Self::Dutch,
            "el" => Self::Greek,
            _ => Self::Common,
        }
    }

    fn upper(self, c: char) -> String {
        match (self, c) {
            (Self::Dotted, 'i') => "İ".to_owned(),
            (Self::Greek, _) => c.to_uppercase().filter_map(without_tonos).collect(),
            _ => c.to_uppercase().collect(),
        }
    }

    fn lower(self, c: char, last: LastLetter) -> String {
        match (self, c) {
            (Self::Dotted, 'I') => "ı".to_owned(),
            (_, 'İ') => "i".to_owned(),
            (_, 'Σ') if last == LastLetter::Yes => "ς".to_owned(),
            _ => c.to_lowercase().collect(),
        }
    }

    /// The first letter of a word. A letter that becomes several takes one
    /// capital, as a sharp s gives `Ss`.
    fn capital(self, c: char) -> String {
        match (self, c) {
            (Self::Dotted, 'i') => return "İ".to_owned(),
            (_, 'ǆ' | 'ǅ' | 'Ǆ') => return "ǅ".to_owned(),
            (_, 'ǉ' | 'ǈ' | 'Ǉ') => return "ǈ".to_owned(),
            (_, 'ǌ' | 'ǋ' | 'Ǌ') => return "ǋ".to_owned(),
            (_, 'ǳ' | 'ǲ' | 'Ǳ') => return "ǲ".to_owned(),
            _ => {}
        }
        let mut upper = c.to_uppercase();
        let first = upper.next().into_iter();
        first.chain(upper.flat_map(char::to_lowercase)).collect()
    }
}

/// Whether a letter ends its word after another letter: a sigma has a form of
/// its own there.
#[derive(Clone, Copy, PartialEq, Eq)]
enum LastLetter {
    Yes,
    No,
}

/// A Greek capital with its tonos taken off. A tonos alone goes.
fn without_tonos(c: char) -> Option<char> {
    Some(match c {
        'Ά' => 'Α',
        'Έ' => 'Ε',
        'Ή' => 'Η',
        'Ί' => 'Ι',
        'Ό' => 'Ο',
        'Ύ' => 'Υ',
        'Ώ' => 'Ω',
        '\u{301}' => return None,
        c => c,
    })
}

/// What stands between a sentence and the next one, seen so far.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sentence {
    /// The next letter opens a sentence.
    Opens,
    /// Inside a sentence.
    Runs,
    /// A mark that ends a sentence stands before, with no space after it yet.
    Ended,
}

impl Sentence {
    /// The state after `c`. A dot inside a number or an address has no space
    /// after it, so it ends nothing.
    fn after(self, c: char) -> Self {
        match c {
            '.' | '!' | '?' | '\u{2026}' | '\u{3002}' | '\u{ff01}' | '\u{ff1f}' => Self::Ended,
            c if c.is_whitespace() && self == Self::Ended => Self::Opens,
            c if c.is_alphanumeric() => Self::Runs,
            _ => self,
        }
    }
}

/// Each character of `text` in `case`, one string per character.
///
/// The whole text is read, and the caller keeps what it wants to write. So a
/// selection that starts inside a word gives that word no second capital.
#[must_use]
pub(crate) fn letters(text: &str, case: LetterCase, rules: CaseRules) -> Vec<String> {
    let mut out = Vec::with_capacity(text.len());
    let mut sentence = Sentence::Opens;
    for word in text.split_word_bounds() {
        let chars: Vec<char> = word.chars().collect();
        // `ij` opens a Dutch word as one letter.
        let opens_pair =
            rules == CaseRules::Dutch && matches!(chars.as_slice(), ['i' | 'I', 'j' | 'J', ..]);
        let last_letter = chars.iter().rposition(|c| c.is_alphabetic());
        let mut capital = false;
        for (at, &c) in chars.iter().enumerate() {
            let last = if at > 0 && last_letter == Some(at) {
                LastLetter::Yes
            } else {
                LastLetter::No
            };
            let first = at == 0
                && match case {
                    LetterCase::Words => true,
                    LetterCase::Sentence => sentence == Sentence::Opens,
                    LetterCase::Lower | LetterCase::Upper => false,
                };
            capital = first || (capital && at == 1 && opens_pair);
            out.push(if case == LetterCase::Upper {
                rules.upper(c)
            } else if capital {
                rules.capital(c)
            } else {
                rules.lower(c, last)
            });
            sentence = sentence.after(c);
        }
    }
    out
}

/// The case the keys go to from `text`: capitals, then lower case, then one
/// capital per word. That capital is per sentence when `text` holds the end
/// of one.
///
/// `recased` gives `text` in a case. A case that would change nothing is
/// passed over, so a press always shows something. `None` when no case
/// changes `text`.
#[must_use]
pub(crate) fn next_case(
    text: &str,
    mut recased: impl FnMut(LetterCase) -> String,
) -> Option<LetterCase> {
    let mut sentence = Sentence::Runs;
    let holds_an_end = text.chars().any(|c| {
        sentence = sentence.after(c);
        sentence == Sentence::Opens
    });
    let capital = if holds_an_end {
        LetterCase::Sentence
    } else {
        LetterCase::Words
    };
    let round = [LetterCase::Upper, LetterCase::Lower, capital];
    let texts = round.map(&mut recased);
    let at = texts.iter().position(|cased| cased == text);
    let after = at.map_or(0, |at| at + 1);
    let mut steps = round
        .iter()
        .zip(&texts)
        .cycle()
        .skip(after)
        .take(round.len());
    steps.find_map(|(case, cased)| (cased != text).then_some(*case))
}

/// The unit tests of the `letter_case` module.
#[cfg(test)]
#[path = "letter_case_tests.rs"]
mod tests;
