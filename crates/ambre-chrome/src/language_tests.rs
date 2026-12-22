use super::*;

fn tag(text: &str) -> DocumentLocale {
    DocumentLocale::parse(text).expect("a tag")
}

#[test]
fn a_french_tag_of_any_region_shows_french() {
    for text in ["fr", "fr-FR", "fr-CA", "FR-ch"] {
        assert_eq!(
            interface_locale(&tag(text), &DocumentLocale::NONE),
            Locale::Fr,
            "{text}"
        );
    }
}

#[test]
fn every_other_tag_shows_english() {
    for text in ["en", "en-GB", "de", "es", "frr"] {
        assert_eq!(
            interface_locale(&tag(text), &DocumentLocale::NONE),
            Locale::En,
            "{text}"
        );
    }
}

#[test]
fn a_tag_of_none_takes_the_browser_language() {
    let none = DocumentLocale::NONE;
    assert_eq!(interface_locale(&none, &tag("fr-BE")), Locale::Fr);
    assert_eq!(interface_locale(&none, &tag("en-US")), Locale::En);
    assert_eq!(interface_locale(&none, &none), Locale::En);
    // A stored choice wins over the browser.
    assert_eq!(interface_locale(&tag("en"), &tag("fr")), Locale::En);
}

#[test]
fn the_stored_tag_of_each_language_reads_back_as_that_language() {
    for locale in Locale::ALL {
        assert_eq!(interface_locale(&stored_tag(locale), &tag("de")), locale);
    }
}

/// `SETTINGS-043`: a label read in a reactive scope reads the new
/// language once the page changes it, with no other signal.
#[test]
fn a_label_read_in_a_reactive_scope_follows_a_new_language() {
    use leptos::prelude::{ArcMemo, Get};
    const BOLD: ambre_commands::TitleWords = ambre_commands::TitleWords {
        en: "Bold",
        fr: "Gras",
    };
    set_language(Locale::En);
    let label = ArcMemo::new(|_| BOLD.pick(&language()).into_string());
    assert_eq!(label.get(), "Bold");
    set_language(Locale::Fr);
    assert_eq!(label.get(), "Gras");
    set_language(Locale::En);
    assert_eq!(label.get(), "Bold");
}

#[test]
fn the_page_language_reads_back_what_was_set() {
    set_language(Locale::Fr);
    assert_eq!(language(), Locale::Fr);
    set_language(Locale::En);
    assert_eq!(language(), Locale::En);
}

/// `SETTINGS-077`: the picker lists the browser first, then each language
/// that ships, and the browser's names the language it shows.
#[test]
fn the_choices_list_the_browser_then_each_language() {
    assert_eq!(LanguageChoice::ALL[0], LanguageChoice::Browser);
    let fixed: Vec<Locale> = LanguageChoice::ALL[1..]
        .iter()
        .filter_map(|choice| match choice {
            LanguageChoice::Fixed(locale) => Some(*locale),
            LanguageChoice::Browser => None,
        })
        .collect();
    assert_eq!(fixed, Locale::ALL);
    set_language(Locale::En);
    assert_eq!(
        LanguageChoice::Browser.label(&tag("fr-CA")),
        "Language of the browser (Fran\u{e7}ais)"
    );
    set_language(Locale::Fr);
    assert_eq!(
        LanguageChoice::Browser.label(&tag("en-GB")),
        "Langue du navigateur (English)"
    );
    set_language(Locale::En);
}

/// `SETTINGS-078`, `SETTINGS-079`: the browser stores a tag of none, which
/// reads back as the browser and not as the language it resolves to.
#[test]
fn a_choice_stores_its_tag_and_reads_it_back() {
    for choice in LanguageChoice::ALL {
        assert_eq!(LanguageChoice::of_stored(&choice.stored()), choice);
    }
    assert_eq!(LanguageChoice::Browser.stored(), DocumentLocale::NONE);
    assert_eq!(LanguageChoice::Browser.shown(&tag("fr")), Locale::Fr);
    assert_eq!(
        LanguageChoice::of_stored(&tag("fr-BE")),
        LanguageChoice::Fixed(Locale::Fr)
    );
}
