//! Each form, read off the text a writer types key by key.

use super::Typography::{English, French};
use super::*;

/// `keys` typed one by one after `text`.
fn typed_after(language: Typography, text: &str, keys: &str) -> String {
    let block = BlockId {
        peer: ambre_core::PeerId::new(1),
        counter: ambre_core::OpCounter::new(0),
    };
    let mut before = Before::new(text.to_owned());
    for key in keys.chars() {
        let form = Key::of(key).and_then(|key| language.form(&before, key));
        before.push(key);
        if let Some(form) = form {
            let typed = form.replace(block, &mut before);
            assert!(typed.typed.ends_with(key));
        }
    }
    before.as_str().to_owned()
}

fn typed(language: Typography, keys: &str) -> String {
    typed_after(language, "", keys)
}

/// `PROSE-FEAT-461`, `PROSE-FEAT-462`: the French quotes and marks, with and
/// without the plain space of the writer.
#[test]
fn french_marks_take_their_no_break_space() {
    for (keys, want) in [
        ("dit \"oui\" ici", "dit \u{ab}\u{a0}oui\u{a0}\u{bb} ici"),
        ("dit \" oui \" ici", "dit \u{ab}\u{a0}oui\u{a0}\u{bb} ici"),
        ("\u{ab} oui \u{bb}", "\u{ab}\u{a0}oui\u{a0}\u{bb}"),
        ("\u{ab}oui\u{bb}", "\u{ab}\u{a0}oui\u{a0}\u{bb}"),
        ("l'\"or\"", "l\u{2019}\u{ab}\u{a0}or\u{a0}\u{bb}"),
        ("(\"or\")", "(\u{ab}\u{a0}or\u{a0}\u{bb})"),
        ("oui!", "oui\u{202f}!"),
        ("oui !", "oui\u{202f}!"),
        ("oui  ?", "oui\u{202f}?"),
        ("oui ;", "oui\u{202f};"),
        ("oui ?!", "oui\u{202f}?!"),
        ("oui !!!", "oui\u{202f}!!!"),
        ("oui :", "oui\u{a0}:"),
        ("oui: non", "oui\u{a0}: non"),
        ("\"oui\"!", "\u{ab}\u{a0}oui\u{a0}\u{bb}\u{202f}!"),
        ("\"oui!\"", "\u{ab}\u{a0}oui\u{202f}!\u{a0}\u{bb}"),
        ("(!)", "(!)"),
        ("!", "!"),
        (" !", " !"),
        ("oui\u{a0}!", "oui\u{a0}!"),
        ("\u{ab} oui\u{202f}\u{bb}", "\u{ab}\u{a0}oui\u{202f}\u{bb}"),
    ] {
        assert_eq!(typed(French, keys), want, "{keys:?}");
    }
    let at_break = |language: Typography, text: &str| {
        let form = language.at_break(&Before::new(text.to_owned()));
        form.map(|form| form.text)
    };
    assert_eq!(at_break(French, "oui:").as_deref(), Some("\u{a0}:"));
    assert_eq!(at_break(French, "http:/"), None);
    assert_eq!(at_break(French, "oui ::"), None);
    assert_eq!(at_break(English, "yes:"), None);
}

/// `PROSE-FEAT-463`: the English quotes, opening and closing.
#[test]
fn english_quotes_open_and_close() {
    for (keys, want) in [
        ("say \"yes\" now", "say \u{201c}yes\u{201d} now"),
        ("say 'yes' now", "say \u{2018}yes\u{2019} now"),
        ("\"'a' b\"", "\u{201c}\u{2018}a\u{2019} b\u{201d}"),
        ("\"b 'a'\"", "\u{201c}b \u{2018}a\u{2019}\u{201d}"),
        ("(\"a\")", "(\u{201c}a\u{201d})"),
        ("rock-\"n\"-roll", "rock-\u{201c}n\u{201d}-roll"),
        ("\"I was-\"", "\u{201c}I was-\u{201d}"),
        ("\"\"", "\u{201c}\u{201d}"),
        ("yes! no; so: why?", "yes! no; so: why?"),
    ] {
        assert_eq!(typed(English, keys), want, "{keys:?}");
    }
}

/// `PROSE-FEAT-464`: the apostrophe is curly in both languages.
#[test]
fn an_apostrophe_is_curly_in_both_languages() {
    assert_eq!(typed(English, "don't"), "don\u{2019}t");
    assert_eq!(
        typed(French, "aujourd'hui l'or"),
        "aujourd\u{2019}hui l\u{2019}or"
    );
}

/// `PROSE-FEAT-467`: an address, a time, and the feet and inches of a size.
#[test]
fn an_address_a_time_and_a_measure_keep_their_characters() {
    for keys in [
        "http://a.fr/b?c=d;e!f",
        "https://a.fr/l'or",
        "www.a.fr/b?c",
        "mailto:jo@a.fr?x",
        "jo@a.fr;",
        "12:30",
        "a::b",
        "C:\\d",
        "5'10\"",
        "12'30",
        "15\"",
    ] {
        assert_eq!(typed(French, keys), keys);
        assert_eq!(typed(English, keys), keys);
    }
    // The quote around an address is no part of it.
    assert_eq!(
        typed(English, "\"http://a.b\""),
        "\u{201c}http://a.b\u{201d}"
    );
    // A quote that is open closes after a digit.
    assert_eq!(typed(English, "\"in 1990\""), "\u{201c}in 1990\u{201d}");
}

/// `PROSE-FEAT-466`: the character an undo gave back stays, and the next keys
/// go on around it. A straight quote is closed by a straight one.
#[test]
fn a_character_given_back_is_never_changed_again() {
    for (text, keys, want) in [
        ("say \"", "yes\" now", "say \"yes\" now"),
        ("oui !", " non", "oui ! non"),
        ("oui :", " non", "oui : non"),
        ("oui: ", "non", "oui: non"),
        ("l'", "or", "l'or"),
        ("\u{ab}\u{a0} ", "a", "\u{ab}\u{a0} a"),
    ] {
        assert_eq!(typed_after(French, text, keys), want, "{text:?}");
    }
    assert_eq!(
        typed_after(English, "say \"", "yes\" now"),
        "say \"yes\" now"
    );
}

/// `PROSE-FEAT-465`: the language of a tag, and none for another.
#[test]
fn a_language_with_no_rule_has_no_form() {
    let of = |tag: &str| Typography::of_language(&Validated::<LangTag>::parse(tag).expect("a tag"));
    assert_eq!(of("fr-CA"), Some(French));
    assert_eq!(of("en-GB"), Some(English));
    assert_eq!(of("de"), None);
}
