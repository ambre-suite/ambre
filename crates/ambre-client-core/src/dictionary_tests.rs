use super::*;

fn word(text: &str) -> Validated<SpellWord> {
    Validated::<SpellWord>::parse(text).expect("a word")
}

#[test]
fn a_word_is_short_and_holds_no_control_character() {
    assert!(Validated::<SpellWord>::parse("maison").is_ok());
    assert!(Validated::<SpellWord>::parse("he lo").is_ok());
    assert!(Validated::<SpellWord>::parse("").is_err());
    assert!(Validated::<SpellWord>::parse("a\tb").is_err());
    assert!(Validated::<SpellWord>::parse("x".repeat(64)).is_ok());
    assert!(Validated::<SpellWord>::parse("x".repeat(65)).is_err());
}

#[test]
fn each_word_takes_its_own_key_under_a_frozen_prefix() {
    assert_eq!(key_of(&word("ambre")), "dictionary.ambre");
    assert_eq!(key_of(&word("e.g")), "dictionary.e.g");
    assert_eq!(word_of("dictionary.e.g"), Some(word("e.g")));
    assert_eq!(word_of("dictionary."), None);
    assert_eq!(word_of("ruler"), None);
    assert_ne!(key_of(&word("ambre")), key_of(&word("Ambre")));
    // No setting of the catalogue sits under the prefix.
    assert!(
        crate::settings::catalogue::ALL
            .iter()
            .all(|entry| !entry.key.as_str().starts_with(DICTIONARY_PREFIX))
    );
    assert_eq!(
        DictionaryEntry::from_word(&DictionaryEntry::Added.to_word()),
        DictionaryEntry::Added
    );
    assert_eq!(
        DictionaryEntry::from_word(&SettingWord::new("later")),
        DictionaryEntry::Removed
    );
}

#[test]
fn a_word_accepts_its_capitalized_and_upper_case_forms() {
    let dictionary: PersonalDictionary = [word("ambre"), word("Lyon"), word("iPhone")]
        .into_iter()
        .collect();
    for known in [
        "ambre", "Ambre", "AMBRE", "Lyon", "LYON", "iPhone", "IPHONE",
    ] {
        assert!(dictionary.accepts(&word(known)), "{known}");
    }
    for unknown in ["aMBRE", "lyon", "IPhone", "iphone", "ambres"] {
        assert!(!dictionary.accepts(&word(unknown)), "{unknown}");
    }
    let french: PersonalDictionary = [word("\u{e9}t\u{e9}")].into_iter().collect();
    assert!(french.accepts(&word("\u{c9}t\u{e9}")));
    assert!(french.accepts(&word("\u{c9}T\u{c9}")));
}

#[test]
fn an_add_past_the_cap_changes_nothing() {
    let mut dictionary = PersonalDictionary::default();
    for at in 0..MAX_DICTIONARY_WORDS.get() {
        assert_eq!(dictionary.insert(word(&format!("w{at}"))), Ok(()));
    }
    let full = dictionary.clone();
    assert_eq!(
        dictionary.insert(word("one-more")),
        Err(DictionaryRefusal::Full)
    );
    assert_eq!(dictionary, full);
    // A word already in it is no new word.
    assert_eq!(dictionary.insert(word("w0")), Ok(()));
    assert_eq!(dictionary.len(), MAX_DICTIONARY_WORDS);
    dictionary.remove(&word("w0"));
    assert_eq!(dictionary.insert(word("one-more")), Ok(()));
}
