//! What the comments read off the document
//! (`features/ambre-spec-prose-comments.md`).
//!
//! A thread is an entry of `annots` holding its replies, and its anchor is a
//! mark of its own key, `cm:{id}`, over the passage. The mark is the position;
//! the anchor fields of the entry are a cache of it (`PROSE-FEAT-075`).
//! Nothing in this module writes.

use ambre_core::StoredAsI64;
use ambre_core::crdt::CrdtName;
use ambre_core::index::{self, Axis, Len, Pos};
use std::collections::HashMap;

use crate::message::DocChar;
use ambre_core::id::{Comment, Id, Reply, User};
use ambre_crdt::authored::Binder;
use loro::{Container, LoroDoc, LoroList, TreeID, ValueOrContainer};

use crate::logic::Roots;
use crate::logic::document::{self, AnnotKey, Fields, ReplyKey};
use ambre_core::ThreadState;

use crate::logic::document::mark::MarkRoot;
use crate::logic::outcome::block_id;
use crate::message::MarkKey;
use crate::message::{AnchorState, CommentReply, CommentThread, ReplyOwner, Resolver};
use ambre_bus::{Authored, Instant};
use ambre_core::Flag as _;

/// The mark key of thread `id`.
#[must_use]
pub(crate) fn mark_key(id: &Id<Comment>) -> MarkKey {
    MarkKey::new(format!(
        "{}:{}",
        MarkRoot::Comment.as_str(),
        id.to_hyphenated()
    ))
}

/// The thread a mark key names, when it is a comment's.
fn thread_of_key(key: &str) -> Option<Id<Comment>> {
    let (root, id) = key.split_once(':')?;
    if MarkRoot::parse(root)? != MarkRoot::Comment {
        return None;
    }
    Id::<Comment>::parse_str(id).ok()
}

/// Where a mark sits: a block and a span in its own offsets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Span {
    pub block: TreeID,
    pub start: Pos<DocChar>,
    pub end: Pos<DocChar>,
}

/// The entry of thread `id`, when `annots` holds one of that kind.
#[must_use]
pub(crate) fn entry(
    document: &LoroDoc,
    roots: &Roots,
    id: &Id<Comment>,
) -> Option<Fields<AnnotKey>> {
    let annots = document::annots_read(document, roots)?;
    let Some(ValueOrContainer::Container(Container::Map(map))) = annots.get(&id.to_hyphenated())
    else {
        return None;
    };
    let map = Fields::new(map);
    (document::kind_of(&map) == Some(document::AnnotKind::Comment)).then_some(map)
}

/// The reply list of an entry.
#[must_use]
pub(crate) fn replies_of(entry: &Fields<AnnotKey>) -> Option<LoroList> {
    match entry.get(AnnotKey::Replies) {
        Some(ValueOrContainer::Container(Container::List(list))) => Some(list),
        _ => None,
    }
}

/// The place of a reply in its thread's list, the head being zero.
#[derive(PartialEq, Eq)]
pub enum ReplySlot {}

impl Axis for ReplySlot {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ReplySlot");
}

/// Every place of a reply list, the head first.
#[must_use]
pub(crate) fn reply_slots(list: &LoroList) -> index::Span<ReplySlot> {
    Len::<ReplySlot>::of(list.len()).span()
}

/// Reply `slot` of a list.
#[must_use]
pub(crate) fn reply_at(list: &LoroList, slot: Pos<ReplySlot>) -> Option<Fields<ReplyKey>> {
    match list.get(slot.to_usize()) {
        Some(ValueOrContainer::Container(Container::Map(map))) => Some(Fields::new(map)),
        _ => None,
    }
}

/// The user a reply binds to (`PROSE-FEAT-358`, `AUTHOR-039`). Every write to
/// it must resolve to the user its `user_id` field names. A reply another
/// member wrote inside, or one naming someone else, binds to nobody.
#[must_use]
pub(crate) fn reply_author(map: &Fields<ReplyKey>, binder: &Binder<'_>) -> Option<Id<User>> {
    let stored = Id::<User>::parse_str(&document::read_string(map, ReplyKey::User)?).ok()?;
    let keys = [
        ReplyKey::Id,
        ReplyKey::Author,
        ReplyKey::User,
        ReplyKey::Created,
        ReplyKey::Edited,
        ReplyKey::Text,
    ];
    binder.author(map, &keys).filter(|user| *user == stored)
}

/// One reply as the view reads it, or `None` for a map missing a field or
/// bound to no author.
fn read_reply(map: &Fields<ReplyKey>, binder: &Binder<'_>) -> Option<CommentReply> {
    let user_id = reply_author(map, binder)?;
    let text = match map.get(ReplyKey::Text) {
        Some(ValueOrContainer::Container(Container::Text(text))) => text.to_string(),
        _ => String::new(),
    };
    Some(CommentReply {
        reply_id: Id::<Reply>::parse_str(&document::read_string(map, ReplyKey::Id)?).ok()?,
        author: document::read_string(map, ReplyKey::Author)
            .and_then(|name| ambre_core::Validated::<ambre_core::DisplayName>::parse(&name).ok()),
        user_id,
        owner: ReplyOwner::from_bool(binder.own() == Some(user_id)),
        created_at: Instant::<Authored>::from_i64(
            document::read_i64(map, ReplyKey::Created).unwrap_or(0),
        ),
        edited_at: document::read_i64(map, ReplyKey::Edited).map(Instant::<Authored>::from_i64),
        text,
    })
}

/// The replies of a thread, in the list's own order (`PROSE-FEAT-186`).
#[must_use]
pub(crate) fn replies(entry: &Fields<AnnotKey>, binder: &Binder<'_>) -> Vec<CommentReply> {
    let Some(list) = replies_of(entry) else {
        return Vec::new();
    };
    reply_slots(&list)
        .into_iter()
        .filter_map(|slot| reply_at(&list, slot))
        .filter_map(|map| read_reply(&map, binder))
        .collect()
}

/// Every thread the document holds, marked or not.
#[must_use]
pub(crate) fn all(document: &LoroDoc, roots: &Roots) -> Vec<Id<Comment>> {
    let Some(annots) = document::annots_read(document, roots) else {
        return Vec::new();
    };
    let mut ids: Vec<Id<Comment>> = annots
        .keys()
        .filter_map(|key| Id::<Comment>::parse_str(&key).ok())
        .filter(|id| entry(document, roots, id).is_some())
        .collect();
    ambre_core::order::sort_by_id(&mut ids, |id| *id);
    ids
}

/// The cached anchor of an entry.
#[must_use]
pub(crate) fn cached(entry: &Fields<AnnotKey>) -> Option<Span> {
    let block =
        TreeID::try_from(document::read_string(entry, AnnotKey::AnchorBlock)?.as_str()).ok()?;
    let start =
        Pos::<DocChar>::new(u32::try_from(document::read_i64(entry, AnnotKey::AnchorStart)?).ok()?);
    let end =
        Pos::<DocChar>::new(u32::try_from(document::read_i64(entry, AnnotKey::AnchorEnd)?).ok()?);
    Some(Span { block, start, end })
}

/// Every run of a comment mark in `blocks`, in the order given: the thread,
/// the block, and the run's span.
#[must_use]
pub(crate) fn runs(document: &LoroDoc, blocks: &[TreeID]) -> Vec<(Id<Comment>, Span)> {
    let mut out = Vec::new();
    for id in blocks {
        let mut offset = Pos::<DocChar>::ZERO;
        for delta in document::get_block_text(document, id).to_delta() {
            let loro::TextDelta::Insert { insert, attributes } = delta else {
                continue;
            };
            let length = ambre_core::char_len(&insert).as_axis::<DocChar>();
            let end = offset + length;
            for key in attributes.iter().flat_map(|attributes| attributes.keys()) {
                if let Some(thread) = thread_of_key(key) {
                    out.push((
                        thread,
                        Span {
                            block: *id,
                            start: offset,
                            end,
                        },
                    ));
                }
            }
            offset = end;
        }
    }
    out
}

/// The live span of each marked thread: the first block its mark reaches, from
/// the mark's first character there to its last.
#[must_use]
pub(crate) fn live_spans(document: &LoroDoc, blocks: &[TreeID]) -> HashMap<Id<Comment>, Span> {
    spans_of(&runs(document, blocks))
}

/// The live span of each thread among `runs`, as [`live_spans`] reads it.
fn spans_of(runs: &[(Id<Comment>, Span)]) -> HashMap<Id<Comment>, Span> {
    let mut out: HashMap<Id<Comment>, Span> = HashMap::new();
    for &(thread, run) in runs {
        match out.get_mut(&thread) {
            None => {
                out.insert(thread, run);
            }
            Some(span) if span.block == run.block => {
                span.start = span.start.min(run.start);
                span.end = span.end.max(run.end);
            }
            Some(_) => {}
        }
    }
    out
}

/// Every live block, in document order. The bands are left out: a thread is
/// never opened there.
#[must_use]
pub(crate) fn text_blocks(document: &LoroDoc, roots: &Roots) -> Vec<TreeID> {
    // A document without the tree has no block, and the read attaches
    // nothing (`PROSE-142`).
    document::blocks_read(document, roots).map_or_else(Vec::new, |tree| document::flow(&tree))
}

/// Every thread as the view lists it: the marked ones in the order their
/// anchors appear, then the orphans, kept for review (`PROSE-FEAT-202`).
#[must_use]
pub fn threads(document: &LoroDoc, roots: &Roots, binder: &Binder<'_>) -> Vec<CommentThread> {
    let runs = runs(document, &text_blocks(document, roots));
    let spans = spans_of(&runs);
    // A set for each membership test. A peer writes the runs and the
    // threads, and a scan per test made the walk cost their product (audit
    // `W456`).
    let mut order: Vec<Id<Comment>> = Vec::new();
    let mut met: ambre_core::hash::HashSet<Id<Comment>> = ambre_core::hash::HashSet::default();
    for (thread, _) in &runs {
        if met.insert(*thread) {
            order.push(*thread);
        }
    }
    let ids = all(document, roots);
    let known: ambre_core::hash::HashSet<Id<Comment>> = ids.iter().copied().collect();
    let marked = order.iter().filter(|id| known.contains(id)).copied();
    let orphans = ids.iter().filter(|id| !spans.contains_key(id)).copied();
    let mut resolvers = Vec::new();
    let mut threads: Vec<CommentThread> = marked
        .chain(orphans)
        .filter_map(|id| {
            let entry = entry(document, roots, &id)?;
            let live = spans.get(&id).copied();
            let anchor = live.or_else(|| cached(&entry));
            let resolved = document::read_bool(&entry, AnnotKey::Resolved) == Some(true);
            resolvers.push(
                resolved
                    .then(|| binder.writer(entry.map(), AnnotKey::Resolved.as_str()))
                    .flatten(),
            );
            Some(CommentThread {
                comment_id: id,
                anchor_block: anchor.map(|span| block_id(span.block)),
                anchor_start: anchor.map_or(Pos::<DocChar>::ZERO, |span| span.start),
                anchor_end: anchor.map_or(Pos::<DocChar>::ZERO, |span| span.end),
                orphaned: AnchorState::from_bool(live.is_none()),
                resolved: ThreadState::resolved_if(resolved),
                resolver: None,
                replies: replies(&entry, binder),
            })
        })
        .collect();
    // The entry holds no name of who resolved it. The verified writer of the
    // key does, and a message of that member carries their name.
    let named: Vec<Option<Resolver>> = resolvers
        .into_iter()
        .map(|user| resolver(user?, &threads, binder))
        .collect();
    for (thread, resolver) in threads.iter_mut().zip(named) {
        thread.resolver = resolver;
    }
    threads
}

/// `user` as the one who resolved a thread, `None` for another member who
/// wrote no message.
fn resolver(user: Id<User>, threads: &[CommentThread], binder: &Binder<'_>) -> Option<Resolver> {
    if binder.own() == Some(user) {
        return Some(Resolver::Me);
    }
    let mut messages = threads.iter().flat_map(|thread| &thread.replies);
    messages
        .find_map(|message| message.author.clone().filter(|_| message.user_id == user))
        .map(Resolver::Another)
}
