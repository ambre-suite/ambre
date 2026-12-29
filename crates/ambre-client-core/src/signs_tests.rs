use super::{KEPT, LastSigns, Sign};
use crate::settings::{SettingValue as _, SettingWord};

fn signs(text: &str) -> LastSigns {
    text.chars().filter_map(Sign::new).collect()
}

fn text(signs: LastSigns) -> String {
    signs.iter().map(Sign::get).collect()
}

/// A code names a sign with or without its `U+`, and a
/// word or a code with no sign names none.
#[test]
fn a_code_names_its_sign() {
    for code in ["00B0", "00b0", "U+00B0", "u+b0", " 00B0 "] {
        assert_eq!(Sign::of_code(code).map(Sign::get), Some('\u{b0}'), "{code}");
    }
    assert_eq!(Sign::of_code("1D11E").map(Sign::get), Some('\u{1d11e}'));
    for none in [
        "", "b0", "arrow", "U+", "U+D800", "110000", "0000001", "+0B0",
    ] {
        assert_eq!(Sign::of_code(none), None, "{none}");
    }
}

/// A character no text should hold is no sign.
#[test]
fn a_character_no_text_should_hold_is_no_sign() {
    for refused in [
        '\u{7}',
        '\t',
        '\u{85}',
        '\u{202e}',
        '\u{200b}',
        '\u{2028}',
        '\u{fffc}',
        '\u{fffe}',
        '\u{fdd0}',
        '\u{e000}',
        '\u{10ffff}',
    ] {
        assert_eq!(Sign::new(refused), None, "{refused:?}");
    }
    for taken in ['\u{a0}', '\u{202f}', '\u{301}', '\u{fffd}', '\u{1f600}'] {
        assert!(Sign::new(taken).is_some(), "{taken:?}");
    }
}

/// `SETTINGS-085`: the latest sign comes first, once, and the seventeenth
/// leaves.
#[test]
fn the_latest_sign_comes_first_and_the_oldest_leaves() {
    let sixteen = signs("abcdefghijklmnop");
    assert_eq!(sixteen.iter().count(), KEPT);
    let again = Sign::new('c').map(|c| text(sixteen.using(c)));
    assert_eq!(again.as_deref(), Some("cabdefghijklmnop"));
    let new = Sign::new('z').map(|z| text(sixteen.using(z)));
    assert_eq!(new.as_deref(), Some("zabcdefghijklmno"));
}

/// `SETTINGS-086`: the signs used before the account answered come before
/// the ones it kept.
#[test]
fn the_signs_of_the_page_come_before_those_of_the_account() {
    assert_eq!(text(signs("xb").over(signs("abc"))), "xbac");
    assert_eq!(text(signs("").over(signs("abc"))), "abc");
}

/// `SETTINGS-085`: the word gives the signs back. A longer word of a later
/// release, or one with a character that is no sign, reads without it.
#[test]
fn the_word_gives_the_signs_back() {
    let kept = signs("\u{b0}\u{a0}\u{2192}");
    assert_eq!(LastSigns::from_word(&kept.to_word()), Some(kept));
    let odd = SettingWord::new("a\u{7}ab\u{fffc}");
    assert_eq!(LastSigns::from_word(&odd), Some(signs("ab")));
    let long = SettingWord::new("abcdefghijklmnopqrs");
    assert_eq!(LastSigns::from_word(&long), Some(signs("abcdefghijklmnop")));
}
