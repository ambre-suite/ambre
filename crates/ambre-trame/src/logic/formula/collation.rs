//! The order of two texts a sheet shows (`TRAME-441`).
//!
//! The letters come first, then the accents, so `Émile` stands beside
//! `Emile`. The table is the one of Unicode, in the code: no browser and no
//! language changes it, and each peer reads one order.

use std::cmp::Ordering;

use icu_normalizer::DecomposingNormalizerBorrowed;

use super::text::{fold_char, fold_cmp};

/// The order of two texts whatever their case: their letters, then their
/// accents. A sort, a list of values and an approximate lookup share it.
pub(crate) fn collate(a: &str, b: &str) -> Ordering {
    // Plain letters alone need no table, and most cells hold no other.
    if a.is_ascii() && b.is_ascii() {
        let lower = |byte: u8| byte.to_ascii_lowercase();
        return a.bytes().map(lower).cmp(b.bytes().map(lower));
    }
    letters(accents(a))
        .cmp(letters(accents(b)))
        .then_with(|| accents(a).cmp(accents(b)))
}

/// The order a comparison reads: the one of a sort, where two texts are equal
/// only when `=` calls them so (`TRAME-444`). The two spellings of one accent
/// are two texts for `=`, and [`collate`] alone finds no order between them.
pub(crate) fn text_order(a: &str, b: &str) -> Ordering {
    collate(a, b).then_with(|| fold_cmp(a, b))
}

/// The order of two texts [`collate`] finds equal: a small letter before its
/// capital.
pub(crate) fn case_order(a: &str, b: &str) -> Ordering {
    a.chars()
        .map(char::is_uppercase)
        .cmp(b.chars().map(char::is_uppercase))
}

/// `text` with its case folded and each accent after its letter.
fn accents(text: &str) -> impl Iterator<Item = char> + '_ {
    decomposed(text.chars().flat_map(fold_char))
}

/// `text` with each accent after its letter, by the table of Unicode.
pub(crate) fn decomposed<I: Iterator<Item = char>>(text: I) -> impl Iterator<Item = char> {
    const NFD: DecomposingNormalizerBorrowed<'static> = DecomposingNormalizerBorrowed::new_nfd();
    NFD.normalize_iter(text)
}

/// The plain letters of a decomposed text.
pub(crate) fn letters(decomposed: impl Iterator<Item = char>) -> impl Iterator<Item = char> {
    decomposed
        .filter(|ch| !is_accent(*ch))
        .flat_map(base_letters)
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

#[cfg(test)]
#[path = "collation_tests.rs"]
mod tests;
