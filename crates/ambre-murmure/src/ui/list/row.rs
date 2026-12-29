//! The rows of the list and the words each shows: its header, its body and
//! its marks, its thread, its call card and its files.

use super::{
    BAND_DAMAGED, BAND_KEYS, BAND_RETRY, Band, CALL_ENDED, CALL_LIVE, DELETED, EDITED, FROM_THREAD,
    UNKNOWN_MEMBER,
};
use crate::message::CallView;
use crate::message::{
    Attachment, Deletion, MessageView, Notice, Reaction, Revision, TextStyle, Unreadable,
};
use ambre_bus::{Authored, CallMembers, Instant};
use ambre_core::Count;
use ambre_core::id::{self, Id, Message, User};
use ambre_core::index::{IdxVec, Len, Pos, Span};
use ambre_core::{Byte, Char};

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
    /// A saved copy a member refused (`MURMURE-239`).
    Refused(&'a super::RefusedCopy),
}

/// What names a row across loads: its message, or the segment of its band or
/// of the copy thrown away.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RowKey {
    Message(Id<Message>),
    Band(Id<id::Segment>),
    Refused(Id<id::Segment>),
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
    /// The bytes of the edit marker after the body, which paint in the
    /// muted ink no body takes (`MURMURE-889`).
    pub edited: Option<Span<Byte>>,
    /// The bytes of the words a press on the row runs, which paint as a link
    /// (`MURMURE-1003`).
    pub action: Option<Span<Byte>>,
}

impl RowWords {
    /// A row that is one line of `body`, and nothing else.
    pub(super) fn line(body: String, ink: BodyInk) -> Self {
        Self {
            header: None,
            body,
            ink,
            marks: Vec::new(),
            replies: None,
            reactions: Vec::new(),
            files: Vec::new(),
            thread: None,
            mentions: Vec::new(),
            call: None,
            edited: None,
            action: None,
        }
    }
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
pub const CALL_JOIN: ambre_commands::TitleWords = ambre_commands::words!("Join");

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
            .field("edited", &self.edited)
            .field("action", &self.action)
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
            ambre_commands::tr!("nobody yet")
        ),
        Some(CallMembers::Gone) | None => ambre_commands::shown(&CALL_LIVE).to_owned(),
    }
}

/// How many replies a thread holds, in words: `1 reply`, `4 replies`.
pub fn reply_count(replies: Count<crate::message::Replies>) -> String {
    ambre_commands::trn!("{count} reply", "{count} replies", replies.get())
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
    /// The message of this row, `None` on a row that is no message.
    pub fn message(&self) -> Option<&'a MessageView> {
        match *self {
            Self::Message { message, .. } => Some(message),
            Self::Band(_) | Self::Refused(_) => None,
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
            Self::Refused(copy) => {
                let name = copy.author.and_then(&name_of);
                return copy.words(name.map(ambre_core::Validated::into_string));
            }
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
        let mut edited = None;
        let (body, ink, marks) = match message.notice {
            Some(Notice::MemberAdded { member }) => {
                let body = ambre_commands::trf!("{} joined the conversation", name(member));
                (body, BodyInk::Muted, Vec::new())
            }
            // The line of a leave that failed is taken back as a message is.
            Some(Notice::MemberLeft) if message.deleted == Deletion::Live => {
                let body = ambre_commands::trf!("{} left the conversation", name(message.author));
                (body, BodyInk::Muted, Vec::new())
            }
            Some(Notice::MemberLeft) => (
                ambre_commands::shown(&DELETED).to_owned(),
                BodyInk::Muted,
                Vec::new(),
            ),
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
                    let start = body.len().saturating_add(1);
                    body = format!("{body} {}", ambre_commands::shown(&EDITED));
                    edited = Some(Span::<Byte>::from_usize_range(start..body.len()));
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
            edited,
            action: None,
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
            heard = ambre_commands::trf!(
                "{heard}. Reactions: {chips}",
                heard = heard,
                chips = chips.join(", ")
            );
        }
        if !words.files.is_empty() {
            let files: Vec<String> = words.files.iter().map(file_label).collect();
            heard = ambre_commands::trf!(
                "{heard}. Files: {files}",
                heard = heard,
                files = files.join(", ")
            );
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
        Some(to) => ambre_commands::trf!("Messages from {} to {}", time_of(band.from), time_of(to)),
        None => ambre_commands::trf!("Messages since {}", time_of(band.from)),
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
            time_of(band.to.unwrap_or(band.from))
        ),
    };
    RowWords::line(body, BodyInk::Muted)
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
