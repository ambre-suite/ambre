use super::*;
use crate::spelling::Dictionary;

fn words(texts: &[&str]) -> Vec<Validated<SpellWord>> {
    texts
        .iter()
        .map(|text| Validated::<SpellWord>::parse(*text).expect("a word"))
        .collect()
}

fn misspelled(dictionary: Dictionary, texts: &[&str]) -> Vec<usize> {
    check(&SpellCheck {
        dictionary,
        words: words(texts),
    })
    .expect("the host embeds both dictionaries")
    .into_iter()
    .map(Pos::to_usize)
    .collect()
}

/// An English check names the words the dictionary
/// does not know, an apostrophe of either form read as one.
#[test]
fn an_english_check_names_the_unknown_words() {
    assert_eq!(
        misspelled(
            Dictionary::English,
            &["The", "house", "recieve", "don't", "don\u{2019}t", "teh"]
        ),
        vec![2, 5]
    );
}

/// A French check names the words the dictionary does
/// not know, an elision included.
#[test]
fn a_french_check_names_the_unknown_words() {
    assert_eq!(
        misspelled(
            Dictionary::French,
            &[
                "maison",
                "maisn",
                "l'arbre",
                "l\u{2019}arbre",
                "\u{e9}taient"
            ]
        ),
        vec![1]
    );
}

/// A suggestion answers at most five corrections, the
/// right one among them.
#[test]
fn a_suggestion_answers_at_most_five_corrections() {
    for (dictionary, word, right) in [
        (Dictionary::English, "recieve", "receive"),
        (Dictionary::English, "helo", "hello"),
        (Dictionary::French, "maisn", "maison"),
    ] {
        let found = suggest(&SpellSuggest {
            dictionary,
            word: Validated::<SpellWord>::parse(word).expect("a word"),
        })
        .expect("the host embeds both dictionaries");
        assert!(
            ambre_core::Count::of(found.len()) <= MAX_SUGGESTIONS,
            "{word}: {}",
            found.len()
        );
        assert!(
            found.iter().any(|w| w.as_str() == right),
            "{word} offers {right}"
        );
    }
}
