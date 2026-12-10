//! The message list as the view draws it (the Murmure message list spec).
//!
//! What the Logic thread sends, folded into the rows a canvas paints. It
//! holds the messages of each channel and each thread, in order, and the
//! header and the words of each row. Pure, so the host tests hold it. The painter in
//! `paint` lays the rows out and draws them.

use ambre_core::Count;
use ambre_core::index::{Axis, IdxVec, Len, Pos, Span};
use std::collections::{HashMap, HashSet, VecDeque};

use crate::message::CallView;
use crate::message::{
    Attachment, Deletion, MessageView, MurmureCommand, MurmureEvent, Notice, Reaction, Revision,
    TextStyle, Unreadable,
};
use crate::message::{LogicCommand, UiEvent};
use ambre_bus::{Authored, CallMembers, Instant};
use ambre_core::id::{self, Channel, Document, Id, Message, User};
use ambre_core::{Byte, Char, Px, View};

use ambre_bus::Messages;
use ambre_core::Flag as _;
use ambre_core::{Ms, TimeSpan};

/// A row of a message list, counted from zero at the oldest. A key
/// outlives a load above, where a row does not.
#[derive(PartialEq, Eq)]
pub enum ListRow {}

impl Axis for ListRow {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ListRow");
}

/// The row `key` names among `keys`, `None` once it left the list.
pub fn row_of(keys: &IdxVec<ListRow, RowKey>, key: RowKey) -> Option<Pos<ListRow>> {
    keys.iter_enumerated()
        .find(|&(_, k)| *k == key)
        .map(|(row, _)| row)
}

/// Consecutive messages of one author inside this span share one header:
/// the grouping row of `ambre-spec-budgets.md section 8`.
pub const GROUP_SPAN: TimeSpan<Ms> = TimeSpan::<Ms>::new(5 * 60 * 1000);

/// What a deleted message shows in place of its body (`MURMURE-185`).
pub const DELETED: ambre_commands::TitleWords = ambre_commands::words!(
    "This message was deleted.",
    "Ce message a \u{e9}t\u{e9} supprim\u{e9}."
);

/// What follows the body of an edited message (`MURMURE-186`).
pub const EDITED: &str = "(edited)";

/// What the line above the first unread message reads (`MURMURE-184`,
/// `MURMURE-750`).
pub const UNREAD_LINE: ambre_commands::TitleWords = ambre_commands::words!("New", "Nouveau");

/// What the line under a reply also sent to the channel reads
/// (`MURMURE-532`).
pub const FROM_THREAD: ambre_commands::TitleWords =
    ambre_commands::words!("Replied in a thread", "A r\u{e9}pondu dans un fil");

/// What the control of a list read higher up reads (`MURMURE-505`).
pub const JUMP_TO_LATEST: ambre_commands::TitleWords =
    ambre_commands::words!("Jump to latest", "Aller au plus r\u{e9}cent");

/// What a screen reader hears when that control shows (`MURMURE-509`).
pub const JUMP_HINT: ambre_commands::TitleWords = ambre_commands::words!(
    "Newer messages below. Press End to jump to latest.",
    "Messages plus r\u{e9}cents en dessous. Appuyez sur Fin pour aller au plus r\u{e9}cent."
);

/// The name a member shows before the view knows theirs.
pub const UNKNOWN_MEMBER: ambre_commands::TitleWords =
    ambre_commands::words!("A member", "Un membre");

/// What a call message says while its call runs, before who is in it.
pub const CALL_LIVE: ambre_commands::TitleWords =
    ambre_commands::words!("Call in progress", "Appel en cours");

/// What a call message says once its call ended (`MURMURE-592`).
pub const CALL_ENDED: ambre_commands::TitleWords =
    ambre_commands::words!("Call ended", "Appel termin\u{e9}");

/// The messages of one channel or one thread, in the order the list shows
/// them: oldest at the top (`MURMURE-182`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MessageList {
    /// The segments, oldest first, each one's messages in its own order.
    segments: Vec<Segment>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Segment {
    id: Id<id::Segment>,
    messages: Vec<MessageView>,
    /// The band that stands for the segment while it could not open
    /// (`MURMURE-218`). Its messages, once they arrive, take its place.
    band: Option<Band>,
}

impl Segment {
    /// The time the segment starts at, which places it in the list.
    fn start(&self) -> Option<Instant<Authored>> {
        self.band
            .map(|b| b.from)
            .or_else(|| self.messages.first().map(|m| m.ts))
    }
}

/// A segment that could not open, shown as one row (`MURMURE-218`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Band {
    pub cause: Unreadable,
    pub from: Instant<Authored>,
    /// The start of the next segment: `None` when none is listed after it.
    pub to: Option<Instant<Authored>>,
}

/// What a band names when the keys of its segment never reached this
/// device (`MURMURE-218`).
pub const BAND_KEYS: ambre_commands::TitleWords = ambre_commands::words!(
    "the keys for these messages have not reached this device.",
    "les cl\u{e9}s de ces messages ne sont pas encore arriv\u{e9}es sur cet appareil."
);

/// What a band names when its segment opened under its key and failed
/// its check (`MURMURE-220`).
pub const BAND_DAMAGED: ambre_commands::TitleWords = ambre_commands::words!(
    "these messages could not be verified.",
    "ces messages n'ont pas pu \u{ea}tre v\u{e9}rifi\u{e9}s."
);

/// The remedy a band names for a cause that asking again may clear.
pub const BAND_RETRY: ambre_commands::TitleWords = ambre_commands::words!(
    "Click, tap or press Enter to try again.",
    "Cliquez, touchez ou appuyez sur Entr\u{e9}e pour r\u{e9}essayer."
);

impl Band {
    /// Whether asking again may clear its cause (`MURMURE-513`). A segment
    /// before the history boundary stays closed to this member.
    pub fn retries(&self) -> bool {
        self.cause != Unreadable::BeforeHistoryBoundary
    }
}

impl MessageList {
    /// Take the new or changed messages of `segment`, as
    /// [`MurmureEvent::Messages`] carries them.
    ///
    /// A message the list holds is replaced in place, and one it holds under
    /// another segment moves to `segment`. A new one comes after the messages
    /// of its segment. A segment the list does not hold takes its place by
    /// the time of its first message, so an older one lands above.
    pub fn absorb(&mut self, segment: Id<id::Segment>, messages: Vec<MessageView>) {
        let Some(first) = messages.first() else {
            return;
        };
        let first = first.ts;
        let incoming: HashSet<Id<Message>> = messages.iter().map(|m| m.id).collect();
        for other in self.segments.iter_mut().filter(|s| s.id != segment) {
            other.messages.retain(|m| !incoming.contains(&m.id));
        }
        self.segments
            .retain(|s| !s.messages.is_empty() || s.band.is_some());
        let at = self.place(segment, first);
        let Some(held) = self.segments.get_mut(at).map(|s| {
            s.band = None;
            &mut s.messages
        }) else {
            return;
        };
        let mut index: HashMap<Id<Message>, usize> =
            held.iter().enumerate().map(|(i, m)| (m.id, i)).collect();
        for message in messages {
            match index.get(&message.id).and_then(|&i| held.get_mut(i)) {
                Some(slot) => *slot = message,
                None => {
                    index.insert(message.id, held.len());
                    held.push(message);
                }
            }
        }
    }

    /// Show who is in `call` on each call message that names it, as the relay answered
    /// (`MURMURE-409`). Answers whether a message changed.
    pub fn show_call(&mut self, call: Id<ambre_core::id::Call>, members: &CallMembers) -> bool {
        let mut changed = false;
        let views = self
            .segments
            .iter_mut()
            .flat_map(|s| s.messages.iter_mut())
            .filter_map(|m| m.call.as_mut())
            .filter(|view| view.call == call);
        for view in views {
            if view.members.as_ref() != Some(members) {
                view.members = Some(members.clone());
                changed = true;
            }
        }
        changed
    }

    /// Show `segment`, which could not open, as one band (`MURMURE-218`).
    /// A segment whose messages the list holds keeps them.
    pub fn unreadable(&mut self, segment: Id<id::Segment>, band: Band) {
        let at = self.place(segment, band.from);
        if let Some(held) = self.segments.get_mut(at)
            && held.messages.is_empty()
        {
            held.band = Some(band);
        }
    }

    /// Where `segment` sits: where the list holds it, or a new empty slot
    /// placed by `start`, so an older segment lands above.
    fn place(&mut self, segment: Id<id::Segment>, start: Instant<Authored>) -> usize {
        if let Some(at) = self.segments.iter().position(|s| s.id == segment) {
            return at;
        }
        let at = self
            .segments
            .iter()
            .position(|s| s.start().is_some_and(|ts| ts > start))
            .unwrap_or(self.segments.len());
        self.segments.insert(
            at,
            Segment {
                id: segment,
                messages: Vec::new(),
                band: None,
            },
        );
        at
    }

    /// How many messages the list holds.
    pub fn len(&self) -> Count<Messages> {
        Count::<Messages>::of(self.segments.iter().map(|s| s.messages.len()).sum())
    }

    /// The rows the list draws: a row per message and per band. A capacity,
    /// so a paint allocates once.
    fn row_capacity(&self) -> Len<ListRow> {
        Len::<ListRow>::of(
            self.segments
                .iter()
                .map(|s| s.messages.len() + usize::from(s.band.is_some()))
                .sum(),
        )
    }

    /// Whether the list holds no message.
    pub fn is_empty(&self) -> bool {
        self.segments.is_empty()
    }

    /// The newest message, at the bottom of the list.
    pub fn latest(&self) -> Option<&MessageView> {
        self.segments.iter().rev().find_map(|s| s.messages.last())
    }

    /// The oldest segment the list holds, read or shown as a band. The one
    /// before it is the next to load (`MURMURE-191`).
    pub fn oldest_segment(&self) -> Option<Id<id::Segment>> {
        self.segments.first().map(|s| s.id)
    }

    /// The message `message` of the list, `None` when no loaded segment
    /// holds it.
    pub fn message(&self, message: Id<Message>) -> Option<&MessageView> {
        self.segments
            .iter()
            .flat_map(|segment| &segment.messages)
            .find(|m| m.id == message)
    }

    /// The segment that holds `message`, `None` when the list holds no such
    /// message.
    pub fn segment_of(&self, message: Id<Message>) -> Option<Id<id::Segment>> {
        self.segments
            .iter()
            .find(|s| s.messages.iter().any(|m| m.id == message))
            .map(|s| s.id)
    }

    /// What names each row, in the order of [`MessageList::rows`]. A key
    /// outlives a load above, where an index does not (`MURMURE-192`).
    pub fn keys(&self) -> IdxVec<ListRow, RowKey> {
        let mut keys = Vec::with_capacity(self.row_capacity().to_usize());
        for segment in &self.segments {
            if segment.band.is_some() {
                keys.push(RowKey::Band(segment.id));
            }
            keys.extend(segment.messages.iter().map(|m| RowKey::Message(m.id)));
        }
        IdxVec::<ListRow, _>::from(keys)
    }

    /// The rows, oldest first, each message marked with whether it opens a
    /// group under a header of its own (`MURMURE-183`). A band is one row,
    /// and the message after it opens a group.
    pub fn rows(&self) -> IdxVec<ListRow, Row<'_>> {
        let mut rows = Vec::with_capacity(self.row_capacity().to_usize());
        let mut previous: Option<&MessageView> = None;
        for segment in &self.segments {
            if let Some(band) = &segment.band {
                rows.push(Row::Band(band));
                previous = None;
            }
            for message in &segment.messages {
                let opens =
                    message.notice.is_none() && previous.is_none_or(|p| !grouped(p, message));
                let header = if opens { Header::Opens } else { Header::Joined };
                rows.push(Row::Message { message, header });
                previous = Some(message);
            }
        }
        IdxVec::<ListRow, _>::from(rows)
    }
}

/// Whether `next` joins the group of `previous`: one author, no notice
/// between, and inside the grouping span. A clock that runs back keeps the
/// group.
fn grouped(previous: &MessageView, next: &MessageView) -> bool {
    previous.author == next.author
        && previous.notice.is_none()
        && next.ts.since(previous.ts) <= GROUP_SPAN
}

ambre_core::define_flag! {
    /// Whether a message of the list opens its group under a header of its
    /// own (`MURMURE-183`).
    pub enum Header {
        /// It joins the group of the message above, under that header.
        Joined,
        /// A header opens its group: who wrote, and when.
        Opens,
    }

    /// The ink the body of a row draws in.
    pub enum BodyInk {
        /// The body is text a member wrote.
        Plain,
        /// The body is no text a member wrote: a deleted message, a notice
        /// or a band.
        Muted,
    }
}

/// One row of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row<'a> {
    /// A message, and whether a header opens its group.
    Message {
        message: &'a MessageView,
        header: Header,
    },
    /// A segment that could not open.
    Band(&'a Band),
}

/// What names a row across loads: its message, or the segment of its band.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RowKey {
    Message(Id<Message>),
    Band(Id<id::Segment>),
}

/// One style over the body a row shows, in bytes of that body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyMark {
    pub style: TextStyle,
    pub bytes: Span<Byte>,
}

/// The words of a header that opens a group: who wrote, and when.
///
/// `Debug` prints the length of the name alone: a member chose it.
#[derive(Clone, PartialEq, Eq)]
pub struct HeaderWords {
    /// The author's display name.
    pub author: String,
    /// The time the group's first message was sent, as the reader shows it.
    pub time: String,
    /// The author, whose peer colour the avatar takes (`MURMURE-748`).
    pub who: Id<User>,
    /// The initials the avatar shows (`MURMURE-748`).
    pub initials: String,
}

impl std::fmt::Debug for HeaderWords {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HeaderWords")
            .field("author", &Len::<Byte>::of(self.author.len()))
            .field("time", &self.time)
            .field("who", &self.who)
            .finish_non_exhaustive()
    }
}

/// What a row shows, in words.
///
/// `Debug` prints the length of the body alone, and counts the marks and
/// the files: each is plaintext a member wrote or named.
#[derive(Clone, PartialEq, Eq)]
pub struct RowWords {
    /// The header, on a row that opens a group.
    pub header: Option<HeaderWords>,
    /// The body, or what stands in its place.
    pub body: String,
    /// Whether the body is text a member wrote, or muted.
    pub ink: BodyInk,
    /// The style marks of the body, over its bytes as shown (`MURMURE-565`).
    pub marks: Vec<BodyMark>,
    /// How many replies its thread holds, once it holds one. On a reply
    /// also sent to the channel, the line that names its thread
    /// (`MURMURE-532`).
    pub replies: Option<String>,
    /// The reactions under the body, one chip per emoji in emoji order
    /// (`MURMURE-137`). A notice and a band take none.
    pub reactions: Vec<Reaction>,
    /// The files under the body, one chip each, which a click fetches. A
    /// deleted message carries none.
    pub files: Vec<Attachment>,
    /// The thread summary of a root: its faces and its last reply
    /// (`MURMURE-742`). `None` on any other row.
    pub thread: Option<ThreadWords>,
    /// The bytes of each mention of a member in the body, which paint as a
    /// chip (`MURMURE-743`).
    pub mentions: Vec<Span<Byte>>,
    /// The card of a call message, in place of its body (`MURMURE-745`).
    pub call: Option<CallCard>,
}

/// What the summary of a thread shows beside its count (`MURMURE-742`).
///
/// `Debug` prints the length of the name alone: a member chose it.
#[derive(Clone, PartialEq, Eq)]
pub struct ThreadWords {
    /// The latest repliers, newest first, each once.
    pub faces: Vec<Face>,
    /// Who replied last, and when.
    pub last: Option<(String, Instant<Authored>)>,
}

impl std::fmt::Debug for ThreadWords {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ThreadWords")
            .field("faces", &self.faces.len())
            .field("last", &self.last.as_ref().map(|(_, at)| at))
            .finish()
    }
}

/// A member as a small avatar: the peer colour of `who` under the initials.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Face {
    pub who: Id<User>,
    pub initials: String,
}

ambre_core::define_flag! {
    /// Whether the call a card names still runs.
    pub enum CallState {
        /// The call ended: the card is muted and offers no join.
        Ended,
        /// The call runs.
        Live,
    }
}

/// The card a call message shows (`MURMURE-745`).
///
/// `Debug` prints the length of the name alone: a member chose it.
#[derive(Clone, PartialEq, Eq)]
pub struct CallCard {
    /// The call the card joins.
    pub call: Id<ambre_core::id::Call>,
    /// Whether the call runs.
    pub state: CallState,
    /// `Started by` the author, at the time of the message.
    pub started: String,
    /// Who is in the call, as the relay last answered.
    pub faces: Vec<Face>,
}

impl std::fmt::Debug for CallCard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CallCard")
            .field("call", &self.call)
            .field("state", &self.state)
            .field("started", &Len::<Byte>::of(self.started.len()))
            .field("faces", &self.faces.len())
            .finish()
    }
}

impl CallCard {
    /// What the title of the card reads.
    pub fn title(&self) -> &'static str {
        match self.state {
            CallState::Live => ambre_commands::shown(&CALL_LIVE),
            CallState::Ended => ambre_commands::shown(&CALL_ENDED),
        }
    }

    /// Whether the card offers `Join` to `me`: the call runs and `me` is not
    /// in it (`MURMURE-745`).
    pub fn joinable(&self, me: Option<Id<User>>) -> bool {
        self.state == CallState::Live
            && !me.is_some_and(|me| self.faces.iter().any(|f| f.who == me))
    }
}

/// What the `Join` button of a call card reads (`MURMURE-745`).
pub const CALL_JOIN: ambre_commands::TitleWords = ambre_commands::words!("Join", "Rejoindre");

/// The words of a face for `who`, named by `name`.
fn face(who: Id<User>, name: &str) -> Face {
    Face {
        who,
        initials: crate::ui::call_videos::initials_of(name),
    }
}

impl std::fmt::Debug for RowWords {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RowWords")
            .field("header", &self.header)
            .field("body", &Len::<Byte>::of(self.body.len()))
            .field("ink", &self.ink)
            .field("marks", &self.marks.len())
            .field("replies", &self.replies)
            .field("reactions", &self.reactions.len())
            .field("files", &self.files.len())
            .field("thread", &self.thread)
            .field("mentions", &self.mentions.len())
            .field("call", &self.call)
            .finish()
    }
}

/// What a call message says: the call ended, or who is in it (`MURMURE-409`,
/// `MURMURE-592`). Before the relay answers, it says the call alone.
fn call_words(view: &CallView, name: &impl Fn(Id<User>) -> String) -> String {
    if view.has_ended() {
        return ambre_commands::shown(&CALL_ENDED).to_owned();
    }
    match &view.members {
        Some(CallMembers::Live(members)) if !members.is_empty() => {
            let names: Vec<String> = members.iter().map(|m| name(*m)).collect();
            format!(
                "{}: {}",
                ambre_commands::shown(&CALL_LIVE),
                names.join(", ")
            )
        }
        Some(CallMembers::Live(_)) => format!(
            "{}: {}",
            ambre_commands::shown(&CALL_LIVE),
            ambre_commands::tr!("nobody yet", "personne pour l'instant")
        ),
        Some(CallMembers::Gone) | None => ambre_commands::shown(&CALL_LIVE).to_owned(),
    }
}

/// How many replies a thread holds, in words: `1 reply`, `4 replies`.
pub fn reply_count(replies: Count<crate::message::Replies>) -> String {
    match replies.get() {
        1 => ambre_commands::tr!("1 reply", "1 r\u{e9}ponse").to_owned(),
        n => ambre_commands::trf!("{} replies", "{} r\u{e9}ponses", n),
    }
}

/// The words of the root of a thread at the head of its pane: its header,
/// its body and its files (`MURMURE-806`). It shows no reaction, and no
/// summary of the thread the pane shows. The second words count its replies
/// (`MURMURE-807`), read from its thread, else from the `listed` replies.
pub fn root_words(
    root: &MessageView,
    listed: Count<crate::message::Replies>,
    name_of: impl Fn(Id<User>) -> Option<ambre_core::Validated<ambre_core::DisplayName>>,
    time_of: impl Fn(Instant<Authored>) -> String,
) -> (RowWords, String) {
    let row = Row::Message {
        message: root,
        header: Header::Opens,
    };
    let mut words = row.words(name_of, time_of);
    words.reactions.clear();
    words.thread = None;
    words.replies = None;
    let held = root
        .thread
        .as_ref()
        .map_or(Count::<crate::message::Replies>::ZERO, |t| t.replies);
    let count = if held > Count::<crate::message::Replies>::ZERO {
        held
    } else {
        listed
    };
    (words, reply_count(count))
}

impl<'a> Row<'a> {
    /// The message of this row, `None` on a band.
    pub fn message(&self) -> Option<&'a MessageView> {
        match *self {
            Self::Message { message, .. } => Some(message),
            Self::Band(_) => None,
        }
    }

    /// The words of this row. `name_of` names a member, `time_of` writes a
    /// time in the reader's language and zone (`MURMURE-418`).
    pub fn words(
        &self,
        name_of: impl Fn(Id<User>) -> Option<ambre_core::Validated<ambre_core::DisplayName>>,
        time_of: impl Fn(Instant<Authored>) -> String,
    ) -> RowWords {
        let (message, header) = match *self {
            Self::Message { message, header } => (message, header),
            Self::Band(band) => return band_words(band, time_of),
        };
        let name = |user| {
            name_of(user)
                .map(ambre_core::Validated::into_string)
                .unwrap_or_else(|| ambre_commands::shown(&UNKNOWN_MEMBER).to_owned())
        };
        let header = (header == Header::Opens).then(|| {
            let author = name(message.author);
            HeaderWords {
                initials: crate::ui::call_videos::initials_of(&author),
                author,
                time: time_of(message.ts),
                who: message.author,
            }
        });
        let mut mentions = Vec::new();
        let (body, ink, marks) = match message.notice {
            Some(Notice::MemberAdded { member }) => {
                let body = ambre_commands::trf!(
                    "{} joined the conversation",
                    "{} a rejoint la conversation",
                    name(member)
                );
                (body, BodyInk::Muted, Vec::new())
            }
            None if message.deleted == Deletion::Deleted => (
                ambre_commands::shown(&DELETED).to_owned(),
                BodyInk::Muted,
                Vec::new(),
            ),
            None if message.call.is_some() => {
                let body = message
                    .call
                    .as_ref()
                    .map(|view| call_words(view, &name))
                    .unwrap_or_default();
                (body, BodyInk::Muted, Vec::new())
            }
            None => {
                let (mut body, bytes) = message.shown_at(&name_of);
                let marks = body_marks(message, &bytes);
                mentions = mention_bytes(message, &bytes, &name_of);
                if message.edited == Revision::Edited {
                    body = format!("{body} {EDITED}");
                }
                (body, BodyInk::Plain, marks)
            }
        };
        let replies = message
            .thread
            .as_ref()
            .filter(|t| t.replies > ambre_core::Count::<crate::message::Replies>::ZERO)
            .map(|t| reply_count(t.replies))
            .or_else(|| {
                message
                    .also_in_thread
                    .map(|_| ambre_commands::shown(&FROM_THREAD).to_owned())
            });
        let reactions = if message.notice.is_some() || message.deleted == Deletion::Deleted {
            Vec::new()
        } else {
            message.reactions.clone()
        };
        let files = if message.deleted == Deletion::Deleted {
            Vec::new()
        } else {
            message.attachments.clone()
        };
        let thread = message
            .thread
            .as_ref()
            .filter(|t| t.replies > ambre_core::Count::<crate::message::Replies>::ZERO)
            .map(|t| ThreadWords {
                faces: t
                    .repliers
                    .iter()
                    .map(|&who| face(who, &name(who)))
                    .collect(),
                last: t
                    .last_replier
                    .zip(t.last_reply)
                    .map(|(who, at)| (name(who), at)),
            });
        let call = message
            .call
            .as_ref()
            .filter(|_| message.notice.is_none())
            .map(|view| {
                let members = match &view.members {
                    Some(CallMembers::Live(members)) if !view.has_ended() => members.as_slice(),
                    _ => &[],
                };
                CallCard {
                    call: view.call,
                    state: if view.has_ended() {
                        CallState::Ended
                    } else {
                        CallState::Live
                    },
                    started: ambre_commands::trf!(
                        "Started by {} \u{b7} {}",
                        "Lanc\u{e9} par {} \u{b7} {}",
                        first_name(&name(message.author)),
                        time_of(message.ts)
                    ),
                    faces: members.iter().map(|&who| face(who, &name(who))).collect(),
                }
            });
        // The pills run from the most chosen; a tie keeps emoji order
        // (`MURMURE-751`).
        let mut reactions = reactions;
        reactions.sort_by_key(|r| std::cmp::Reverse(r.users.len()));
        RowWords {
            header,
            body,
            ink,
            marks,
            replies,
            reactions,
            files,
            thread,
            mentions,
            call: call.filter(|_| message.deleted == Deletion::Live),
        }
    }

    /// What a screen reader hears of this row: the author, the time and the
    /// text of a message, under a header or not (`MURMURE-207`). A band says
    /// its words.
    pub fn announcement(
        &self,
        name_of: impl Fn(Id<User>) -> Option<ambre_core::Validated<ambre_core::DisplayName>>,
        time_of: impl Fn(Instant<Authored>) -> String,
    ) -> String {
        let Some(message) = self.message() else {
            return self.words(name_of, time_of).body;
        };
        let author = name_of(message.author)
            .map(ambre_core::Validated::into_string)
            .unwrap_or_else(|| ambre_commands::shown(&UNKNOWN_MEMBER).to_owned());
        let time = time_of(message.ts);
        let words = self.words(&name_of, &time_of);
        let mut heard = match words.replies {
            Some(replies) => format!("{author}, {time}: {}. {replies}", words.body),
            None => format!("{author}, {time}: {}", words.body),
        };
        if !words.reactions.is_empty() {
            let chips: Vec<String> = words.reactions.iter().map(chip_label).collect();
            heard = format!("{heard}. Reactions: {}", chips.join(", "));
        }
        if !words.files.is_empty() {
            let files: Vec<String> = words.files.iter().map(file_label).collect();
            heard = format!("{heard}. Files: {}", files.join(", "));
        }
        heard
    }
}

/// What the chip of `reaction` reads: the emoji, and how many members chose
/// it.
pub fn chip_label(reaction: &Reaction) -> String {
    format!("{} {}", reaction.emoji.as_str(), reaction.users.len())
}

/// What the chip of a file reads: its name and its size.
pub fn file_label(file: &Attachment) -> String {
    format!(
        "{} ({})",
        file.name,
        crate::ui::uploads::size_label(file.size)
    )
}

/// The words of a band: its span, its cause and its remedy, muted
/// (`MURMURE-218`). A segment before the history boundary is the start of
/// the channel, so it names no failure and no remedy (`MURMURE-219`).
fn band_words(band: &Band, time_of: impl Fn(Instant<Authored>) -> String) -> RowWords {
    let span = match band.to {
        Some(to) => ambre_commands::trf!(
            "Messages from {} to {}",
            "Messages de {} \u{e0} {}",
            time_of(band.from),
            time_of(to)
        ),
        None => ambre_commands::trf!(
            "Messages since {}",
            "Messages depuis {}",
            time_of(band.from)
        ),
    };
    let body = match band.cause {
        Unreadable::KeyNotReceived => format!(
            "{span}: {} {}",
            ambre_commands::shown(&BAND_KEYS),
            ambre_commands::shown(&BAND_RETRY)
        ),
        Unreadable::Damaged => format!(
            "{span}: {} {}",
            ambre_commands::shown(&BAND_DAMAGED),
            ambre_commands::shown(&BAND_RETRY)
        ),
        Unreadable::BeforeHistoryBoundary => ambre_commands::trf!(
            "The history before {} was not shared with you.",
            "L'historique ant\u{e9}rieur \u{e0} {} n'a pas \u{e9}t\u{e9} partag\u{e9} avec vous.",
            time_of(band.to.unwrap_or(band.from))
        ),
    };
    RowWords {
        header: None,
        body,
        ink: BodyInk::Muted,
        marks: Vec::new(),
        replies: None,
        reactions: Vec::new(),
        files: Vec::new(),
        thread: None,
        mentions: Vec::new(),
        call: None,
    }
}

/// The first word of `name`, as a card names who started a call.
fn first_name(name: &str) -> &str {
    name.split_whitespace().next().unwrap_or(name)
}

/// The bytes of the shown body that each mention of a named member takes,
/// `bytes` giving where each char of its text starts there (`MURMURE-743`).
fn mention_bytes(
    message: &MessageView,
    bytes: &IdxVec<Char, Pos<Byte>>,
    name_of: &impl Fn(Id<User>) -> Option<ambre_core::Validated<ambre_core::DisplayName>>,
) -> Vec<Span<Byte>> {
    message
        .mentions
        .iter()
        .filter(|m| match m.target {
            crate::message::MentionTarget::User(user) => name_of(user).is_some(),
            crate::message::MentionTarget::Channel => true,
        })
        .filter_map(|m| {
            let span = Span::<Byte>::new(*bytes.get(m.range.start)?, *bytes.get(m.range.end)?);
            (!span.is_empty()).then_some(span)
        })
        .collect()
}

/// The style marks of `message` over the bytes of its shown body, `bytes`
/// giving where each char of its text starts there. A mark the shown body
/// leaves empty, such as one inside a renamed mention, is dropped.
fn body_marks(message: &MessageView, bytes: &IdxVec<Char, Pos<Byte>>) -> Vec<BodyMark> {
    let byte = |chars: Pos<Char>| bytes.get(chars).copied();
    crate::logic::style::normalized(&message.styles)
        .into_iter()
        .filter_map(|mark| {
            let range = Span::<Byte>::new(byte(mark.range.start)?, byte(mark.range.end)?);
            (!range.is_empty()).then_some(BodyMark {
                style: mark.style,
                bytes: range,
            })
        })
        .collect()
}

/// The rows a viewport `height` tall shows when the list rests on its
/// latest message, each with the top of it, from the latest up.
///
/// Walked from the bottom, and `measure` is asked only for a row the walk
/// reaches: a row above the viewport is never laid out (`MURMURE-187`).
pub fn from_bottom(
    count: Len<ListRow>,
    height: Px<View>,
    mut measure: impl FnMut(Pos<ListRow>) -> Px<View>,
) -> Vec<(Pos<ListRow>, Px<View>)> {
    let mut shown = Vec::new();
    let mut bottom = height;
    for i in Span::<ListRow>::from_len(Pos::<ListRow>::ZERO, count)
        .into_iter()
        .rev()
    {
        if bottom <= Px::<View>::ZERO {
            break;
        }
        let top = bottom - measure(i);
        shown.push((i, top));
        bottom = top;
    }
    shown
}

/// How close to the bottom of the viewport the last row may end and still
/// rest the list on its latest message.
const FLUSH: Px<View> = Px::<View>::new(0.5);

ambre_core::define_flag! {
    /// Whether a row of the list is on screen.
    pub enum OnScreen {
        /// The viewport does not reach it.
        Hidden,
        /// The viewport shows it.
        Shown,
    }
}

/// The rows a viewport shows, top first, and where the list rests.
#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    /// Each row shown, top first: its index, its top and its height.
    pub rows: Vec<(Pos<ListRow>, Px<View>, Px<View>)>,
    /// Whether the oldest row is on screen.
    pub oldest: OnScreen,
    /// Whether the latest row is on screen.
    pub latest: OnScreen,
    /// The row the list rests on, and its top: the first row on screen.
    /// `None` when the list rests on its latest message.
    pub anchor: Option<(Pos<ListRow>, Px<View>)>,
}

/// The rows a viewport `height` tall shows with the row `anchor` names at
/// its top, or resting on the latest row with no anchor.
///
/// The list keeps a row in place, never a pixel offset, so rows loaded
/// above leave the screen still (`MURMURE-192`). A last row that ends
/// inside the viewport rests the list on its latest row. Each row is
/// measured once, and only the rows the walk reaches (`MURMURE-187`).
pub fn window(
    count: Len<ListRow>,
    height: Px<View>,
    anchor: Option<(Pos<ListRow>, Px<View>)>,
    mut measure: impl FnMut(Pos<ListRow>) -> Px<View>,
) -> Window {
    let mut known: HashMap<Pos<ListRow>, Px<View>> = HashMap::new();
    let mut tall = |i: Pos<ListRow>| *known.entry(i).or_insert_with(|| measure(i));
    let Some((at, top)) = anchor.filter(|&(at, _)| at < count.as_end()) else {
        return at_bottom(count, height, &mut tall);
    };
    let mut rows = VecDeque::new();
    let (mut next, mut y) = (at, top);
    if fill_down(&mut rows, (&mut next, &mut y), (count, height), &mut tall) {
        return at_bottom(count, height, &mut tall);
    }
    let (mut first, mut above) = (at, top);
    while above > Px::<View>::ZERO
        && let Some(previous) = first.prev()
    {
        first = previous;
        let h = tall(first);
        above -= h;
        rows.push_front((first, above, h));
    }
    if above > Px::<View>::ZERO {
        // The oldest row came down past the top: it rests there instead.
        for row in &mut rows {
            row.1 -= above;
        }
        y -= above;
        if fill_down(&mut rows, (&mut next, &mut y), (count, height), &mut tall) {
            return at_bottom(count, height, &mut tall);
        }
    }
    rows.retain(|&(_, top, h)| top + h > Px::<View>::ZERO && top < height);
    Window {
        oldest: OnScreen::from_bool(rows.front().is_some_and(|r| r.0 == Pos::<ListRow>::ZERO)),
        latest: OnScreen::from_bool(rows.back().is_some_and(|r| r.0.next() == count.as_end())),
        anchor: rows.front().map(|&(i, top, _)| (i, top)),
        rows: rows.into(),
    }
}

/// Lay rows out from row `next`, whose top is `y`, down to the bottom of the
/// viewport. Answers whether the last row ends inside it, which rests the
/// list on its latest row.
fn fill_down(
    rows: &mut VecDeque<(Pos<ListRow>, Px<View>, Px<View>)>,
    (next, y): (&mut Pos<ListRow>, &mut Px<View>),
    (count, height): (Len<ListRow>, Px<View>),
    tall: &mut impl FnMut(Pos<ListRow>) -> Px<View>,
) -> bool {
    while *next < count.as_end() && *y < height {
        let h = tall(*next);
        rows.push_back((*next, *y, h));
        *y += h;
        *next = next.next();
    }
    *next == count.as_end() && *y < height + FLUSH
}

/// The window of a list resting on its latest row.
fn at_bottom(
    count: Len<ListRow>,
    height: Px<View>,
    tall: &mut impl FnMut(Pos<ListRow>) -> Px<View>,
) -> Window {
    let mut shown = from_bottom(count, height, &mut *tall);
    shown.reverse();
    // Rows that fill less than the viewport start at its top (`MURMURE-747`).
    let lift = match shown.first() {
        Some(&(first, top)) if first == Pos::<ListRow>::ZERO && top > Px::<View>::ZERO => top,
        _ => Px::<View>::ZERO,
    };
    let rows: Vec<(Pos<ListRow>, Px<View>, Px<View>)> = shown
        .iter()
        .map(|&(i, top)| (i, top - lift, tall(i)))
        .collect();
    Window {
        oldest: OnScreen::from_bool(rows.first().is_some_and(|r| r.0 == Pos::<ListRow>::ZERO)),
        latest: OnScreen::from_bool(!rows.is_empty()),
        anchor: None,
        rows,
    }
}

/// The message lists of a page: each open channel, and each thread its view
/// received.
#[derive(Debug, Clone, Default)]
#[expect(
    clippy::type_complexity,
    reason = "each `Id<_>` names its kind, and no alias may hide it"
)]
pub struct Conversations {
    channels: HashMap<Id<Channel>, MessageList>,
    /// Each thread by its channel and its root, with its document.
    threads: HashMap<(Id<Channel>, Id<Message>), (Id<Document>, MessageList)>,
    /// The first unread message of each channel, as the Logic thread last
    /// named it (`MURMURE-499`). Absent while its count is unknown.
    first_unread: HashMap<Id<Channel>, Option<Id<Message>>>,
    /// The other members typing in each channel, in its composer or in a
    /// thread's by its root, as the Logic thread last named them. A place
    /// where nobody types is absent, and so is a channel with none.
    typing: HashMap<Id<Channel>, HashMap<Option<Id<Message>>, Vec<Id<User>>>>,
    /// Who is in each call, as the relay last answered (`MURMURE-409`).
    calls: HashMap<Id<ambre_core::id::Call>, CallMembers>,
}

impl Conversations {
    /// Fold one event of the Logic thread, and say whether a list changed.
    /// A channel the user left drops its list and its threads.
    pub fn absorb(&mut self, ev: UiEvent) -> bool {
        let UiEvent::Channel { channel_id, event } = ev else {
            return false;
        };
        match event {
            MurmureEvent::Messages {
                segment,
                mut messages,
            } => {
                // A call message keeps who the relay last said is in its call.
                for view in messages.iter_mut().filter_map(|m| m.call.as_mut()) {
                    view.members = self.calls.get(&view.call).cloned();
                }
                self.channels
                    .entry(channel_id)
                    .or_default()
                    .absorb(segment, messages);
                true
            }
            MurmureEvent::ThreadMessages {
                root,
                thread,
                messages,
            } => {
                let (_, list) = self
                    .threads
                    .entry((channel_id, root))
                    .or_insert_with(|| (thread, MessageList::default()));
                list.absorb(Id::<id::Segment>::from_document(thread), messages);
                true
            }
            MurmureEvent::Unreadable {
                segment,
                cause,
                from,
                to,
            } => {
                self.channels
                    .entry(channel_id)
                    .or_default()
                    .unreadable(segment, Band { cause, from, to });
                true
            }
            MurmureEvent::CallMembers { call, members } => {
                let changed = self
                    .channels
                    .get_mut(&channel_id)
                    .is_some_and(|list| list.show_call(call, &members));
                self.calls.insert(call, members);
                changed
            }
            MurmureEvent::FirstUnread { message } => {
                self.first_unread.insert(channel_id, message) != Some(message)
            }
            MurmureEvent::Watchers {
                typing, in_threads, ..
            } => {
                let threads = in_threads
                    .into_iter()
                    .map(|(root, users)| (Some(root), users));
                let places: HashMap<Option<Id<Message>>, Vec<Id<User>>> =
                    std::iter::once((None, typing))
                        .chain(threads)
                        .filter(|(_, users)| !users.is_empty())
                        .collect();
                let held = self.typing.remove(&channel_id).unwrap_or_default();
                let changed = held != places;
                if !places.is_empty() {
                    self.typing.insert(channel_id, places);
                }
                changed
            }
            MurmureEvent::Left => {
                self.channels.remove(&channel_id);
                self.first_unread.remove(&channel_id);
                self.typing.remove(&channel_id);
                self.threads
                    .retain(|(channel, _), _| *channel != channel_id);
                true
            }
            _ => false,
        }
    }

    /// The list of an open channel.
    pub fn channel(&self, channel: Id<Channel>) -> Option<&MessageList> {
        self.channels.get(&channel)
    }

    /// The list of the thread of `root`: the same list a channel shows
    /// (`MURMURE-420`).
    pub fn thread(&self, channel: Id<Channel>, root: Id<Message>) -> Option<&MessageList> {
        self.threads.get(&(channel, root)).map(|(_, list)| list)
    }

    /// The document of the thread of `root`.
    pub fn thread_document(&self, channel: Id<Channel>, root: Id<Message>) -> Option<Id<Document>> {
        self.threads
            .get(&(channel, root))
            .map(|&(document, _)| document)
    }

    /// The first unread message of `channel`: `Some(None)` when all is
    /// read, `None` while the Logic thread named none yet.
    pub fn first_unread(&self, channel: Id<Channel>) -> Option<Option<Id<Message>>> {
        self.first_unread.get(&channel).copied()
    }

    /// The other members typing in `channel`, or in its thread under `root`
    /// (`MURMURE-537`). In the order the Logic thread gave, so the line never
    /// reorders between two draws.
    pub fn typing(&self, channel: Id<Channel>, root: Option<Id<Message>>) -> &[Id<User>] {
        self.typing
            .get(&channel)
            .and_then(|places| places.get(&root))
            .map_or(&[], Vec::as_slice)
    }
}

/// The line above the first unread message, held while its channel stays
/// on screen (`MURMURE-184`).
///
/// The list marks the channel read as soon as it shows the latest message.
/// So the line keeps what was unread when the channel came on screen.
#[derive(Debug, Clone, Copy, Default)]
pub struct UnreadLine {
    /// The channel on screen, and the message the line sits above once
    /// known.
    #[expect(
        clippy::type_complexity,
        reason = "each `Id<_>` names its kind, and no alias may hide it"
    )]
    held: Option<(Id<Channel>, Option<Option<Id<Message>>>)>,
}

impl UnreadLine {
    /// The message the line sits above while `shown` is on screen. A new
    /// channel starts over, and its first known value then holds.
    pub fn above(
        &mut self,
        shown: Option<Id<Channel>>,
        talks: &Conversations,
    ) -> Option<Id<Message>> {
        let Some(channel) = shown else {
            self.held = None;
            return None;
        };
        let known = match self.held {
            Some((held, Some(known))) if held == channel => Some(known),
            _ => talks.first_unread(channel),
        };
        self.held = Some((channel, known));
        known.flatten()
    }

    /// The message the line sits above in `channel` at the last paint, with
    /// no lookup. `None` off that channel, or with no line.
    pub fn held(&self, channel: Id<Channel>) -> Option<Id<Message>> {
        match self.held {
            Some((held, Some(known))) if held == channel => known,
            _ => None,
        }
    }
}

/// The latest message the list drew of each channel and each thread, so a
/// read cursor moves once for each new message (`MURMURE-115`,
/// `MURMURE-497`).
#[derive(Debug, Clone, Default)]
pub struct ReadMarks {
    channels: HashMap<Id<Channel>, Id<Message>>,
    threads: HashMap<Id<Document>, Id<Message>>,
}

impl ReadMarks {
    /// The list drew the latest message of `channel`. The command that
    /// marks the channel read, unless it already did for this message.
    pub fn drawn(&mut self, channel: Id<Channel>, latest: Id<Message>) -> Option<LogicCommand> {
        (self.channels.insert(channel, latest) != Some(latest)).then_some(LogicCommand::Channel {
            channel_id: channel,
            command: MurmureCommand::MarkRead,
        })
    }

    /// The list drew the last reply of `thread`, in `channel`. The command
    /// that marks the thread read, unless it already did for this reply.
    pub fn thread_drawn(
        &mut self,
        channel: Id<Channel>,
        thread: Id<Document>,
        latest: Id<Message>,
    ) -> Option<LogicCommand> {
        (self.threads.insert(thread, latest) != Some(latest)).then_some(LogicCommand::Channel {
            channel_id: channel,
            command: MurmureCommand::MarkThreadRead { thread },
        })
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "list_tests.rs"]
pub(crate) mod tests;
