//! The `mention` marks of a message body (`features/ambre-spec-murmure-mentions.md`).
//!
//! A mark carries a user identifier, or the channel identifier for an
//! `@channel` (`MURMURE-008`). It expands to nothing, so text typed beside
//! it stays out of the mention. The marks are the truth: nothing here parses
//! the text (`MURMURE-103`).

use crate::message::{Mention, MentionTarget, MessageDraft};
use ambre_core::id::{Channel, Id, User};
use ambre_core::index::{Pos, Span};
use ambre_core::{Char, Count, Members, char_len};
use loro::{LoroDoc, LoroText, LoroValue, TextDelta};

use crate::logic::document::schema::Mark;
use crate::logic::error::MurmureError;

use crate::logic::style;
use ambre_core::crdt::CrdtName as _;

/// The value a mark stores for `target`: the user, or the channel itself.
fn value_of(target: MentionTarget, channel: Id<Channel>) -> String {
    match target {
        MentionTarget::User(user) => user.to_string(),
        MentionTarget::Channel => channel.to_string(),
    }
}

/// What a stored mark names, or `None` for a value that names neither a user
/// nor this channel.
fn target_of(value: &LoroValue, channel: Id<Channel>) -> Option<MentionTarget> {
    let LoroValue::String(value) = value else {
        return None;
    };
    if **value == channel.to_string() {
        return Some(MentionTarget::Channel);
    }
    Id::<User>::parse_str(value).ok().map(MentionTarget::User)
}

/// Whether every range of `mentions` holds chars of `text`.
pub(crate) fn fits(mentions: &[Mention], text: &str) -> bool {
    let len = char_len(text).as_end();
    mentions
        .iter()
        .all(|m| !m.range.is_empty() && m.range.end <= len)
}

/// Mark each mention of `mentions` over `content` (`MURMURE-100`). The
/// caller checked them with [`fits`].
///
/// # Errors
/// [`MurmureError::Crdt`] when Loro refuses a mark.
pub(crate) fn write(
    doc: &LoroDoc,
    content: &LoroText,
    mentions: &[Mention],
    channel: Id<Channel>,
) -> Result<(), MurmureError> {
    if mentions.is_empty() {
        return Ok(());
    }
    style::configure(doc);
    for mention in mentions {
        content.mark(
            mention.range.to_usize_range(),
            Mark::Mention.as_str(),
            value_of(mention.target, channel),
        )?;
    }
    Ok(())
}

/// The mentions `content` carries, in text order (`MURMURE-103`). A read,
/// never a write (`MURMURE-152`).
pub(crate) fn read(content: &LoroText, channel: Id<Channel>) -> Vec<Mention> {
    let mut mentions = Vec::new();
    let mut at = Pos::<Char>::ZERO;
    for span in content.to_delta() {
        let TextDelta::Insert { insert, attributes } = span else {
            continue;
        };
        let len = char_len(&insert);
        let target = attributes
            .as_ref()
            .and_then(|attributes| attributes.get(Mark::Mention.as_str()))
            .and_then(|value| target_of(value, channel));
        if let Some(target) = target {
            mentions.push(Mention {
                target,
                range: Span::<Char>::from_len(at, len),
            });
        }
        at += len;
    }
    mentions
}

/// How many members a channel holds past which an `@channel` asks for
/// confirmation (`ambre-spec-budgets.md section 6`).
pub const CONFIRM_CHANNEL_PAST: Count<Members> = Count::<Members>::new(10);

/// What a draft needs before it is sent, read against the members of its
/// channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Screened {
    /// Send this draft. A mention of a user outside the channel is no mark
    /// in it: its text stays, and nobody is notified (`MURMURE-099`).
    Send(MessageDraft),
    /// The draft mentions the channel, which holds this many members, past
    /// [`CONFIRM_CHANNEL_PAST`]. Nothing is sent before the author confirms
    /// (`MURMURE-231`). The draft comes back to be held.
    Confirm {
        members: Count<Members>,
        draft: MessageDraft,
    },
}

/// Screen `draft` against `members`, the users of its channel. `None` before
/// the relay has listed them: every mention stays, and the relay still
/// routes nothing of the channel to a user outside it. `confirmed` says
/// whether the author confirmed an `@channel`.
pub fn screen(
    draft: MessageDraft,
    members: Option<&[Id<User>]>,
    confirmed: crate::message::Confirmation,
) -> Screened {
    let Some(members) = members else {
        return Screened::Send(draft);
    };
    let draft = members_only(draft, Some(members));
    let all = draft
        .mentions
        .iter()
        .any(|mention| mention.target == MentionTarget::Channel);
    if all
        && confirmed == crate::message::Confirmation::Unconfirmed
        && Count::<Members>::of(members.len()) > CONFIRM_CHANNEL_PAST
    {
        return Screened::Confirm {
            members: Count::<Members>::of(members.len()),
            draft,
        };
    }
    Screened::Send(draft)
}

/// `draft` with no mark for a user outside `members`: their text stays
/// (`MURMURE-099`). `None` before the relay has listed them keeps every
/// mention, as [`screen`] does.
pub fn members_only(mut draft: MessageDraft, members: Option<&[Id<User>]>) -> MessageDraft {
    if let Some(members) = members {
        draft.mentions.retain(|mention| match mention.target {
            MentionTarget::User(user) => members.contains(&user),
            MentionTarget::Channel => true,
        });
    }
    draft
}

/// Whether `mentions` names `me`, or the channel and so every member
/// (`MURMURE-233`).
pub(crate) fn names(mentions: &[Mention], me: Id<User>) -> bool {
    mentions.iter().any(|m| match m.target {
        MentionTarget::User(user) => user == me,
        MentionTarget::Channel => true,
    })
}
