//! The check itself: each operation of a delta against the rules of its
//! signer (`ambre-spec-op-authorship.md`). The reads of the peer registry and
//! of the thread fields those rules rest on sit here too.

use super::placing::{appended, lands_whole};
use crate::logic::document::schema::{self, AmendmentKey, DeletedBy, Fields, MessageKey, Root};
use crate::logic::reaction;
use crate::{Refusal, Signer};
use ambre_core::authorship::PeerEntry;
use ambre_core::crdt::CrdtName;
use ambre_core::crdt::{ContainerName, FoundationRoot};
use ambre_core::hash::HashSet;
use ambre_core::id::{Document, Id, Message, User};
use loro::json::{JsonOpContent, JsonSchema, ListOp, MapOp};
use loro::{
    Container, ContainerID, ContainerType, ID, Index, LoroDoc, LoroValue, ValueOrContainer,
    VersionVector,
};

/// The thread names one delta writes at most: a link writes one
/// (`MURMURE-894`, `ambre-spec-budgets.md section 6`).
pub(crate) const MAX_THREAD_NAMES_PER_DELTA: usize = 1;

/// How many thread names `update` writes: each `thread` field of a message,
/// and each record of the `threads` root of amendments.
fn thread_names(update: &JsonSchema) -> usize {
    update
        .changes
        .iter()
        .flat_map(|change| &change.ops)
        .filter(|op| match (&op.container, &op.content) {
            (ContainerID::Normal { .. }, JsonOpContent::Map(MapOp::Insert { key, .. })) => {
                MessageKey::parse(key) == Some(MessageKey::Thread)
            }
            (root, JsonOpContent::Map(MapOp::Insert { .. })) => {
                is_root(root, Root::Threads, ContainerType::Map)
            }
            _ => false,
        })
        .count()
}

/// Check every operation of `update` against what its signer may write.
///
/// `registered` names the user a PeerID of an earlier session stands for, as
/// the registry of the segment holds it. `reactions` says whether a container
/// is the `reactions` map of a message the segment holds. `thread_of` reads
/// the `thread` field of a message map the segment holds, `None` for any
/// other container. `held` reads what the segment holds already: its header,
/// its operations and its message identifiers. The check takes no document,
/// so it copies none (`MURMURE-226`). Every client runs it on the same delta,
/// so every client reaches the same verdict (`MURMURE-079`).
///
/// # Errors
/// The first [`Refusal`] an operation earns.
pub(crate) fn check(
    update: &JsonSchema,
    signer: Signer,
    registered: impl Fn(ambre_core::PeerId) -> Option<Id<User>>,
    reactions: impl Fn(&ContainerID) -> bool,
    call_ends: impl Fn(&ContainerID) -> bool,
    thread_of: impl Fn(&ContainerID) -> Option<ThreadField>,
    held: Held<'_>,
) -> Result<(), Refusal> {
    let user = signer.user.ok_or(Refusal::Unattributed)?;
    if update
        .changes
        .iter()
        .any(|c| c.id.peer != signer.peer.get())
    {
        return Err(Refusal::NotSigners);
    }
    if !lands_whole(update, held.version) {
        return Err(Refusal::Waiting);
    }
    if !appended(update, Root::Messages, held.at, held.placed) {
        return Err(Refusal::Misplaced);
    }
    // A link names one thread, in the root or in the record of a locked one.
    // A writer who names threads faster than an owner erases them then pays
    // a delta per name, under the rate of the relay (`MURMURE-894`).
    if thread_names(update) > MAX_THREAD_NAMES_PER_DELTA {
        return Err(Refusal::ThreadNames);
    }
    // A container this session created is the signer's own.
    let owner = |peer: ambre_core::PeerId| {
        if peer == signer.peer {
            Some(user)
        } else {
            registered(peer)
        }
    };
    let mut created: HashSet<&ContainerID> = HashSet::default();
    let mut authored: HashSet<&ContainerID> = HashSet::default();
    // The `reactions` maps of the messages this delta creates.
    let mut fresh: HashSet<&ContainerID> = HashSet::default();
    // The `call_end` maps of the call messages this delta creates.
    let mut fresh_ends: HashSet<&ContainerID> = HashSet::default();
    for op in update.changes.iter().flat_map(|c| &c.ops) {
        match &op.container {
            id @ ContainerID::Normal { peer, .. } => {
                // A reactions map is open to every member, each under their
                // own key (`MURMURE-094`).
                if fresh.contains(id) || reactions(id) {
                    reaction_allowed(&op.content, user)?;
                    continue;
                }
                // The end of a call is open to every member, each under their own
                // key, and is never removed (`MURMURE-593`).
                if fresh_ends.contains(id) || call_ends(id) {
                    end_allowed(&op.content, user)?;
                    continue;
                }
                // A message, its body and every child of it belong to the
                // user whose PeerID created them. Its `thread` field is the
                // one exception (`MURMURE-255`), with the link receipt the
                // delta that sets it carries (`MURMURE-733`).
                if owner(ambre_core::PeerId::new(*peer)) != Some(user) {
                    let current = thread_of(id);
                    if thread_set(&op.content, current) || receipt_set(&op.content, current) {
                        continue;
                    }
                    return Err(Refusal::ForeignMessage);
                }
                match &op.content {
                    JsonOpContent::Map(MapOp::Insert { key, value })
                        if MessageKey::parse(key) == Some(MessageKey::Author) =>
                    {
                        if !names(value, user) {
                            return Err(Refusal::ForeignAuthor);
                        }
                        authored.insert(id);
                    }
                    // A message takes its identifier once, with its map: the one
                    // the operation that creates the map derives. No other map
                    // derives it, so the check reads the delta alone, and every
                    // peer reaches one verdict whatever it holds (`MURMURE-678`,
                    // audit `W408`).
                    JsonOpContent::Map(MapOp::Insert { key, value })
                        if MessageKey::parse(key) == Some(MessageKey::Id) =>
                    {
                        let message = match value {
                            LoroValue::String(text) => message_key(text),
                            _ => None,
                        };
                        if !created.contains(id)
                            || message.is_none()
                            || message != schema::message_id(held.document, id)
                        {
                            return Err(Refusal::MessageId);
                        }
                    }
                    // A copy names its reply once, with its map (`MURMURE-538`).
                    JsonOpContent::Map(MapOp::Insert { key, value })
                        if MessageKey::parse(key) == Some(MessageKey::CopyOf) =>
                    {
                        let named = match value {
                            LoroValue::String(text) => message_key(text),
                            _ => None,
                        };
                        if !created.contains(id) || named.is_none() {
                            return Err(Refusal::MessageId);
                        }
                    }
                    JsonOpContent::Map(MapOp::Delete { key })
                        if matches!(
                            MessageKey::parse(key),
                            Some(MessageKey::Id | MessageKey::CopyOf)
                        ) =>
                    {
                        return Err(Refusal::MessageId);
                    }
                    // The map comes with its message, and is never replaced:
                    // a new one would drop every member's reaction. It is the
                    // container its own operation creates, never one held
                    // already, or the rule of reactions would reach it.
                    JsonOpContent::Map(MapOp::Insert { key, value })
                        if MessageKey::parse(key) == Some(MessageKey::Reactions) =>
                    {
                        match value {
                            LoroValue::Container(map)
                                if created.contains(id)
                                    && creates(map, ID::new(signer.peer.get(), op.counter)) =>
                            {
                                fresh.insert(map);
                            }
                            _ => return Err(Refusal::ForeignReaction),
                        }
                    }
                    JsonOpContent::Map(MapOp::Delete { key })
                        if MessageKey::parse(key) == Some(MessageKey::Reactions) =>
                    {
                        return Err(Refusal::ForeignReaction);
                    }
                    // The map comes with its call message, and is never replaced: a
                    // new one would drop the end another member wrote.
                    JsonOpContent::Map(MapOp::Insert { key, value })
                        if MessageKey::parse(key) == Some(MessageKey::CallEnd) =>
                    {
                        match value {
                            LoroValue::Container(map)
                                if created.contains(id)
                                    && creates(map, ID::new(signer.peer.get(), op.counter)) =>
                            {
                                fresh_ends.insert(map);
                            }
                            _ => return Err(Refusal::ForeignCallEnd),
                        }
                    }
                    JsonOpContent::Map(MapOp::Delete { key })
                        if MessageKey::parse(key) == Some(MessageKey::CallEnd) =>
                    {
                        return Err(Refusal::ForeignCallEnd);
                    }
                    _ => {}
                }
            }
            root if is_root(root, Root::Messages, ContainerType::List) => match &op.content {
                JsonOpContent::List(ListOp::Insert { value, .. }) => {
                    for (offset, item) in value.iter().enumerate() {
                        let LoroValue::Container(id) = item else {
                            return Err(Refusal::ForeignAuthor);
                        };
                        // A message is the map its own operation creates.
                        let counter = i32::try_from(offset)
                            .ok()
                            .and_then(|offset| op.counter.checked_add(offset))
                            .ok_or(Refusal::Malformed)?;
                        if !creates(id, ID::new(signer.peer.get(), counter)) {
                            return Err(Refusal::Malformed);
                        }
                        created.insert(id);
                    }
                }
                _ => return Err(Refusal::Removed),
            },
            root if is_root(root, FoundationRoot::Peers, ContainerType::Map) => {
                entry_allowed(&op.content, signer.peer, user)?;
            }
            root if is_root(root, Root::ThreadReceipts, ContainerType::Map) => {
                fresh_allowed(&op.content, user, held.named)?;
            }
            // The header and the version register are the creating delta's
            // alone, and no other root is a segment's (`MURMURE-679`).
            root => founding_allowed(root, op, signer.peer, held.founding, held.version).or_else(
                |refusal| {
                    if (held.repeats)(root, &op.content) {
                        Ok(())
                    } else {
                        Err(refusal)
                    }
                },
            )?,
        }
    }
    // A message this delta creates carries its signer as author.
    if created.iter().any(|id| !authored.contains(id)) {
        return Err(Refusal::ForeignAuthor);
    }
    Ok(())
}

/// Check every operation of an amendments delta against what its signer may
/// write (`features/ambre-spec-murmure-messages.md section 3`, step 6).
///
/// `author_of` names the author the locked segment holds for a message key,
/// `None` when it holds no such message. An entry is created under the key of
/// one of the signer's own messages, and only its creator's user writes in it.
/// `thread_of` reads the thread a message key already names, in the segment or
/// in the `threads` root. Any member names an absent one (`MURMURE-484`).
///
/// # Errors
/// The first [`Refusal`] an operation earns. [`Refusal::NotInSegment`] marks an
/// entry of a message the segment does not hold (`MURMURE-013`).
/// [`Refusal::ForeignMessage`] marks one of another author (`MURMURE-253`).
/// [`Refusal::ForeignRoot`] marks a write to the header after the creating
/// delta (`MURMURE-679`).
pub(crate) fn check_amendments(
    update: &JsonSchema,
    signer: Signer,
    registered: impl Fn(ambre_core::PeerId) -> Option<Id<User>>,
    author_of: impl Fn(Id<Message>) -> Option<Id<User>>,
    thread_of: impl Fn(Id<Message>) -> ThreadField,
    held: Held<'_>,
) -> Result<(), Refusal> {
    let user = signer.user.ok_or(Refusal::Unattributed)?;
    if update
        .changes
        .iter()
        .any(|c| c.id.peer != signer.peer.get())
    {
        return Err(Refusal::NotSigners);
    }
    if !lands_whole(update, held.version) {
        return Err(Refusal::Waiting);
    }
    for op in update.changes.iter().flat_map(|c| &c.ops) {
        match &op.container {
            ContainerID::Normal { peer, .. } => {
                let owner = if *peer == signer.peer.get() {
                    Some(user)
                } else {
                    registered(ambre_core::PeerId::new(*peer))
                };
                if owner != Some(user) {
                    return Err(Refusal::ForeignMessage);
                }
                // An author deletes under their own name. A removal by a
                // moderator is the moderation feature's, and no build writes
                // it yet.
                if let JsonOpContent::Map(MapOp::Insert { key, value }) = &op.content
                    && AmendmentKey::parse(key) == Some(AmendmentKey::By)
                    && !matches!(value, LoroValue::String(s) if s.as_str() == DeletedBy::Author.as_str())
                {
                    return Err(Refusal::ForeignMessage);
                }
            }
            root if is_root(root, Root::Amendments, ContainerType::Map) => match &op.content {
                JsonOpContent::Map(MapOp::Insert {
                    key,
                    value: LoroValue::Container(entry),
                }) => match message_key(key).and_then(&author_of) {
                    // An entry is the map its own operation creates.
                    _ if !creates(entry, ID::new(signer.peer.get(), op.counter)) => {
                        return Err(Refusal::Malformed);
                    }
                    None => return Err(Refusal::NotInSegment),
                    Some(author) if author != user => return Err(Refusal::ForeignMessage),
                    Some(_) => {}
                },
                _ => return Err(Refusal::Removed),
            },
            root if is_root(root, Root::Threads, ContainerType::Map) => match &op.content {
                JsonOpContent::Map(MapOp::Insert {
                    key,
                    value: LoroValue::String(value),
                }) => {
                    let Some(message) = message_key(key).filter(|m| author_of(*m).is_some()) else {
                        return Err(Refusal::NotInSegment);
                    };
                    let takes = Id::<Document>::parse_str(value)
                        .is_ok_and(|thread| thread_of(message).takes(thread));
                    if !takes {
                        return Err(Refusal::ForeignMessage);
                    }
                }
                _ => return Err(Refusal::Removed),
            },
            // The link receipt of a recorded thread rides in the delta that
            // records it, while no thread is named (`MURMURE-733`).
            root if is_root(root, Root::Receipts, ContainerType::Map) => match &op.content {
                JsonOpContent::Map(MapOp::Insert {
                    key,
                    value: LoroValue::String(value),
                }) => {
                    let Some(message) = message_key(key).filter(|m| author_of(*m).is_some()) else {
                        return Err(Refusal::NotInSegment);
                    };
                    let takes = thread_of(message) == ThreadField::Unset
                        && ambre_core::FixedBytes::<ambre_core::Signature>::from_hex(value).is_ok();
                    if !takes {
                        return Err(Refusal::ForeignMessage);
                    }
                }
                _ => return Err(Refusal::Removed),
            },
            root if is_root(root, FoundationRoot::Peers, ContainerType::Map) => {
                entry_allowed(&op.content, signer.peer, user)?;
            }
            root if is_root(root, Root::ThreadReceipts, ContainerType::Map) => {
                fresh_allowed(&op.content, user, held.named)?;
            }
            // The header and the version register are the creating delta's
            // alone, and no other root is an amendments document's
            // (`MURMURE-679`).
            root => founding_allowed(root, op, signer.peer, held.founding, held.version)?,
        }
    }
    Ok(())
}

/// The message an amendment or a thread key names, spelled as the engine
/// writes an identifier. Any other spelling names no message: a reader looks
/// the key up as written, and would never find it.
fn message_key(key: &str) -> Option<Id<Message>> {
    Id::<Message>::parse_str(key)
        .ok()
        .filter(|id| id.to_string() == key)
}

/// Whether a document holds its header yet, as the check reads it before the
/// first operation of a delta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Founding {
    /// The `header` and the `meta` roots are empty: the next delta creates
    /// the document.
    Blank,
    /// The document holds a header, written once by its creating delta.
    Founded,
}

impl Founding {
    /// What `doc` holds now.
    pub(crate) fn of(doc: &LoroDoc) -> Self {
        let empty = |name: &str| schema::held_root_map(doc, name).is_none_or(|map| map.is_empty());
        if empty(Root::Header.as_str()) && empty(FoundationRoot::Meta.as_str()) {
            Self::Blank
        } else {
            Self::Founded
        }
    }
}

/// What the document a delta goes to holds already, as the check of a message
/// identifier and of a root write reads it. Lookups alone, never the document
/// (`MURMURE-226`).
#[derive(Clone, Copy)]
pub(crate) struct Held<'a> {
    /// Whether the document held a header before the delta. Read once, so
    /// the creating delta that writes every key of it passes whole.
    pub(super) founding: Founding,
    /// The operations the document holds already. An operation it holds is
    /// an echo or a replay, which Loro drops on import.
    pub(super) version: &'a VersionVector,
    /// The document the delta writes. A new message derives its identifier
    /// in it (`MURMURE-002`).
    pub(super) document: Id<Document>,
    /// Whether a root the document holds names the thread, or records it.
    /// A fresh link receipt of any other thread is refused (`MURMURE-739`).
    pub(super) named: &'a dyn Fn(Id<Document>) -> bool,
    /// The version the given dependencies name, `None` when the document
    /// lacks one of them.
    pub(super) at: &'a dyn Fn(&[ID]) -> Option<VersionVector>,
    /// How many messages of the list the given version holds. The list only
    /// grows, so this is the end a writer at that version appended at
    /// (`MURMURE-890`).
    pub(super) placed: &'a dyn Fn(&VersionVector) -> usize,
    /// Whether a write to a founding root repeats what the document holds
    /// there (`MURMURE-956`).
    pub(super) repeats: &'a dyn Fn(&ContainerID, &JsonOpContent) -> bool,
}

/// Whether the write `content` to `root` repeats what the segment `doc` holds
/// there (`MURMURE-956`). Two members can both found a segment its creator left
/// empty. Their headers differ by the time alone, which nothing reads.
pub(super) fn repeats_founding(doc: &LoroDoc, root: &ContainerID, content: &JsonOpContent) -> bool {
    let ContainerID::Root { name, .. } = root else {
        return false;
    };
    let JsonOpContent::Map(MapOp::Insert { key, value }) = content else {
        return false;
    };
    let header = is_root(root, Root::Header, ContainerType::Map);
    if header && key == schema::HeaderKey::CreatedAt.as_str() {
        return matches!(value, LoroValue::I64(_));
    }
    (header || is_root(root, FoundationRoot::Meta, ContainerType::Map))
        && matches!(
            schema::held_root_map(doc, name).and_then(|map| map.get(key)),
            Some(ValueOrContainer::Value(held)) if held == *value
        )
}

/// Whether `content` adds a fresh link receipt that `user` may write
/// (`MURMURE-739`). The key names a thread the document names and `user`
/// alone, and the value reads as a signature. A member thus rewrites only
/// their own entry, and erases or shadows no other member's. A receipt that
/// counts stays beside every one that does not. No entry is removed.
fn fresh_allowed(
    content: &JsonOpContent,
    user: Id<User>,
    named: &dyn Fn(Id<Document>) -> bool,
) -> Result<(), Refusal> {
    let JsonOpContent::Map(MapOp::Insert {
        key,
        value: LoroValue::String(value),
    }) = content
    else {
        return Err(Refusal::ForeignReceipt);
    };
    let takes = schema::FreshKey::parse(key).is_some_and(|key| key.by == user && named(key.thread))
        && ambre_core::FixedBytes::<ambre_core::Signature>::from_hex(value).is_ok();
    if takes {
        Ok(())
    } else {
        Err(Refusal::ForeignReceipt)
    }
}

/// Whether `container` is the one the operation `op` creates. Loro names a
/// created container after its operation, and refuses an update that names
/// another one. A container held already would let a delta reach it through
/// the rule of a fresh one (`MURMURE-681`).
pub(super) fn creates(container: &ContainerID, op: ID) -> bool {
    matches!(container, ContainerID::Normal { peer, counter, .. } if *peer == op.peer && *counter == op.counter)
}

/// Whether a write to the root `root` is allowed. The creating delta writes
/// plain values in the `header` and the `meta` roots. An operation the
/// document holds already is an echo. Every other root write is refused
/// (`MURMURE-679`).
pub(super) fn founding_allowed(
    root: &ContainerID,
    op: &loro::json::JsonOp,
    peer: ambre_core::PeerId,
    founding: Founding,
    version: &VersionVector,
) -> Result<(), Refusal> {
    let founding_root = is_root(root, Root::Header, ContainerType::Map)
        || is_root(root, FoundationRoot::Meta, ContainerType::Map);
    if !founding_root {
        return Err(Refusal::ForeignRoot);
    }
    if version.includes_id(ID::new(peer.get(), op.counter)) {
        return Ok(());
    }
    match (&op.content, founding) {
        (JsonOpContent::Map(MapOp::Insert { value, .. }), Founding::Blank)
            if !matches!(value, LoroValue::Container(_)) =>
        {
            Ok(())
        }
        _ => Err(Refusal::ForeignRoot),
    }
}

/// The one message map of `segment` that holds the identifier `key`. `None`
/// when no map holds it, or when two do: a check then names no author, and
/// refuses rather than pick one (`MURMURE-678`).
fn sole_message(segment: &LoroDoc, key: Id<Message>) -> Option<Fields<MessageKey>> {
    let key = key.to_string();
    let key = key.as_str();
    let list = schema::held_root_list(segment, Root::Messages)?;
    let mut found = (0..list.len())
        .filter_map(|index| list.get(index).and_then(schema::fields_of::<MessageKey>))
        .filter(|map| schema::string(map, MessageKey::Id).as_deref() == Some(key));
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

/// The author `segment` holds for the message `key` names, `None` when it
/// holds no such message, or holds the identifier twice.
pub(crate) fn author_in(segment: &LoroDoc, key: Id<Message>) -> Option<Id<User>> {
    let map = sole_message(segment, key)?;
    Id::<User>::parse_str(&schema::string(&map, MessageKey::Author)?).ok()
}

/// What a message's `thread` field holds, as the check reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ThreadField {
    /// No thread is named yet.
    Unset,
    /// The thread document the field names.
    Names(Id<Document>),
    /// A value no reader takes for a document. It is set, so it takes no
    /// other.
    Unreadable,
}

impl ThreadField {
    /// The field as `stored` holds it, `None` for an absent one.
    pub(super) fn read(stored: Option<String>) -> Self {
        stored.map_or(Self::Unset, |stored| {
            Id::<Document>::parse_str(&stored).map_or(Self::Unreadable, Self::Names)
        })
    }

    /// Whether the field takes `thread`: an absent field takes any, and a
    /// set one the same again (`MURMURE-108`).
    pub(super) fn takes(self, thread: Id<Document>) -> bool {
        match self {
            Self::Unset => true,
            Self::Names(set) => set == thread,
            Self::Unreadable => false,
        }
    }
}

/// The `thread` field `segment` holds for the message `key` names, unset
/// when it holds no such message or no thread. The check of a thread asks
/// [`author_in`] first, so an identifier held twice never reaches here.
pub(super) fn thread_in(segment: &LoroDoc, key: Id<Message>) -> ThreadField {
    ThreadField::read(
        sole_message(segment, key).and_then(|map| schema::string(&map, MessageKey::Thread)),
    )
}

/// Whether a message of the segment `doc` names `thread` in its `thread`
/// field.
pub(super) fn names_thread(doc: &LoroDoc, thread: Id<Document>) -> bool {
    let Some(list) = schema::held_root_list(doc, Root::Messages) else {
        return false;
    };
    let wanted = thread.to_string();
    (0..list.len()).any(|index| match list.get(index) {
        Some(ValueOrContainer::Container(Container::Map(map))) => {
            schema::string(&Fields::<MessageKey>::new(map), MessageKey::Thread).as_deref()
                == Some(wanted.as_str())
        }
        _ => false,
    })
}

/// Whether a write to another author's message sets its `thread` field to a
/// thread document, where `current` is what the field holds. An absent field
/// takes one, and a set one takes the same again (`MURMURE-108`).
///
/// The verdict reads the field as the receiver holds it. A member who sets a
/// first value thus refuses every other one, the relay's included. The relay
/// links one document per root (`SRV-214`), so only one value is due.
fn thread_set(content: &JsonOpContent, current: Option<ThreadField>) -> bool {
    let JsonOpContent::Map(MapOp::Insert {
        key,
        value: LoroValue::String(value),
    }) = content
    else {
        return false;
    };
    let Some(current) = current else {
        return false;
    };
    MessageKey::parse(key) == Some(MessageKey::Thread)
        && Id::<Document>::parse_str(value).is_ok_and(|thread| current.takes(thread))
}

/// Whether a write to another author's message sets its link receipt while
/// its `thread` field is absent, as the receiver holds it (`MURMURE-733`).
/// The delta that sets the field thus carries the receipt, and no later
/// delta of another member replaces it.
fn receipt_set(content: &JsonOpContent, current: Option<ThreadField>) -> bool {
    let JsonOpContent::Map(MapOp::Insert {
        key,
        value: LoroValue::String(value),
    }) = content
    else {
        return false;
    };
    current == Some(ThreadField::Unset)
        && MessageKey::parse(key) == Some(MessageKey::Receipt)
        && ambre_core::FixedBytes::<ambre_core::Signature>::from_hex(value).is_ok()
}

/// The `thread` field of `id` when it is a message map of `doc`, `None` for
/// any other container.
pub(crate) fn thread_field(doc: &LoroDoc, id: &ContainerID) -> Option<ThreadField> {
    let path = doc.get_path_to_container(id)?;
    let [(list, _), (_, Index::Seq(_))] = path.as_slice() else {
        return None;
    };
    if !is_root(list, Root::Messages, ContainerType::List) {
        return None;
    }
    let Some(Container::Map(map)) = doc.get_container(id.clone()) else {
        return None;
    };
    Some(ThreadField::read(schema::string(
        &Fields::new(map),
        MessageKey::Thread,
    )))
}

/// Whether a registry write is the signer's own: its PeerID's key alone. An
/// entry that reads as one must name the signer. An unreadable one names
/// nobody, so it grants nothing.
pub(super) fn entry_allowed(
    content: &JsonOpContent,
    peer: ambre_core::PeerId,
    user: Id<User>,
) -> Result<(), Refusal> {
    let JsonOpContent::Map(MapOp::Insert { key, value }) = content else {
        return Err(Refusal::ForeignEntry);
    };
    if *key != ambre_core::PeerKey::of(peer).as_str() {
        return Err(Refusal::ForeignEntry);
    }
    let claimed = match value {
        LoroValue::Binary(bytes) => PeerEntry::from_bytes(bytes),
        _ => None,
    };
    match claimed {
        Some(entry) if entry.user != user => Err(Refusal::ForeignEntry),
        _ => Ok(()),
    }
}

/// Whether a write to a `reactions` map is the signer's own: an entry under
/// their key, set to a plain value or removed.
fn reaction_allowed(content: &JsonOpContent, user: Id<User>) -> Result<(), Refusal> {
    let own = |key: &str| reaction::ReactionKey::read(key).map(|(writer, _)| writer) == Some(user);
    match content {
        JsonOpContent::Map(MapOp::Insert { key, value })
            if own(key) && !matches!(value, LoroValue::Container(_)) =>
        {
            Ok(())
        }
        JsonOpContent::Map(MapOp::Delete { key }) if own(key) => Ok(()),
        _ => Err(Refusal::ForeignReaction),
    }
}

/// Whether `content` writes the end of `user` alone: an insert of a plain value under
/// their own key (`MURMURE-593`). An end is never deleted.
fn end_allowed(content: &JsonOpContent, user: Id<User>) -> Result<(), Refusal> {
    match content {
        JsonOpContent::Map(MapOp::Insert { key, value })
            if crate::logic::call::is_own_end(key, user)
                && !matches!(value, LoroValue::Container(_)) =>
        {
            Ok(())
        }
        _ => Err(Refusal::ForeignCallEnd),
    }
}

/// The messages a JSON update creates, in operation order. A message takes
/// its identity once, when it is created, so a later write never names it.
pub(crate) fn created_messages(update: &JsonSchema) -> Vec<Id<Message>> {
    update
        .changes
        .iter()
        .flat_map(|c| &c.ops)
        .filter_map(|op| match &op.content {
            JsonOpContent::Map(MapOp::Insert {
                key,
                value: LoroValue::String(id),
            }) if MessageKey::parse(key) == Some(MessageKey::Id) => {
                Id::<Message>::parse_str(id).ok()
            }
            _ => None,
        })
        .collect()
}

/// Each message `update` creates, with the operation that created its map:
/// the map whose `id` the update writes (`MURMURE-674`). The engine numbers
/// these alone, with no walk of the segment.
pub(crate) fn created_with_ops(update: &JsonSchema) -> Vec<(Id<Message>, ID)> {
    update
        .changes
        .iter()
        .flat_map(|c| &c.ops)
        .filter_map(|op| match (&op.container, &op.content) {
            (
                ContainerID::Normal { peer, counter, .. },
                JsonOpContent::Map(MapOp::Insert {
                    key,
                    value: LoroValue::String(id),
                }),
            ) if MessageKey::parse(key) == Some(MessageKey::Id) => Id::<Message>::parse_str(id)
                .ok()
                .map(|id| (id, ID::new(*peer, *counter))),
            _ => None,
        })
        .collect()
}

/// Whether `value` is the identifier of `user`.
fn names(value: &LoroValue, user: Id<User>) -> bool {
    matches!(value, LoroValue::String(s) if Id::<User>::parse_str(s).is_ok_and(|u| u == user))
}

pub(super) fn is_root(id: &ContainerID, root: impl ContainerName, kind: ContainerType) -> bool {
    matches!(id, ContainerID::Root { name, container_type } if name.as_str() == root.as_str() && *container_type == kind)
}

/// The user the registry of `doc` names for `peer`, `None` when its entry is
/// absent or unreadable (`AUTHOR-006`).
pub(crate) fn registered(doc: &LoroDoc, peer: ambre_core::PeerId) -> Option<Id<User>> {
    let ValueOrContainer::Value(LoroValue::Binary(bytes)) =
        schema::held_root_map(doc, FoundationRoot::Peers.as_str())?
            .get(ambre_core::PeerKey::of(peer).as_str())?
    else {
        return None;
    };
    PeerEntry::from_bytes(&bytes).map(|entry| entry.user)
}

/// Whether the registry of `doc` leaves the PeerID of `signer` free for its
/// session (`AUTHOR-033`). A blank document holds no registry, and claims
/// nothing.
pub(crate) fn peer_unclaimed(doc: &LoroDoc, signer: Signer) -> bool {
    schema::held_root_map(doc, FoundationRoot::Peers.as_str()).is_none_or(|registry| {
        ambre_crdt::session::peer_unclaimed(&registry, signer.peer, &signer.nonce)
    })
}

/// The operations a JSON update holds, per PeerID: where they start, and
/// where they end.
pub(crate) fn range(update: &JsonSchema) -> (VersionVector, VersionVector) {
    let mut start = VersionVector::new();
    let mut end = VersionVector::new();
    for change in &update.changes {
        let peer = change.id.peer;
        let from = change.id.counter;
        let to = from.saturating_add(i32::try_from(change.op_len()).unwrap_or(i32::MAX));
        if start.get(&peer).is_none_or(|s| *s > from) {
            start.insert(peer, from);
        }
        if end.get(&peer).is_none_or(|e| *e < to) {
            end.insert(peer, to);
        }
    }
    (start, end)
}
