use super::*;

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
