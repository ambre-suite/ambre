//! The texts a search carries. A message search reads only what the client
//! holds. The relay answers a user search by address. A find walks a document,
//! and a counter ranks its matches.

use crate::index::{Axis, Circular, Len, Numbered, Pos, Shown};
use crate::{Redacted, Rule};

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

/// A match of one search, counted from zero in the order the search
/// reports its list.
#[derive(PartialEq, Eq)]
pub enum Match {}

impl Axis for Match {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Match");
}

/// The match a counter shows a reader: its index plus one, the "k" of "k/n".
impl Numbered for Match {
    type Number = Len<Match>;

    fn number_of(pos: Pos<Match>) -> Len<Match> {
        Len::through(pos)
    }
}

/// A counter shows the number of matches to a reader.
impl Shown for Match {}

/// The match cursor wraps: a step past the last match lands on the first.
impl Circular for Match {}

/// The query of a find, as the user typed it, never empty. An empty field
/// sends no query at all, which is how the panel clears its highlight
/// (`FIND-005`). `Debug` prints the length alone, so a log carries none of
/// the text, nor of the query that holds it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FindText(Redacted<String>);

impl FindText {
    /// The text as typed; `None` when it is empty.
    #[must_use]
    pub fn new(text: String) -> Option<Self> {
        (!text.is_empty()).then_some(Self(Redacted::new(text)))
    }

    /// The text as typed.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "search_tests.rs"]
mod tests;
