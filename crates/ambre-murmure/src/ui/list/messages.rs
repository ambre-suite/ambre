//! The rows of the message list and the list that folds them.

use super::RefusedCopy;
use super::row::Header;
use super::row::{Row, RowKey};
use crate::message::{LogicCommand, UiEvent};
use crate::message::{MessageView, MurmureCommand, MurmureEvent, Unreadable};
use ambre_bus::Messages;
use ambre_bus::{Authored, CallMembers, Instant};
use ambre_core::Count;
use ambre_core::id::{self, Channel, Document, Id, Message, User};
use ambre_core::index::{Axis, IdxVec, Len, Pos};
use ambre_core::{Ms, TimeSpan};
use std::collections::{HashMap, HashSet};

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
pub const DELETED: ambre_commands::TitleWords = ambre_commands::words!("This message was deleted.");

/// What follows the body of an edited message (`MURMURE-186`).
pub const EDITED: ambre_commands::TitleWords = ambre_commands::words!("(edited)");

/// What the line above the first unread message reads (`MURMURE-184`,
/// `MURMURE-750`).
pub const UNREAD_LINE: ambre_commands::TitleWords = ambre_commands::words!("New");

/// What the line under a reply also sent to the channel reads
/// (`MURMURE-532`).
pub const FROM_THREAD: ambre_commands::TitleWords = ambre_commands::words!("Replied in a thread");

/// What the control of a list read higher up reads (`MURMURE-505`).
pub const JUMP_TO_LATEST: ambre_commands::TitleWords = ambre_commands::words!("Jump to latest");

/// What a screen reader hears when that control shows (`MURMURE-509`).
pub const JUMP_HINT: ambre_commands::TitleWords =
    ambre_commands::words!("Newer messages below. Press End to jump to latest.");

/// The name a member shows before the view knows theirs.
pub const UNKNOWN_MEMBER: ambre_commands::TitleWords = ambre_commands::words!("A member");

/// What a call message says while its call runs, before who is in it.
pub const CALL_LIVE: ambre_commands::TitleWords = ambre_commands::words!("Call in progress");

/// What a call message says once its call ended (`MURMURE-592`).
pub const CALL_ENDED: ambre_commands::TitleWords = ambre_commands::words!("Call ended");

/// The messages of one channel or one thread, in the order the list shows
/// them: oldest at the top (`MURMURE-182`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MessageList {
    /// The segments, oldest first, each one's messages in its own order.
    segments: Vec<Segment>,
    /// Every segment of the channel, oldest first, as `meta` lists them
    /// (`MURMURE-958`). Empty for a thread, and for a channel with only one.
    order: Vec<Id<id::Segment>>,
    /// The saved copies thrown away since the page loaded, each with the
    /// message it follows (`MURMURE-239`). One per segment, the latest.
    refused: Vec<(RefusedCopy, Option<Id<Message>>)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Segment {
    id: Id<id::Segment>,
    messages: Vec<MessageView>,
    /// The band that stands for the segment while it could not open
    /// (`MURMURE-218`). Its messages, once they arrive, take its place.
    band: Option<Band>,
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
pub const BAND_KEYS: ambre_commands::TitleWords =
    ambre_commands::words!("the keys for these messages have not reached this device.");

/// What a band names when its segment opened under its key and failed
/// its check (`MURMURE-220`).
pub const BAND_DAMAGED: ambre_commands::TitleWords =
    ambre_commands::words!("these messages could not be verified.");

/// The remedy a band names for a cause that asking again may clear.
pub const BAND_RETRY: ambre_commands::TitleWords =
    ambre_commands::words!("Click, tap or press Enter to try again.");

impl Band {
    /// Whether asking again may clear its cause (`MURMURE-513`). A segment
    /// before the history boundary stays closed to this member.
    pub fn retries(&self) -> bool {
        self.cause != Unreadable::BeforeHistoryBoundary
    }
}

impl MessageList {
    /// Drop the messages `gone`, which the storage cap sent back to their
    /// author unsent (`MURMURE-868`).
    pub fn retract(&mut self, gone: &[Id<Message>]) {
        for segment in &mut self.segments {
            segment.messages.retain(|m| !gone.contains(&m.id));
        }
    }

    /// Take the new or changed messages of `segment`, as
    /// [`MurmureEvent::Messages`] carries them.
    ///
    /// A message the list holds is replaced in place, and one it holds under
    /// another segment moves to `segment`. A new one comes after the messages
    /// of its segment. A segment the list does not hold takes the place the
    /// order gives it, so an older one lands above (`MURMURE-958`).
    pub fn absorb(&mut self, segment: Id<id::Segment>, messages: Vec<MessageView>) {
        if messages.is_empty() {
            return;
        }
        let incoming: HashSet<Id<Message>> = messages.iter().map(|m| m.id).collect();
        for other in self.segments.iter_mut().filter(|s| s.id != segment) {
            other.messages.retain(|m| !incoming.contains(&m.id));
        }
        self.segments
            .retain(|s| !s.messages.is_empty() || s.band.is_some());
        let at = self.place(segment);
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
        let at = self.place(segment);
        if let Some(held) = self.segments.get_mut(at)
            && held.messages.is_empty()
        {
            held.band = Some(band);
        }
    }

    /// Show that `copy` was thrown away, under the newest message the list
    /// holds now (`MURMURE-239`). A later copy of the segment takes the place
    /// of the line before it, so a segment never fills the list.
    pub fn refuse(&mut self, copy: RefusedCopy) {
        let after = self.latest().map(|m| m.id);
        self.refused.retain(|(c, _)| c.segment != copy.segment);
        self.refused.push((copy, after));
    }

    /// The copies thrown away that follow `message`.
    fn refused_after(&self, message: Id<Message>) -> impl Iterator<Item = &RefusedCopy> {
        self.refused
            .iter()
            .filter(move |(_, after)| *after == Some(message))
            .map(|(copy, _)| copy)
    }

    /// The copies thrown away that follow no message the list holds. They
    /// close the list, and an empty list shows none.
    fn refused_last(&self) -> impl Iterator<Item = &RefusedCopy> {
        self.refused
            .iter()
            .filter(|_| !self.segments.is_empty())
            .filter(|(_, after)| after.is_none_or(|m| self.message(m).is_none()))
            .map(|(copy, _)| copy)
    }

    /// Take the order of the segments of the channel, oldest first
    /// (`MURMURE-958`). Answers whether a segment the list holds moved.
    pub fn arrange(&mut self, order: Vec<Id<id::Segment>>) -> bool {
        self.order = order;
        let order = &self.order;
        let sorted = self.segments.is_sorted_by_key(|s| rank_in(order, s.id));
        if !sorted {
            self.segments.sort_by_key(|s| rank_in(order, s.id));
        }
        !sorted
    }

    /// Where `segment` sits: where the list holds it, or a new empty slot at
    /// the place the order gives it.
    fn place(&mut self, segment: Id<id::Segment>) -> usize {
        if let Some(at) = self.segments.iter().position(|s| s.id == segment) {
            return at;
        }
        let rank = rank_in(&self.order, segment);
        let at = self
            .segments
            .iter()
            .position(|s| rank_in(&self.order, s.id) > rank)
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

    /// The rows the list draws: a row per message, per band and per copy
    /// thrown away. A capacity,
    /// so a paint allocates once.
    fn row_capacity(&self) -> Len<ListRow> {
        Len::<ListRow>::of(
            self.segments
                .iter()
                .map(|s| s.messages.len() + usize::from(s.band.is_some()))
                .sum::<usize>()
                + self.refused.len(),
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
            for message in &segment.messages {
                keys.push(RowKey::Message(message.id));
                let refused = self.refused_after(message.id);
                keys.extend(refused.map(|copy| RowKey::Refused(copy.segment)));
            }
        }
        keys.extend(self.refused_last().map(|c| RowKey::Refused(c.segment)));
        IdxVec::<ListRow, _>::from(keys)
    }

    /// The rows, oldest first, each message marked with whether it opens a
    /// group under a header of its own (`MURMURE-183`). A band is one row, and
    /// so is a copy thrown away. The message after either opens a group.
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
                for copy in self.refused_after(message.id) {
                    rows.push(Row::Refused(copy));
                    previous = None;
                }
            }
        }
        rows.extend(self.refused_last().map(Row::Refused));
        IdxVec::<ListRow, _>::from(rows)
    }
}

/// Where `order` lists `segment`. One it does not list yet comes after all
/// the others: `meta` lists a segment when its predecessor closes.
fn rank_in(order: &[Id<id::Segment>], segment: Id<id::Segment>) -> usize {
    let at = order.iter().position(|id| *id == segment);
    at.unwrap_or(order.len())
}

/// Whether `next` joins the group of `previous`: one author, no notice
/// between, and inside the grouping span. A clock that runs back keeps the
/// group.
fn grouped(previous: &MessageView, next: &MessageView) -> bool {
    previous.author == next.author
        && previous.notice.is_none()
        && next.ts.since(previous.ts) <= GROUP_SPAN
}

/// The list a region shows: a channel, or the thread under one of its
/// messages. Two threads of one channel are two lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ListOf {
    Channel(Id<Channel>),
    Thread(Id<Channel>, Id<Message>),
}

impl ListOf {
    /// The channel the list belongs to.
    pub fn channel(self) -> Id<Channel> {
        match self {
            Self::Channel(channel) | Self::Thread(channel, _) => channel,
        }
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
    /// The first unread message of each channel and of each thread, as the
    /// Logic thread last named it (`MURMURE-499`, `MURMURE-914`). A channel
    /// is absent while its count is unknown, and a thread until its replies
    /// come.
    first_unread: HashMap<ListOf, Option<Id<Message>>>,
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
            MurmureEvent::SegmentOrder { segments } => self
                .channels
                .entry(channel_id)
                .or_default()
                .arrange(segments),
            MurmureEvent::SendCapped { retracted, .. } => {
                if let Some(list) = self.channels.get_mut(&channel_id) {
                    list.retract(&retracted);
                }
                true
            }
            MurmureEvent::Withdrawn { messages } => {
                if let Some(list) = self.channels.get_mut(&channel_id) {
                    list.retract(&messages);
                }
                true
            }
            MurmureEvent::ThreadMessages {
                root,
                thread,
                messages,
                first_unread,
            } => {
                let (_, list) = self
                    .threads
                    .entry((channel_id, root))
                    .or_insert_with(|| (thread, MessageList::default()));
                list.absorb(Id::<id::Segment>::from_document(thread), messages);
                self.first_unread
                    .insert(ListOf::Thread(channel_id, root), first_unread);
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
            MurmureEvent::SnapshotDropped {
                segment,
                author,
                reporter,
            } => {
                self.channels
                    .entry(channel_id)
                    .or_default()
                    .refuse(RefusedCopy {
                        segment,
                        author,
                        reporter,
                    });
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
                self.first_unread
                    .insert(ListOf::Channel(channel_id), message)
                    != Some(message)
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
            MurmureEvent::Left | MurmureEvent::Trashed => {
                self.channels.remove(&channel_id);
                self.first_unread
                    .retain(|list, _| list.channel() != channel_id);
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

    /// The first unread message of `list`, a channel or a thread:
    /// `Some(None)` when all is read, `None` while the Logic thread named
    /// none yet.
    pub fn first_unread(&self, list: ListOf) -> Option<Option<Id<Message>>> {
        self.first_unread.get(&list).copied()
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

/// The line above the first unread message, held while its channel or its
/// thread stays on screen (`MURMURE-184`, `MURMURE-915`).
///
/// The list marks the channel read as soon as it shows the latest message,
/// and a thread once its last reply shows. So the line keeps what was unread
/// when the list came on screen.
#[derive(Debug, Clone, Copy, Default)]
pub struct UnreadLine {
    /// The list on screen, and the message the line sits above once known.
    held: Option<(ListOf, Option<Option<Id<Message>>>)>,
}

impl UnreadLine {
    /// The message the line sits above while `shown` is on screen. A new
    /// list starts over, and its first known value then holds.
    pub fn above(&mut self, shown: Option<ListOf>, talks: &Conversations) -> Option<Id<Message>> {
        let Some(list) = shown else {
            self.held = None;
            return None;
        };
        let known = match self.held {
            Some((held, Some(known))) if held == list => Some(known),
            _ => talks.first_unread(list),
        };
        self.held = Some((list, known));
        known.flatten()
    }

    /// The message the line sits above in `list` at the last paint, with no
    /// lookup. `None` off that list, or with no line.
    pub fn held(&self, list: ListOf) -> Option<Id<Message>> {
        match self.held {
            Some((held, Some(known))) if held == list => known,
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
#[path = "messages_tests.rs"]
pub(crate) mod tests;
