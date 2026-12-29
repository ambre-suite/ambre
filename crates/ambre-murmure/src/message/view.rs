//! A message as the view draws it: its call, its thread head, its reactions,
//! and the matches of a search.

use super::{Attachment, Mention, MentionTarget, StyleMark};
use ambre_bus::Emoji;
use ambre_core::NarrowCount;
use ambre_core::id::{Channel, Document, Id, Message, Segment, User};
use ambre_core::index::{IdxVec, Len, Pos};
use ambre_core::{Authored, Instant};
use ambre_core::{Byte, Char, Count};

ambre_core::define_flag! {
    /// Whether the author edited the body of a message (`MURMURE-084`).
    pub enum Revision {
        /// The body as the author first sent it.
        Original,
        /// The author edited the body.
        Edited,
    }

    /// Whether the author deleted a message (`MURMURE-087`).
    pub enum Deletion {
        /// The message shows its body.
        Live,
        /// The author deleted the message: its body is empty.
        Deleted,
    }
}

/// One message as the view draws it. `Debug` prints the length of the body
/// alone, so a log of a message list or of a search carries none of it.
#[derive(Clone, PartialEq, Eq)]
pub struct MessageView {
    /// The identity the author's peer minted (`MURMURE-002`).
    pub id: Id<Message>,
    /// The user who wrote the message (`MURMURE-003`).
    pub author: Id<User>,
    /// The instant the author's peer stamped.
    pub ts: Instant<Authored>,
    /// The body, as plain text.
    pub text: String,
    /// The `mention` marks of the body, in text order (`MURMURE-103`).
    pub mentions: Vec<Mention>,
    /// The style marks of the body, in text order (`MURMURE-562`).
    pub styles: Vec<StyleMark>,
    /// The files it carries, in the order its author attached them. A
    /// deleted message carries none (`MURMURE-240`).
    pub attachments: Vec<Attachment>,
    /// One per emoji, in emoji order (`MURMURE-006`).
    pub reactions: Vec<Reaction>,
    /// What the channel announces, `None` for a message a member wrote. A
    /// notice has an empty body (`MURMURE-057`).
    pub notice: Option<Notice>,
    /// Whether the author edited the body (`MURMURE-084`).
    pub edited: Revision,
    /// Whether the author deleted the message (`MURMURE-087`).
    pub deleted: Deletion,
    /// The thread of replies to this message, `None` when it has no reply
    /// (`MURMURE-106`).
    pub thread: Option<ThreadHead>,
    /// The thread a reply also sent to the channel came from, `None` for
    /// any other message (`MURMURE-109`).
    pub also_in_thread: Option<Id<Document>>,
    /// The call a call message names, `None` for any other message
    /// (`MURMURE-408`).
    pub call: Option<CallView>,
}

/// Whether a member wrote the end of a call into its call message (`MURMURE-591`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallEnd {
    /// No member wrote it.
    Open,
    /// A member wrote it: the call ended.
    Written,
}

/// The call of a call message, as the view shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallView {
    /// The call the message names.
    pub call: Id<ambre_core::id::Call>,
    /// Whether its end is written in the message.
    pub end: CallEnd,
    /// Who is in the call, as the relay last answered, `None` until it answers
    /// (`MURMURE-409`). The view fills it; the document never holds it.
    pub members: Option<ambre_bus::CallMembers>,
}

impl CallView {
    /// Whether the call ended (`MURMURE-591`, `MURMURE-592`). The relay holds no state of it,
    /// or its end is written and the relay names no one in it. Any member of the channel
    /// writes an end key, in the call or not. So a roster with a seat in it outweighs every
    /// key (`MURMURE-910`, audit `W726`).
    pub fn has_ended(&self) -> bool {
        match &self.members {
            Some(ambre_bus::CallMembers::Gone) => true,
            Some(ambre_bus::CallMembers::Live(seated)) if !seated.is_empty() => false,
            _ => self.end == CallEnd::Written,
        }
    }
}

impl std::fmt::Debug for MessageView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MessageView")
            .field("id", &self.id)
            .field("author", &self.author)
            .field("ts", &self.ts)
            .field("text", &ambre_core::RedactedChars::of(&self.text))
            .field("mentions", &self.mentions)
            .field("styles", &self.styles)
            .field("attachments", &self.attachments)
            .field("reactions", &self.reactions)
            .field("notice", &self.notice)
            .field("edited", &self.edited)
            .field("deleted", &self.deleted)
            .field("thread", &self.thread)
            .field("also_in_thread", &self.also_in_thread)
            .field("call", &self.call)
            .finish()
    }
}

/// How many replies a thread holds, deleted ones aside.
pub enum Replies {}

impl NarrowCount for Replies {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ReplyCount");
}

/// How many pins a channel lists.
pub enum Pins {}

impl NarrowCount for Pins {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("PinCount");
}

/// One pin of a channel (`MURMURE-338`). It names its message and no word of
/// it. The segment is the one a view loads to show it (`MURMURE-345`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pin {
    /// The segment that holds the message.
    pub segment: Id<Segment>,
    /// The message.
    pub message: Id<Message>,
    /// When the member pinned it, by their clock.
    pub pinned_at: Instant<Authored>,
}

/// One pin as the list of pins shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinView {
    pub pin: Pin,
    pub shown: PinShown,
}

/// What the list shows of a pinned message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PinShown {
    /// Its segment is not read yet.
    Loading,
    /// Its segment could not be read.
    Unreadable,
    Message(Box<MessageView>),
}

/// How many segments a channel lists.
pub enum Segments {}

impl NarrowCount for Segments {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("SegmentCount");
}

/// What a root shows of its thread (`MURMURE-106`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadHead {
    /// The thread document its `thread` field names.
    pub document: Id<Document>,
    /// The replies the thread document holds, deleted ones aside. Zero
    /// until the document is held.
    pub replies: Count<Replies>,
    /// The author of the latest reply, `None` until the document is held.
    pub last_replier: Option<Id<User>>,
    /// Each member who replied, once, the latest replier first, up to four
    /// of them (`MURMURE-742`). Empty until the document is held.
    pub repliers: Vec<Id<User>>,
    /// When the latest reply was sent, `None` until the document is held.
    pub last_reply: Option<ambre_bus::Instant<ambre_bus::Authored>>,
}

/// An event of the channel itself, shown in its message list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    /// A member joins a direct message (`MURMURE-057`).
    MemberAdded {
        /// The member who joins.
        member: Id<User>,
    },
    /// The author of the message leaves a direct message (`MURMURE-989`). It
    /// names nobody else, so no member can write that another one left.
    MemberLeft,
}

impl MessageView {
    /// The body as the view shows it: each mention of a member reads as
    /// `@` and that member's current name (`MURMURE-098`). A name `name_of`
    /// does not know keeps the text the author typed.
    pub fn shown(
        &self,
        name_of: impl Fn(Id<User>) -> Option<ambre_core::Validated<ambre_core::DisplayName>>,
    ) -> String {
        self.shown_at(name_of).0
    }

    /// The body as [`shown`](Self::shown) writes it, and the byte of it
    /// where each char of the text starts, one past the last included. A
    /// char a name took the place of starts past that name (`MURMURE-565`).
    pub fn shown_at(
        &self,
        name_of: impl Fn(Id<User>) -> Option<ambre_core::Validated<ambre_core::DisplayName>>,
    ) -> (String, IdxVec<Char, Pos<Byte>>) {
        let mut shown = String::with_capacity(self.text.len());
        let mut bytes = IdxVec::<Char, _>::new();
        let mut at = Pos::<Char>::ZERO;
        // The mentions by the char they start at, so each char finds its own
        // in one lookup. A scan of every mention per char cost each paint the
        // chars times the mentions a peer wrote (audit `W476`).
        let mut starts: ambre_core::hash::HashMap<Pos<Char>, &Mention> =
            ambre_core::hash::HashMap::default();
        for m in &self.mentions {
            starts.entry(m.range.start).or_insert(m);
        }
        let chars = self.text.chars().enumerate();
        for (i, c) in chars.map(|(i, c)| (Len::<Char>::of(i).as_end(), c)) {
            if i < at {
                bytes.push(Pos::<Byte>::from_usize(shown.len()));
                continue;
            }
            bytes.push(Pos::<Byte>::from_usize(shown.len()));
            let mention = starts.get(&i).copied();
            let named = mention.and_then(|m| match m.target {
                MentionTarget::User(user) => name_of(user).map(|name| (m, name)),
                MentionTarget::Channel => None,
            });
            match named {
                Some((m, name)) => {
                    shown.push('@');
                    shown.push_str(name.as_str());
                    at = m.range.end;
                }
                None => shown.push(c),
            }
        }
        bytes.push(Pos::<Byte>::from_usize(shown.len()));
        (shown, bytes)
    }
}

/// The members who reacted to a message with one emoji.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reaction {
    pub emoji: Emoji,
    /// Each member once, in identifier order.
    pub users: Vec<Id<User>>,
}

/// One message a search found, with the segment that holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchMatch {
    pub segment: Id<Segment>,
    pub message: MessageView,
}

/// What a search found in one open channel, and which part of its history
/// it read (the Murmure search spec).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelMatches {
    pub channel_id: Id<Channel>,
    /// The segments searched: the ones the client holds, in list order.
    pub covered: Vec<Id<Segment>>,
    /// How many segments `meta` lists, searched or not.
    pub listed: Count<Segments>,
    /// The matches, segment by segment in list order, each segment's in
    /// message order.
    pub matches: Vec<SearchMatch>,
}
