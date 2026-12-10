//! The texts a search carries: a message search, which reads only what the
//! client holds, and a user search by address, which the relay answers.

use crate::Rule;

/// The rule of the text of a message search, as typed, holding at least one
/// character that is not white space. The box sends no search for a blank
/// text. A `Validated<SearchQuery>` holds one, and the rule keeps the text as
/// typed. `Debug` prints the length alone, so a log carries none of the text.
pub enum SearchQuery {}

impl Rule for SearchQuery {
    type Error = &'static str;

    fn admit(text: String) -> Result<String, Self::Error> {
        if text.trim().is_empty() {
            Err("a search is never blank")
        } else {
            Ok(text)
        }
    }
}

/// The rule of the text a user search carries: two characters at least once
/// trimmed. The relay answers only the account whose whole address equals the
/// text, in any case (`SRV-280`), so a fragment lists nobody. A
/// `Validated<UserSearch>` holds one, and the rule keeps the trimmed text.
/// `Debug` prints the length alone.
pub enum UserSearch {}

impl Rule for UserSearch {
    type Error = &'static str;

    fn admit(text: String) -> Result<String, Self::Error> {
        let trimmed = text.trim();
        if trimmed.chars().count() < 2 {
            Err("a user search holds at least two characters")
        } else if trimmed.len() == text.len() {
            Ok(text)
        } else {
            Ok(trimmed.to_owned())
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "search_tests.rs"]
mod tests;
