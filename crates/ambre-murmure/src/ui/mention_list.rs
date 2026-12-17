//! The `@` list of the composer (the Murmure mentions spec).
//!
//! An `@` that starts a word opens the list, and what follows it up to the
//! caret filters it. `@channel` comes first, then the members of the channel
//! by name (`MURMURE-551`). A pick writes the name into the draft, and a
//! mention over it rides with the message (`MURMURE-552`).

use crate::message::MentionTarget;
use ambre_core::id::{Id, User};
use ambre_core::index::{Axis, Circular, IdxVec, Len, Pos};
use ambre_core::{Byte, Point, Px, View};

use crate::Region;

/// The word an `@channel` writes, after its `@`.
pub const AT_CHANNEL: &str = crate::message::CHANNEL_KEYWORD;

/// The place of an entry in the `@` list, `@channel` first.
#[derive(PartialEq, Eq)]
pub enum MentionEntry {}

impl Axis for MentionEntry {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Offer");
}

/// The arrow keys wrap the choice: past the last entry comes the first.
impl Circular for MentionEntry {}

/// One entry of the list: what a pick names, and the name it writes.
///
/// `Debug` prints the length of the name alone: a member chose it.
#[derive(Clone, PartialEq, Eq)]
pub struct Offer {
    pub target: MentionTarget,
    pub name: ambre_core::Validated<ambre_core::DisplayName>,
}

impl std::fmt::Debug for Offer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Offer")
            .field("target", &self.target)
            .field("name", &Len::<Byte>::of(self.name.as_str().len()))
            .finish()
    }
}

impl Offer {
    /// The text a pick writes over the query: `@` and the name.
    pub fn written(&self) -> String {
        format!("@{}", self.name.as_str())
    }

    /// The entry as the page draws it.
    pub fn shown(&self) -> ShownEntry {
        ShownEntry {
            written: self.written(),
            kind: match self.target {
                MentionTarget::Channel => EntryKind::Keyword,
                MentionTarget::User(_) => EntryKind::Member,
            },
        }
    }
}

/// One entry of an open list as the page draws it. It holds the text a pick
/// writes, and whether it is the keyword of the whole channel. The keyword takes an
/// icon of its own, apart from the members, so no member passes for it
/// (`MURMURE-900`, audit `W477`).
///
/// `Debug` prints the length of the text alone: it names a member.
#[derive(Clone, PartialEq, Eq)]
pub struct ShownEntry {
    pub written: String,
    pub kind: EntryKind,
}

/// What an entry of the `@` list names: the keyword of the whole channel, or
/// a member (`MURMURE-900`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Keyword,
    Member,
}

impl std::fmt::Debug for ShownEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShownEntry")
            .field("written", &Len::<Byte>::of(self.written.len()))
            .field("kind", &self.kind)
            .finish()
    }
}

/// What the page draws of an open list: the names, the one Enter picks, and
/// the caret it hangs from (`MURMURE-555`).
///
/// `Debug` counts the entries alone: each one names a member.
#[derive(Clone, PartialEq)]
pub struct MentionList {
    /// Each entry as the list shows it, `@channel` first.
    pub entries: IdxVec<MentionEntry, ShownEntry>,
    /// The entry Enter or Tab picks.
    pub chosen: Pos<MentionEntry>,
    /// The top-left of the caret, in pixels of the region's canvas.
    pub at: Point<Px<View>>,
    /// The region the list hangs from.
    pub region: Region,
}

impl std::fmt::Debug for MentionList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MentionList")
            .field("entries", &self.entries.len())
            .field("chosen", &self.chosen)
            .field("at", &self.at)
            .field("region", &self.region)
            .finish()
    }
}

/// The query an `@` opens before the byte `caret` of `text`: the offset of
/// its `@`, and what follows it. The `@` starts the text or follows a space,
/// and no space comes after it.
pub fn query_at(text: &str, caret: Pos<Byte>) -> Option<(Pos<Byte>, &str)> {
    let before = text.get(..caret.to_usize())?;
    let at = before.rfind(|c: char| c == '@' || c.is_whitespace())?;
    if !before[at..].starts_with('@') {
        return None;
    }
    let starts_word = before[..at]
        .chars()
        .next_back()
        .is_none_or(char::is_whitespace);
    starts_word.then(|| (Pos::<Byte>::from_usize(at), &before[at + 1..]))
}

/// Whether a word of `name` starts with `query`, case folded.
fn matches(name: &ambre_core::Validated<ambre_core::DisplayName>, query: &str) -> bool {
    let query = query.to_lowercase();
    name.as_str()
        .to_lowercase()
        .split_whitespace()
        .any(|word| word.starts_with(&query))
}

/// The entries `query` keeps: `@channel` first, then each member in name
/// order. `me` is never offered. A name another listed member holds, letter
/// case aside, shows the handle beside it (`MURMURE-897`, audit `W473`). So
/// does the name of the keyword, `channel` (`MURMURE-900`).
pub fn offers(
    query: &str,
    members: &[(Id<User>, ambre_core::Validated<ambre_core::DisplayName>)],
    me: Option<Id<User>>,
) -> Vec<Offer> {
    let mut kept: Vec<&(Id<User>, ambre_core::Validated<ambre_core::DisplayName>)> = members
        .iter()
        .filter(|(user, name)| Some(*user) != me && matches(name, query))
        .collect();
    kept.sort_by_cached_key(|(_, name)| name.as_str().to_lowercase());
    // The word is a valid display name, so the offer is always built; a
    // test holds it first in the list.
    let channel = AT_CHANNEL
        .starts_with(&query.to_lowercase())
        .then(|| ambre_core::Validated::<ambre_core::DisplayName>::parse(AT_CHANNEL).ok())
        .flatten()
        .map(|name| Offer {
            target: MentionTarget::Channel,
            name,
        });
    channel
        .into_iter()
        .chain(kept.into_iter().map(|(user, name)| {
            let shared = crate::message::is_keyword(name)
                || members
                    .iter()
                    .any(|(other, held)| other != user && crate::message::same_name(held, name));
            Offer {
                target: MentionTarget::User(*user),
                name: if shared {
                    ambre_core::attributed_label(user, Some(name))
                } else {
                    name.clone()
                },
            }
        }))
        .collect()
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "mention_list_tests.rs"]
mod tests;
