//! Murmure's channel types of the service plane. They are what the relay lists
//! of a channel, its members and its activity, which the Sync worker reads and
//! answers with (`features/ambre-spec-murmure-engine.md section 3`).
//!
//! Murmure's content vocabulary, the command a view sends to a channel and the
//! event the engine answers with, lives in `ambre-murmure` (`BUS-032`). What
//! stays here travels in `RestCommand` and `RestEvent`, so the worker builds
//! against it, and `Emoji`, which Toile shares.

use ambre_core::{Count, Recounts, Rule};
use serde::{Deserialize, Serialize};

use ambre_core::id::{Channel, Document, Id, Meta, Space, User};

use crate::{ChannelDocumentKind, Relay, Seq};
use ambre_core::NarrowCount;

/// One document a channel groups, as the relay lists it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelDocument {
    pub document_id: Id<Document>,
    pub kind: ChannelDocumentKind,
}

/// The relay's receipt of a thread link, as a root or an amendments document
/// of the channel holds it (`MURMURE-732`). A census refuses to erase a
/// thread whose receipt verifies (`SYNC-330`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkReceipt {
    pub thread: Id<Document>,
    pub signature: ambre_core::FixedBytes<ambre_core::Signature>,
}

/// Whether one document of a channel holds something past the caller's
/// read cursor. The relay answers a yes or no, never a count (`SRV-110`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentActivity {
    pub channel_id: Id<Channel>,
    pub document_id: Id<Document>,
    /// A segment or a thread. A thread counts its mentions alone.
    pub kind: ChannelDocumentKind,
    pub active: crate::Activity,
    /// The caller's own read cursor on the document: the sequence number it
    /// has read up to. The client counts against it once it holds the
    /// document.
    pub read: Seq<Relay>,
    /// The document's last number when the relay answered. A watch of a
    /// document the client never held resumes after it; nothing counts with
    /// it. `None` from a relay that predates it.
    pub last: Option<Seq<Relay>>,
}

/// Whether a channel holds something new, and how much once the client
/// knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelActivity {
    pub channel_id: Id<Channel>,
    /// The mark the sidebar shows before any count is known (`MURMURE-119`).
    pub active: crate::Activity,
    /// The new messages of the channel, once the loaded document gives the
    /// number (`MURMURE-120`). `None` while only the mark is known.
    pub unread: Option<Count<Unread>>,
    /// The new messages that name this user or the channel. A loaded
    /// document counts its marks, so a false summary does not stay
    /// (`MURMURE-104`). `None` while only the mark is known.
    pub mentions: Option<Count<Mentions>>,
}

/// How many messages a segment or a list holds, or how many a segment
/// holds before it asks to close.
pub enum Messages {}

impl NarrowCount for Messages {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("MessageCount");
}

/// How many messages past the reader's cursor mention them, or the channel
/// (`MURMURE-233`). A marker of its own beside [`Unread`].
pub enum Mentions {}

impl NarrowCount for Mentions {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("MentionCount");
}

/// Each message a count found that mentions a reader is one mention.
impl Recounts<Messages> for Mentions {}

/// Each update of a document's activity that named the reader, or every
/// member, is one mention.
impl Recounts<ambre_core::activity::MentionUpdates> for Mentions {}

/// Where a channel the user belongs to lives, as the relay lists it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChannelPlace {
    /// A public channel of the space: its catalogue lists it.
    Public(Id<Space>),
    /// A private channel of the space: only its members know it.
    Private(Id<Space>),
    /// A direct message, in no space.
    Direct,
}

impl ChannelPlace {
    /// The space that holds the channel, none for a direct message.
    #[must_use]
    pub const fn space(self) -> Option<Id<Space>> {
        match self {
            Self::Public(space) | Self::Private(space) => Some(space),
            Self::Direct => None,
        }
    }
}

/// One channel the user is a member of, answering
/// [`LogicCommand::ListMemberChannels`](crate::LogicCommand::ListMemberChannels).
/// Learning of it opens nothing (`MURMURE-475`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemberChannel {
    pub channel_id: Id<Channel>,
    pub place: ChannelPlace,
    /// The members the relay counts in the channel, routing metadata it
    /// holds anyway (`SRV-452`). None from a relay that counts none.
    pub members: Option<ambre_core::Count<ambre_core::Members>>,
}

/// The `meta` of a channel the user is a member of, as the relay's listing
/// names it. The Logic thread watches a channel it never opened through it
/// (the Murmure notifications spec).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelMeta {
    pub channel_id: Id<Channel>,
    pub meta: Id<Meta>,
    /// The last number the relay gave in `meta`, none from a relay that
    /// lists none. A watch resumes after it.
    pub last: Option<Seq<Relay>>,
    /// The live call of the channel as the listing named it, none for none (`CALL-162`).
    pub call: Option<Id<ambre_core::id::Call>>,
}

/// The name a channel not yet open shows, and the category it shows in, read
/// from what is sealed beside its `meta`. What its `meta` holds replaces both
/// once the channel opens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelName {
    pub channel_id: Id<Channel>,
    pub name: ambre_core::Validated<ambre_core::Name>,
    /// The category of its space a private channel shows in, if any.
    pub category: Option<Id<ambre_core::id::Category>>,
}

/// The display names of a direct message's other members, as the relay
/// lists them. The view composes a name from them for a direct message
/// nobody named, and never stores it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectPeers {
    pub channel_id: Id<Channel>,
    pub names: Vec<ambre_core::Validated<ambre_core::DisplayName>>,
    /// Those who left, once this user is alone in the direct message. `names`
    /// then names them. Empty while someone else is in it.
    pub left: Vec<Id<User>>,
}

/// A direct message that waits for this user's answer, as the relay lists
/// it (`MURMURE-901`). The relay serves no key of it before an accept, so it
/// names the people alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectRequest {
    pub channel_id: Id<Channel>,
    /// The member who added this user.
    pub from: Id<User>,
    /// The name the row shows: "X wants to message you".
    pub from_name: ambre_core::Validated<ambre_core::DisplayName>,
    /// The other members, this user and `from` left out.
    pub peers: Vec<ambre_core::Validated<ambre_core::DisplayName>>,
}

/// What this user answers to a direct message that asked them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DirectAnswer {
    /// Join the direct message: the relay then shares its `meta`.
    Accept,
    /// Leave it before joining: the relay deletes the row.
    Decline,
}

/// How the relay took an answer to a direct message request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AnswerOutcome {
    /// The relay took the answer.
    Done,
    /// The relay holds no request of this user there any more: another
    /// device answered it, or the channel is gone. The relay answers a 403.
    Gone,
    /// The answer did not reach the relay, or it failed there. The request
    /// stays, and the user may answer again.
    Failed,
}

/// Whether a member of a direct message answered its request (`SRV-445`).
/// The relay writes `accepted` or `pending`, and an older relay writes
/// none, which reads as accepted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Consent {
    /// The member is a member: they accepted, or were never asked.
    #[default]
    Accepted,
    /// The member was asked and has not answered yet.
    Pending,
}

/// How many messages of a channel are past the reader's cursor. A marker of
/// its own, so a count of mentions never takes its place.
pub enum Unread {}

impl NarrowCount for Unread {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("UnreadCount");
}

/// Each message a count found past a reader's cursor is one unread message.
impl Recounts<Messages> for Unread {}

/// Each content update of a document's activity is one unread message.
impl Recounts<ambre_core::activity::ContentUpdates> for Unread {}

pub use ambre_core::{Authored, Instant};

/// One emoji a member reacts with, as the view picked it. The engine
/// refuses a value that is not one emoji, and this type keeps the value
/// apart from free text. A table compiled into the client borrows its text,
/// so the table needs no allocation.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Emoji(std::borrow::Cow<'static, str>);

/// A peer writes the reaction key. Its Debug form is its length alone, as
/// the rest of the workspace prints a text a peer wrote (audit `W460`).
impl std::fmt::Debug for Emoji {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Emoji({} bytes)", self.0.len())
    }
}

impl Emoji {
    /// The emoji `glyph` spells, for a table compiled into the client.
    pub const fn from_static(glyph: &'static str) -> Self {
        Self(std::borrow::Cow::Borrowed(glyph))
    }

    /// The emoji, as its characters spell it.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for Emoji {
    fn from(text: &str) -> Self {
        Self(std::borrow::Cow::Owned(text.to_owned()))
    }
}

impl From<String> for Emoji {
    fn from(text: String) -> Self {
        Self(std::borrow::Cow::Owned(text))
    }
}

// A file's media type is shown and used to open the file, and never sent to
// the relay (`SYNC-053`). The three types live in `ambre-core`, which the
// relay's media routes share. A message names its file by the address the
// Sync worker gave it, read back through `Validated::<ContentHash>::parse`.
pub use ambre_core::{ContentHash, MediaType, Octets};

/// A channel key sealed under the key of its space (`MURMURE-157`).
///
/// The Logic thread holds it and never opens it: the space document lives
/// there, and no key material may reach it (`SYNC-039`). Only the Sync
/// worker, which holds the space key, seals and unseals it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SealedChannelKey(Vec<u8>);

impl SealedChannelKey {
    /// Wrap the sealed bytes the Sync worker produced.
    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// The catalogue form of one seal: the id of the space key that sealed
    /// it, the nonce, then the ciphertext and its tag.
    pub fn from_parts(
        key_id: ambre_core::FixedBytes<ambre_core::KeyId>,
        nonce: &ambre_core::FixedBytes<ambre_core::Nonce>,
        ciphertext: &ambre_core::Payload<ambre_core::Ciphertext>,
    ) -> Self {
        let mut bytes = Vec::new();
        key_id.push_to(&mut bytes);
        nonce.push_to(&mut bytes);
        bytes.extend_from_slice(ciphertext.as_bytes());
        Self(bytes)
    }

    /// The id of the space key that sealed it. `None` for bytes too short to
    /// name a key.
    pub fn key_id(&self) -> Option<ambre_core::FixedBytes<ambre_core::KeyId>> {
        ambre_core::FixedBytes::<ambre_core::KeyId>::split_from(&self.0).map(|(key_id, _)| key_id)
    }

    /// The parts [`Self::from_parts`] joined. `None` for bytes too short to
    /// hold a key id and a nonce.
    pub fn split(
        &self,
    ) -> Option<(
        ambre_core::FixedBytes<ambre_core::KeyId>,
        ambre_core::FixedBytes<ambre_core::Nonce>,
        ambre_core::Payload<ambre_core::Ciphertext>,
    )> {
        let (key_id, rest) = ambre_core::FixedBytes::<ambre_core::KeyId>::split_from(&self.0)?;
        let (nonce, ciphertext) = ambre_core::FixedBytes::<ambre_core::Nonce>::split_from(rest)?;
        Some((
            key_id,
            nonce,
            ambre_core::Payload::<ambre_core::Ciphertext>::new(ciphertext.to_vec()),
        ))
    }

    /// The sealed bytes, as the catalogue stores them.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

impl std::fmt::Debug for SealedChannelKey {
    // The length alone: a log line needs no ciphertext.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SealedChannelKey({} bytes)", self.0.len())
    }
}

/// The rule of the topic of a channel: a line of text under its name. The
/// name keeps it apart from the relay topic, a publish-subscribe address. A
/// `Validated<ChannelTopic>` holds one.
///
/// Never empty: a channel with no topic holds no topic at all, so the
/// catalogue stores an absent key rather than an empty string. A member typed
/// it, so `Debug` prints its length alone.
///
/// At most [`TOPIC_MAX_CHARS`] characters: the header shows it on one line.
pub enum ChannelTopic {}

/// The most characters of the topic of a channel, as for a name.
pub const TOPIC_MAX_CHARS: usize = ambre_core::NAME_MAX_CHARS;

impl Rule for ChannelTopic {
    type Error = &'static str;

    fn admit(text: String) -> Result<String, Self::Error> {
        if text.is_empty() {
            Err("a topic is never empty")
        } else if text.chars().count() > TOPIC_MAX_CHARS {
            Err("a topic is too long")
        } else {
            Ok(text)
        }
    }
}

/// A member of a direct message, other than this user, with the exchange key
/// the user confirmed for them (`ambre-spec-key-verification.md`).
///
/// The key is public. The Sync worker fetches the member's key again and
/// wraps the channel key only when the two match. So a key the relay swapped
/// in never receives a wrap.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectMember {
    pub user_id: Id<User>,
    pub exchange_pub_key: ambre_core::FixedBytes<ambre_core::ExchangePublicKey>,
}

/// The rule of the initials of a space mark: one or two letters or digits, kept in capitals
/// (`MURMURE-767`).
pub enum SpaceInitials {}

/// Why a text makes no initials of a space mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InitialsRefused {
    /// No letter and no digit.
    Empty,
    /// More than two letters or digits, or a character of another kind.
    Shape,
}

impl std::fmt::Display for InitialsRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Empty => "no letter or digit",
            Self::Shape => "more than two letters or digits",
        })
    }
}

impl Rule for SpaceInitials {
    type Error = InitialsRefused;

    fn admit(text: String) -> Result<String, InitialsRefused> {
        let kept: String = text.trim().chars().flat_map(char::to_uppercase).collect();
        let fits = kept.chars().all(char::is_alphanumeric);
        match kept.chars().count() {
            0 => Err(InitialsRefused::Empty),
            1 | 2 if fits => Ok(kept),
            _ => Err(InitialsRefused::Shape),
        }
    }
}

impl SpaceInitials {
    /// The initials a name of a space gives: the first letter of its first two words, or the
    /// first two letters of a single word. A name with no letter gives none.
    #[must_use]
    pub fn of_name(
        name: &ambre_core::Validated<ambre_core::Name>,
    ) -> Option<ambre_core::Validated<Self>> {
        let mut words = name
            .as_str()
            .split_whitespace()
            .map(|w| {
                w.chars()
                    .filter(|c| c.is_alphanumeric())
                    .collect::<String>()
            })
            .filter(|w| !w.is_empty());
        let letters: String = match (words.next(), words.next()) {
            (Some(first), Some(second)) => first
                .chars()
                .take(1)
                .chain(second.chars().take(1))
                .collect(),
            (Some(only), None) => only.chars().take(2).collect(),
            (None, _) => String::new(),
        };
        ambre_core::Validated::<Self>::parse(letters).ok()
    }
}

/// The colour of a space mark: one of the palette of the switcher (`MURMURE-767`). The
/// stylesheet holds each colour, so a theme never recolours a mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum SpaceColour {
    #[default]
    Amber,
    Brick,
    Rose,
    Violet,
    Blue,
    Ocean,
    Teal,
    Green,
    Ochre,
    Slate,
}

impl SpaceColour {
    /// Every colour, in the order of the palette.
    pub const ALL: [Self; 10] = [
        Self::Amber,
        Self::Brick,
        Self::Rose,
        Self::Violet,
        Self::Blue,
        Self::Ocean,
        Self::Teal,
        Self::Green,
        Self::Ochre,
        Self::Slate,
    ];

    /// The word the space document stores, and the stylesheet reads.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Amber => "amber",
            Self::Brick => "brick",
            Self::Rose => "rose",
            Self::Violet => "violet",
            Self::Blue => "blue",
            Self::Ocean => "ocean",
            Self::Teal => "teal",
            Self::Green => "green",
            Self::Ochre => "ochre",
            Self::Slate => "slate",
        }
    }

    /// The colour a stored word names, none for a word no build wrote.
    #[must_use]
    pub fn of_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.word() == word)
    }

    /// The colour of a space no mark names: one of the palette, the same on every device
    /// for one space.
    #[must_use]
    pub fn of_space(space: Id<Space>) -> Self {
        let sum = space
            .as_bytes()
            .iter()
            .fold(0_usize, |sum, byte| sum.wrapping_add(usize::from(*byte)));
        Self::ALL
            .get(sum % Self::ALL.len())
            .copied()
            .unwrap_or_default()
    }
}

/// The mark of a space: its initials on its colour, which the switcher shows before its name
/// (`MURMURE-754`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceMark {
    pub initials: ambre_core::Validated<SpaceInitials>,
    pub colour: SpaceColour,
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "murmure_tests.rs"]
mod tests;
