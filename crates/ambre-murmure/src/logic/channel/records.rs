//! How a message, a reaction and a segment entry sit in their Loro
//! containers: the reads and the writes the channel states share.
use crate::logic::document::schema::{
    self, Fields, MessageKey, NoticeKind, Root, SegmentKey, SegmentState,
};
use crate::logic::error::MurmureError;
use crate::logic::{attachment, mention, reaction, style};
use crate::message::{
    Attachment, Deletion, Mention, MentionTarget, MessageDraft, MessageView, Notice, Revision,
    StyleMark, ThreadHead,
};
use ambre_bus::{ActivityKind, ActivitySummary, Authored, Instant, Mentions, Unread};
use ambre_core::Flag as _;
use ambre_core::id::{Channel, Document, Id, Message, Segment, User};
use loro::{Container, LoroDoc, LoroList, LoroMap, LoroText, ValueOrContainer};

/// The live segments `meta` lists: the active one, and the one being closed.
pub(crate) struct LiveSegments {
    pub(crate) active: Id<Segment>,
    pub(crate) closing: Option<Id<Segment>>,
}

/// The live segments a `meta` document lists (`MURMURE-022`). A final
/// segment is never among them (`MURMURE-028`).
///
/// # Errors
/// [`MurmureError::NoActiveSegment`] when `meta` lists no active segment.
pub(crate) fn live_segments(
    meta: &LoroDoc,
    channel_id: Id<Channel>,
) -> Result<LiveSegments, MurmureError> {
    let mut active = None;
    let mut closing = None;
    for (id, state) in segment_entries(meta) {
        let slot = match state {
            SegmentState::Active => &mut active,
            SegmentState::Closing => &mut closing,
            SegmentState::Final => continue,
        };
        if slot.is_some() {
            // Two live segments of one state is the fork `MURMURE-010`
            // forbids. The first in list order wins, the same on every
            // peer, and the warn keeps the fork visible.
            tracing::warn!("[Murmure] channel {channel_id} lists a second {state:?} segment");
            continue;
        }
        *slot = Some(id);
    }
    Ok(LiveSegments {
        active: active.ok_or(MurmureError::NoActiveSegment(channel_id))?,
        closing,
    })
}

/// Append one entry to `meta.segments`.
///
/// # Errors
/// [`MurmureError::Crdt`] when Loro refuses a write.
pub(crate) fn push_segment_entry(
    meta: &LoroDoc,
    id: Id<Segment>,
    from: Instant<Authored>,
    state: SegmentState,
) -> Result<(), MurmureError> {
    let entry = crate::logic::document::schema::Fields::new(
        crate::logic::document::schema::root_list(meta, Root::Segments)
            .push_container(LoroMap::new())?,
    );
    entry.insert(SegmentKey::Document, id.to_string())?;
    entry.insert(SegmentKey::From, schema::ts_value(from))?;
    entry.insert(SegmentKey::State, state.as_str())?;
    Ok(())
}

/// The segments `meta` lists, in list order. A malformed entry is skipped
/// with a warn: one bad entry must not close the channel. A segment listed
/// twice reads as its first entry: two clients writing one close may both
/// list the successor (`MURMURE-010`).
pub(super) fn segment_entries(meta: &LoroDoc) -> Vec<(Id<Segment>, SegmentState)> {
    let list: LoroList = crate::logic::document::schema::root_list(meta, Root::Segments);
    let mut entries = Vec::with_capacity(list.len());
    list.for_each(|item| {
        let Some(entry) = crate::logic::document::schema::fields_of(item) else {
            tracing::warn!("[Murmure] a segments entry is not a map; skipped");
            return;
        };
        let id = schema::string(&entry, SegmentKey::Document)
            .and_then(|s| Id::<Segment>::parse_str(&s).ok());
        let state = schema::string(&entry, SegmentKey::State).and_then(|s| SegmentState::parse(&s));
        match (id, state) {
            (Some(id), Some(_)) if entries.iter().any(|(listed, _)| *listed == id) => {}
            (Some(id), Some(state)) => entries.push((id, state)),
            _ => tracing::warn!("[Murmure] a segments entry is malformed; skipped"),
        }
    });
    entries
}

/// The span of the final segment `segment`: its `from_ts`, and the `from_ts`
/// of the segment listed after it. `None` when `meta` lists no final segment
/// of that identifier, or its `from_ts` is unreadable.
pub(super) fn segment_span(
    meta: &LoroDoc,
    segment: Id<Segment>,
) -> Option<(Instant<Authored>, Option<Instant<Authored>>)> {
    let list: LoroList = crate::logic::document::schema::root_list(meta, Root::Segments);
    let mut spans: Vec<(Id<Segment>, SegmentState, Option<u64>)> = Vec::with_capacity(list.len());
    list.for_each(|item| {
        let Some(entry) = crate::logic::document::schema::fields_of(item) else {
            return;
        };
        let id = schema::string(&entry, SegmentKey::Document)
            .and_then(|s| Id::<Segment>::parse_str(&s).ok());
        let state = schema::string(&entry, SegmentKey::State).and_then(|s| SegmentState::parse(&s));
        if let (Some(id), Some(state)) = (id, state)
            && !spans.iter().any(|(listed, _, _)| *listed == id)
        {
            spans.push((id, state, schema::unsigned(&entry, SegmentKey::From)));
        }
    });
    let position = spans.iter().position(|(id, _, _)| *id == segment)?;
    let (_, state, from) = spans.get(position)?;
    if !matches!(state, SegmentState::Final | SegmentState::Closing) {
        return None;
    }
    let to = spans
        .get(position + 1)
        .and_then(|(_, _, next)| *next)
        .map(Instant::<Authored>::new);
    Some((Instant::<Authored>::new((*from)?), to))
}

/// The time `meta` lists `segment` from. `None` when it lists none, or when
/// the time is unreadable.
pub(crate) fn listed_from(meta: &LoroDoc, segment: Id<Segment>) -> Option<Instant<Authored>> {
    let list: LoroList = crate::logic::document::schema::root_list(meta, Root::Segments);
    let wanted = segment.to_string();
    (0..list.len())
        .filter_map(|at| list.get(at))
        .filter_map(crate::logic::document::schema::fields_of)
        .find(|entry| schema::string(entry, SegmentKey::Document).as_deref() == Some(&wanted))
        .and_then(|entry| schema::unsigned(&entry, SegmentKey::From))
        .map(Instant::<Authored>::new)
}

/// The messages of a segment, in list order. A malformed message is skipped
/// with a warn rather than failing the whole segment.
pub(crate) fn read_messages(doc: &LoroDoc, channel: Id<Channel>) -> Vec<MessageView> {
    let list = crate::logic::document::schema::root_list(doc, Root::Messages);
    let mut messages = Vec::with_capacity(list.len());
    list.for_each(|item| match read_message(item, channel) {
        Some(view) => messages.push(view),
        None => tracing::warn!("[Murmure] a message is malformed; skipped"),
    });
    messages
}

/// The identifier and the author of one message, with no body read: what a
/// count needs. `None` when either is absent or unreadable.
pub(super) fn identity_of(map: &Fields<MessageKey>) -> Option<(Id<Message>, Id<User>)> {
    let id = Id::<Message>::parse_str(&schema::string(map, MessageKey::Id)?).ok()?;
    let author = Id::<User>::parse_str(&schema::string(map, MessageKey::Author)?).ok()?;
    Some((id, author))
}

/// The unread messages of one segment, and those of them that name this
/// member.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SegmentCounts {
    /// The messages past the cursor, by someone else.
    pub unread: ambre_core::Count<Unread>,
    /// The ones of them whose marks name this member or the channel.
    pub mentions: ambre_core::Count<Mentions>,
}

/// The body of one message, `None` when it is absent or not a text.
pub(super) fn content_of(map: &Fields<MessageKey>) -> Option<LoroText> {
    match map.get(MessageKey::Content) {
        Some(ValueOrContainer::Container(Container::Text(content))) => Some(content),
        _ => None,
    }
}

/// One message, or `None` when a field is absent or unreadable.
pub(super) fn read_message(item: ValueOrContainer, channel: Id<Channel>) -> Option<MessageView> {
    let map = crate::logic::document::schema::fields_of(item)?;
    let (id, author) = identity_of(&map)?;
    let ts = Instant::<Authored>::new(schema::unsigned(&map, MessageKey::Ts)?);
    let content = content_of(&map)?;
    let deleted = schema::flag(&map, MessageKey::Deleted);
    Some(MessageView {
        id,
        author,
        ts,
        text: content.to_string(),
        mentions: mention::read(&content, channel),
        styles: style::read(&content),
        // A deleted message's files are erased with it (`MURMURE-240`).
        attachments: if deleted {
            Vec::new()
        } else {
            attachment::read(&map)
        },
        reactions: reaction::read(&map),
        notice: notice_of(&map)?,
        edited: Revision::from_bool(schema::flag(&map, MessageKey::Edited)),
        deleted: Deletion::from_bool(deleted),
        // The count is read from the thread document, once it is held
        // (`MURMURE-106`).
        thread: document_of(&map, MessageKey::Thread).map(|document| ThreadHead {
            document,
            replies: ambre_core::Count::<crate::message::Replies>::ZERO,
            last_replier: None,
            repliers: Vec::new(),
            last_reply: None,
        }),
        also_in_thread: document_of(&map, MessageKey::AlsoInThread),
        call: crate::logic::call::read(&map),
    })
}

/// The document identifier under `key`, `None` when it is absent or
/// unreadable.
fn document_of(map: &Fields<MessageKey>, key: MessageKey) -> Option<Id<Document>> {
    Id::<Document>::parse_str(&schema::string(map, key)?).ok()
}

/// Push a new message map at the end of `doc`, the document `document`,
/// with the identifier its creating operation derives (`MURMURE-002`).
///
/// # Errors
/// [`MurmureError::Crdt`] when Loro refuses a write, or names the new map by
/// no operation.
pub(super) fn new_message(
    doc: &LoroDoc,
    document: Id<Document>,
) -> Result<(Id<Message>, Fields<MessageKey>), MurmureError> {
    let map = schema::root_list(doc, Root::Messages).push_container(LoroMap::new())?;
    let id = schema::message_id(document, &loro::ContainerTrait::id(&map))
        .ok_or_else(|| MurmureError::Crdt("a new message map names no operation".to_owned()))?;
    let message = Fields::new(map);
    message.insert(MessageKey::Id, id.to_string())?;
    Ok((id, message))
}

/// Append one message of `author` to the `messages` list of `doc`, the
/// document `document`: the active segment, or a thread (`MURMURE-080`).
///
/// The identifier derives from the operation that creates the map, in
/// `document` (`MURMURE-002`). A copy of a reply in `thread` names its reply
/// (`MURMURE-538`). The send writes one new message map and nothing else
/// (`MURMURE-083`). Returns the identifier and the marks as written.
///
/// # Errors
/// [`MurmureError::Crdt`] when Loro refuses a write.
#[expect(
    clippy::type_complexity,
    reason = "each `Id<_>` names its kind, and no alias may hide it"
)]
pub(super) fn write_message(
    (doc, document): (&LoroDoc, Id<Document>),
    draft: &MessageDraft,
    attachments: &[Attachment],
    author: Id<User>,
    now: Instant<Authored>,
    channel: Id<Channel>,
    copy: Option<(Id<Document>, Id<Message>)>,
) -> Result<(Id<Message>, Vec<Mention>, Vec<StyleMark>), MurmureError> {
    let (id, message) = new_message(doc, document)?;
    message.insert(MessageKey::Author, author.to_string())?;
    message.insert(MessageKey::Ts, schema::ts_value(now))?;
    if let Some((thread, reply)) = copy {
        message.insert(MessageKey::AlsoInThread, thread.to_string())?;
        message.insert(MessageKey::CopyOf, reply.to_string())?;
    }
    // The body is a char CRDT, so two peers typing in it keep both texts
    // (`MURMURE-004`, `MURMURE-005`).
    let content = message.insert_container(MessageKey::Content, LoroText::new())?;
    content.insert(0, &draft.text)?;
    mention::write(doc, &content, &draft.mentions, channel)?;
    style::write(doc, &content, &draft.styles)?;
    attachment::write(&message, attachments)?;
    // Created empty here, so no reaction ever creates a container, and
    // two first reactors never race for one (`MURMURE-256`).
    message.insert_container(MessageKey::Reactions, LoroMap::new())?;
    // The summary and the view read the marks as written.
    Ok((id, mention::read(&content, channel), style::read(&content)))
}

/// Write `notice` into the map of a message.
pub(super) fn write_notice(
    message: &Fields<MessageKey>,
    notice: Notice,
) -> Result<(), MurmureError> {
    match notice {
        Notice::MemberAdded { member } => {
            message.insert(MessageKey::Notice, NoticeKind::MemberAdded.as_str())?;
            message.insert(MessageKey::Member, member.to_string())?;
        }
        Notice::MemberLeft => {
            message.insert(MessageKey::Notice, NoticeKind::MemberLeft.as_str())?;
        }
    }
    Ok(())
}

/// The notice a message carries: `Some(None)` for a message a member wrote,
/// and `None` for a notice this build cannot read, which is skipped.
fn notice_of(map: &Fields<MessageKey>) -> Option<Option<Notice>> {
    let Some(word) = schema::string(map, MessageKey::Notice) else {
        return Some(None);
    };
    match NoticeKind::parse(&word)? {
        NoticeKind::MemberAdded => {
            let member = Id::<User>::parse_str(&schema::string(map, MessageKey::Member)?).ok()?;
            Some(Some(Notice::MemberAdded { member }))
        }
        NoticeKind::MemberLeft => Some(Some(Notice::MemberLeft)),
    }
}

/// The message of `doc` that names `call`, `None` when the segment holds none.
pub(super) fn call_message(doc: &LoroDoc, call: Id<ambre_core::id::Call>) -> Option<Id<Message>> {
    let wanted = call.to_string();
    let list = crate::logic::document::schema::root_list(doc, Root::Messages);
    (0..list.len()).find_map(|index| {
        let map = list.get(index).and_then(schema::fields_of::<MessageKey>)?;
        if schema::string(&map, MessageKey::Call).as_deref() != Some(wanted.as_str()) {
            return None;
        }
        identity_of(&map).map(|(id, _)| id)
    })
}

/// The map of the message `id` in `doc`, `None` when the segment holds none.
pub(super) fn message_map(doc: &LoroDoc, id: Id<Message>) -> Option<Fields<MessageKey>> {
    let wanted = id.to_string();
    let list = crate::logic::document::schema::root_list(doc, Root::Messages);
    (0..list.len()).find_map(|index| {
        let map = list.get(index).and_then(schema::fields_of::<MessageKey>)?;
        (schema::string(&map, MessageKey::Id).as_deref() == Some(wanted.as_str())).then_some(map)
    })
}

/// The activity summary of a reaction (`MURMURE-093`): it names no one.
pub(super) fn reaction_summary() -> ActivitySummary {
    ActivitySummary {
        kind: ActivityKind::Reaction,
        mentions: Vec::new(),
        mentions_all: ambre_bus::MentionScope::Named,
        anchor: None,
        call: None,
    }
}

/// The activity summary of a new message (`MURMURE-081`). It has kind content,
/// lists each user its marks name once in text order, and says whether the
/// channel itself is named. An `@channel` lists no member (`MURMURE-230`).
pub(super) fn summary_of(marked: &[Mention]) -> ActivitySummary {
    let mut mentions: Vec<Id<User>> = Vec::new();
    let mut mentions_all = ambre_bus::MentionScope::Named;
    for mention in marked {
        match &mention.target {
            MentionTarget::User(user) if !mentions.contains(user) => mentions.push(*user),
            MentionTarget::User(_) => {}
            MentionTarget::Channel => mentions_all = ambre_bus::MentionScope::All,
        }
    }
    ActivitySummary {
        kind: ActivityKind::Content,
        mentions,
        mentions_all,
        anchor: None,
        call: None,
    }
}
