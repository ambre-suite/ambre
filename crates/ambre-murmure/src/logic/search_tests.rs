use super::*;

/// The query `text` parses to, typed as a member types a search.
fn parse(text: &str) -> Option<Query> {
    Query::parse(
        &ambre_core::Validated::<ambre_core::SearchQuery>::parse(text.to_owned())
            .expect("not blank"),
    )
}

/// The debug form of a query counts its words, never a char of them.
#[test]
fn a_query_debugs_its_word_count_alone() {
    let query = parse("secret budget").expect("two words");
    let shown = format!("{query:?}");
    assert!(!shown.contains("secret"), "{shown}");
    assert!(shown.contains("words: 2"), "{shown}");
}

/// The words fold to lowercase without their diacritics, composed or
/// decomposed, so either spelling finds the other.
#[test]
fn a_query_matches_its_words_with_diacritics_folded() {
    let query = parse("Éte bud").expect("two words");
    assert!(query.matches("the budget for the été"));
    assert!(query.matches("ETE: BUDGET"));
    assert!(
        query.matches("e\u{0301}te\u{0301} budget"),
        "a decomposed accent"
    );
    assert!(!query.matches("the budget alone"), "every word is needed");
    assert!(!query.matches("debud ete"), "a word matches from its start");
    assert_eq!(fold("Œuvre Straße Łódź"), "oeuvre strasse lodz");
    assert_eq!(parse(" ,;! "), None, "no word, no query");
}

/// Past Latin-1, each script folds its precomposed letters to their base
/// and drops its combining marks. A Cyrillic letter of its own stays.
#[test]
fn every_script_folds_its_diacritics() {
    for (typed, folded) in [
        ("Tiếng Việt", "tieng viet"),
        ("nǚ lǜ", "nu lu"),
        ("Ἀθῆναι ὁδός", "αθηναι οδοσ"),
        ("Ελλάδα", "ελλαδα"),
        ("ёлка", "елка"),
        // Hebrew points and Arabic vowel signs, spelled by code point.
        ("ש\u{05C1}\u{05B8}לו\u{05B9}ם", "שלום"),
        ("ك\u{064E}ت\u{064E}ب\u{064E}", "كتب"),
        ("Ș ț", "s t"),
    ] {
        assert_eq!(fold(typed), folded, "{typed}");
    }
    assert_eq!(fold("йод"), "йод", "й is a letter, not an и");
    let query = parse("Ελλαδα").expect("a word");
    assert!(query.matches("η Ελλάδα"));
}
