use super::*;

const SAMPLE: &str = r#"# The French words of the interface.
msgid ""
msgstr ""
"Content-Type: text/plain; charset=UTF-8\n"
"Language: fr\n"
"Plural-Forms: nplurals=2; plural=(n > 1);\n"

#: crates/ambre-trame/src/chrome/sort_dialog.rs
msgid "Close"
msgstr "Fermer"

msgctxt "distance"
msgid "Close"
msgstr "Proche"

msgid "A long "
"sentence"
msgstr "Une longue "
"phrase \"citée\""

#, fuzzy
msgid "Draft"
msgstr "Brouillon"

msgid "{count} item"
msgid_plural "{count} items"
msgstr[0] "{count} élément"
msgstr[1] "{count} éléments"
"#;

/// `SETTINGS-068`, `SETTINGS-069`: the reader takes the header, a context,
/// a continued string with its escapes, a fuzzy flag and a plural entry.
#[test]
fn the_catalogue_reads_every_form_of_an_entry() {
    let catalogue = parse(SAMPLE).expect("the sample reads");
    assert_eq!(catalogue.plural_forms.as_deref(), Some(FRENCH_PLURAL_FORMS));
    assert_eq!(catalogue.entries.len(), 5);
    assert_eq!(catalogue.entries[1].key(), "distance\u{4}Close");
    assert_eq!(catalogue.entries[2].english, "A long sentence");
    assert_eq!(
        catalogue.entries[2].french,
        ["Une longue phrase \"cit\u{e9}e\""]
    );
    assert!(catalogue.entries[3].fuzzy);
    assert_eq!(
        catalogue.entries[4].french,
        ["{count} \u{e9}l\u{e9}ment", "{count} \u{e9}l\u{e9}ments"]
    );
    assert_eq!(check(&catalogue), Ok(()));
    let (singles, plurals) = render(&catalogue);
    assert!(singles.contains("(\"Close\", \"Fermer\")"));
    assert!(
        !singles.contains("Brouillon"),
        "a fuzzy entry stays out of the table"
    );
    assert!(plurals.contains("\"{count} items\""));
}

/// `SETTINGS-069`: a header with another plural rule does not build.
#[test]
fn a_catalogue_with_another_plural_rule_is_refused() {
    let other = SAMPLE.replace("plural=(n > 1)", "plural=(n != 1)");
    let catalogue = parse(&other).expect("the sample reads");
    assert!(check(&catalogue).is_err());
}

/// `SETTINGS-068`: one key held twice, and a line the format does not
/// know, are refused.
#[test]
fn a_key_held_twice_and_an_unknown_line_are_refused() {
    let twice = format!("{SAMPLE}\nmsgid \"Close\"\nmsgstr \"Clore\"\n");
    assert!(check(&parse(&twice).expect("it reads")).is_err());
    assert!(parse("msgid \"a\"\nmsgfoo \"b\"\n").is_err());
    assert!(parse("msgid \"open\n").is_err());
}

/// `SETTINGS-068`: the French of a word must name the values its English
/// names, each hole as often and in any order. No hole holds a format spec.
#[test]
fn the_french_must_name_the_values_of_the_english() {
    let entry = |en: &str, fr: &str| {
        let text = format!("{SAMPLE}\nmsgid \"{en}\"\nmsgstr \"{fr}\"\n");
        check(&parse(&text).expect("it reads"))
    };
    assert_eq!(entry("{a} of {b}", "{b} sur {a}"), Ok(()));
    assert_eq!(
        entry("{{x}} and {}", "{} et {{y}}"),
        Ok(()),
        "a doubled brace is no hole"
    );
    assert!(entry("{a} of {b}", "{a} sur {c}").is_err());
    assert!(entry("{a}", "{a} {a}").is_err());
    assert!(
        entry("{a:.2}", "{a:.2}").is_err(),
        "a format spec never matches"
    );
    let plural = SAMPLE.replace(
        "msgstr[1] \"{count} \u{e9}l\u{e9}ments\"",
        "msgstr[1] \"\u{e9}l\u{e9}ments\"",
    );
    assert!(
        check(&parse(&plural).expect("it reads")).is_err(),
        "each plural form is checked"
    );
}
