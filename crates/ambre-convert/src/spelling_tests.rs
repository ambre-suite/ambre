use super::*;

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
fn each_dictionary_has_its_own_module() {
    assert_eq!(Dictionary::English.family(), ConverterFamily::SpellEn);
    assert_eq!(Dictionary::French.family(), ConverterFamily::SpellFr);
    let tag = |text: &str| Validated::<ambre_core::lang::LangTag>::parse(text).unwrap();
    assert_eq!(
        Dictionary::of_language(&tag("fr-CA")),
        Some(Dictionary::French)
    );
    assert_eq!(
        Dictionary::of_language(&tag("EN")),
        Some(Dictionary::English)
    );
    assert_eq!(Dictionary::of_language(&tag("de")), None);
}
