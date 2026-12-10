//! A language tag, as a document names the language its content is in.

use crate::{Rule, Validated};

/// The rule of a well-formed BCP 47 language tag: `en`, `fr-CA`,
/// `zh-Hant-TW`. A `Validated<LangTag>` holds one.
///
/// The check is RFC 5646's shape, not its registry. Subtags hold one to eight
/// ASCII letters and digits and are joined by `-`. The first holds two to
/// eight letters, or is the `x` or `i` prefix. A tag that passes may still
/// name no language anybody speaks; a text that fails is no tag at all. The
/// rule keeps the tag as written.
pub enum LangTag {}

/// A text that is no well-formed language tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("a language tag has the shape of RFC 5646")]
pub struct NotALangTag;

impl Rule for LangTag {
    type Error = NotALangTag;

    const LOGGED_AS: Option<&'static str> = Some("LangTag");

    fn admit(text: String) -> Result<String, NotALangTag> {
        if is_lang_tag(&text) {
            Ok(text)
        } else {
            Err(NotALangTag)
        }
    }
}

/// Whether `text` has the shape of RFC 5646.
fn is_lang_tag(text: &str) -> bool {
    let mut subtags = text.split('-');
    let Some(primary) = subtags.next() else {
        return false;
    };
    let prefix = primary.eq_ignore_ascii_case("x") || primary.eq_ignore_ascii_case("i");
    let language =
        (2..=8).contains(&primary.len()) && primary.bytes().all(|byte| byte.is_ascii_alphabetic());
    if !(language || prefix) {
        return false;
    }
    let mut rest = 0_usize;
    for subtag in subtags {
        if !(1..=8).contains(&subtag.len())
            || !subtag.bytes().all(|byte| byte.is_ascii_alphanumeric())
        {
            return false;
        }
        rest += 1;
    }
    // A bare `x` or `i` is a prefix with nothing after it.
    !(prefix && rest == 0)
}

/// The primary language subtag of `tag`, lowercased: `fr` for `fr-CA`.
#[must_use]
pub fn primary_subtag(tag: &Validated<LangTag>) -> String {
    tag.as_str()
        .split('-')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "lang_tests.rs"]
mod tests;
