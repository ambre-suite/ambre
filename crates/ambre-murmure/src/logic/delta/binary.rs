//! The check of a binary delta: one on a channel `meta` document or on a
//! space document (`MURMURE-876`, `MURMURE-877`).
//!
//! Both documents travel as binary Loro updates, which name their
//! operations only once imported. Both are small, so the check imports the
//! delta into a copy of the document and reads what it wrote there. Every
//! client runs it on the same delta and the same document, so every client
//! reaches the same verdict (`MURMURE-079`).

use super::authorship::{Founding, creates, entry_allowed, founding_allowed, is_root};
use super::placing::appended;
use super::{Refusal, Signer, binary_by, peer_unclaimed};
use crate::logic::channel::read_pin;
use crate::logic::document::schema::{
    self, ChannelKey, EntryKey, Root, SegmentKey, SegmentState, SpaceKey,
};
use crate::logic::space::read_deleted_at;
use ambre_core::crdt::{CrdtName as _, FoundationRoot};
use ambre_core::id::{Id, Message, User};
use ambre_core::{DeltaBytes, Payload};
use loro::json::{JsonOp, JsonOpContent, JsonSchema, ListOp, MapOp};
use loro::{
    ContainerID, ContainerTrait as _, ContainerType, ID, LoroDoc, LoroValue, VersionVector,
};

/// The kind of document a binary delta goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Binary {
    /// The `meta` document of a channel: its header, its name and its
    /// segments (`MURMURE-876`).
    Meta,
    /// The document of a space: its header, its mark and its catalogue
    /// (`MURMURE-877`).
    Space,
}

/// Check a binary delta of `doc` against what its signer may write. A
/// refused delta changes nothing: the check reads a copy of `doc`.
///
/// # Errors
/// The first [`Refusal`] an operation earns.
pub(crate) fn check_binary(
    doc: &LoroDoc,
    kind: Binary,
    payload: &Payload<DeltaBytes>,
    signer: Signer,
) -> Result<(), Refusal> {
    if !binary_by(payload, signer.peer) {
        return Err(Refusal::NotSigners);
    }
    if !peer_unclaimed(doc, signer) {
        return Err(Refusal::PeerClaimed);
    }
    let user = signer.user.ok_or(Refusal::Unattributed)?;
    let copy = doc.fork();
    let before = copy.oplog_vv();
    // An update Loro holds back for a missing operation names no operation
    // yet, so nothing it would write later is checked (`MURMURE-878`). The
    // refusal is not for good: the operation may come at a later open
    // (`AUTHOR-052`).
    let status = copy
        .import(payload.as_bytes())
        .map_err(|_| Refusal::Malformed)?;
    if status.pending.is_some() {
        return Err(Refusal::Waiting);
    }
    let update = copy
        .export_json_updates_without_peer_compression(&before, &copy.oplog_vv())
        .map_err(|_| Refusal::Malformed)?;
    operations_allowed(doc, kind, &update, signer.peer, user, || Some(copy))
}

/// Check the operations of `update`, which lands whole on `doc`, against what
/// `user` may write in it under `peer`. `after` is `doc` once the update
/// landed, asked for only when a rule reads it.
///
/// # Errors
/// The first [`Refusal`] an operation earns.
pub(super) fn operations_allowed(
    doc: &LoroDoc,
    kind: Binary,
    update: &JsonSchema,
    peer: ambre_core::PeerId,
    user: Id<User>,
    after: impl FnOnce() -> Option<LoroDoc>,
) -> Result<(), Refusal> {
    let held = Context {
        founding: Founding::of(doc),
        version: doc.oplog_vv(),
        peer,
    };
    let mut fresh: Vec<ContainerID> = Vec::new();
    for op in update.changes.iter().flat_map(|c| &c.ops) {
        match &op.container {
            root if is_root(root, FoundationRoot::Peers, ContainerType::Map) => {
                entry_allowed(&op.content, peer, user)?;
            }
            root if is_root(root, Root::Header, ContainerType::Map)
                || is_root(root, FoundationRoot::Meta, ContainerType::Map) =>
            {
                founding_allowed(root, op, peer, held.founding, &held.version)?;
            }
            container => match kind {
                Binary::Meta => meta_allowed(doc, container, op, &held, &mut fresh)?,
                Binary::Space => space_allowed(container, op)?,
            },
        }
    }
    if kind == Binary::Meta {
        // An entry lands at the end of the list its writer held, so an
        // entry placed ahead takes over no channel (`MURMURE-010`). Two
        // concurrent closes each append, and every client keeps both.
        let at = |deps: &[ID]| doc.frontiers_to_vv(&loro::Frontiers::from(deps.to_vec()));
        let placed = |seen: &VersionVector| {
            schema::held_root_list(doc, Root::Segments).map_or(0, |list| {
                (0..list.len())
                    .filter_map(|index| list.get_id_at(index))
                    .filter(|id| seen.includes_id(*id))
                    .count()
            })
        };
        if !appended(update, Root::Segments, &at, &placed) {
            return Err(Refusal::ForeignRoot);
        }
        // A close marks the active segment closing in the delta that lists
        // its successor, so a channel that had an active segment keeps one.
        if has_active(doc) && !after().is_some_and(|after| has_active(&after)) {
            return Err(Refusal::ForeignRoot);
        }
    }
    Ok(())
}

/// What the document held before the delta, as each rule reads it.
struct Context {
    founding: Founding,
    version: VersionVector,
    peer: ambre_core::PeerId,
}

impl Context {
    /// Whether the document holds `op` already: an echo, which Loro drops.
    fn echo(&self, op: &JsonOp) -> bool {
        self.version
            .includes_id(ID::new(self.peer.get(), op.counter))
    }
}

/// Whether one operation on a `meta` document is allowed (`MURMURE-876`).
///
/// * The `channel` map takes a name. Its type is the creating delta's alone.
/// * The `segments` list takes new entries, each the map its own operation
///   creates. It takes no delete.
/// * The `pinned` map takes a whole pin under the identifier of its message,
///   and the delete of one (`MURMURE-338`).
/// * A new entry takes any of its fields. An entry held already moves its
///   state forward, takes its amendments once, and folds those amendments
///   alone.
/// * Every other container is refused.
fn meta_allowed(
    doc: &LoroDoc,
    container: &ContainerID,
    op: &JsonOp,
    held: &Context,
    fresh: &mut Vec<ContainerID>,
) -> Result<(), Refusal> {
    if held.echo(op) {
        return Ok(());
    }
    if is_root(container, Root::Channel, ContainerType::Map) {
        return match &op.content {
            JsonOpContent::Map(MapOp::Insert { key, value })
                if !matches!(value, LoroValue::Container(_)) =>
            {
                match ChannelKey::parse(key) {
                    Some(ChannelKey::Name | ChannelKey::Topic | ChannelKey::Category) => Ok(()),
                    Some(ChannelKey::Type) if held.founding == Founding::Blank => Ok(()),
                    _ => Err(Refusal::ForeignRoot),
                }
            }
            JsonOpContent::Map(MapOp::Delete { key })
                if ChannelKey::parse(key).is_some_and(|key| key != ChannelKey::Type) =>
            {
                Ok(())
            }
            _ => Err(Refusal::ForeignRoot),
        };
    }
    if is_root(container, Root::Segments, ContainerType::List) {
        let JsonOpContent::List(ListOp::Insert { value, .. }) = &op.content else {
            return Err(Refusal::ForeignRoot);
        };
        for (offset, item) in value.iter().enumerate() {
            let LoroValue::Container(id) = item else {
                return Err(Refusal::ForeignRoot);
            };
            let counter = i32::try_from(offset)
                .ok()
                .and_then(|offset| op.counter.checked_add(offset))
                .ok_or(Refusal::Malformed)?;
            if !creates(id, ID::new(held.peer.get(), counter)) {
                return Err(Refusal::Malformed);
            }
            fresh.push(id.clone());
        }
        return Ok(());
    }
    if is_root(container, Root::Pinned, ContainerType::Map) {
        let allowed = match &op.content {
            JsonOpContent::Map(MapOp::Insert { key, value }) => read_pin(key, value).is_some(),
            JsonOpContent::Map(MapOp::Delete { key }) => Id::<Message>::parse_str(key).is_ok(),
            _ => false,
        };
        return allowed.then_some(()).ok_or(Refusal::ForeignRoot);
    }
    if fresh.contains(container) {
        return fresh_entry_allowed(op, held);
    }
    held_entry_allowed(doc, container, op)
}

/// Whether a write to an entry the delta creates is allowed: a field of an
/// entry, and a state that starts a segment. The creating delta of the
/// channel writes its first entry the same way.
fn fresh_entry_allowed(op: &JsonOp, held: &Context) -> Result<(), Refusal> {
    let JsonOpContent::Map(MapOp::Insert { key, value }) = &op.content else {
        return Err(Refusal::ForeignRoot);
    };
    if matches!(value, LoroValue::Container(_)) {
        return Err(Refusal::ForeignRoot);
    }
    match SegmentKey::parse(key) {
        Some(SegmentKey::State) => {
            let active = text(value).and_then(SegmentState::parse) == Some(SegmentState::Active);
            (active || held.founding == Founding::Blank)
                .then_some(())
                .ok_or(Refusal::ForeignRoot)
        }
        Some(_) => Ok(()),
        None => Err(Refusal::ForeignRoot),
    }
}

/// Whether a write to an entry `doc` lists already is allowed. Its state
/// moves forward alone. Its amendments are written once, and again only
/// after a fold erased them. Its fold names its own amendments. Its
/// document and its start never change.
fn held_entry_allowed(doc: &LoroDoc, container: &ContainerID, op: &JsonOp) -> Result<(), Refusal> {
    let entry = listed_entry(doc, container).ok_or(Refusal::ForeignRoot)?;
    let JsonOpContent::Map(MapOp::Insert { key, value }) = &op.content else {
        return Err(Refusal::ForeignRoot);
    };
    let value = text(value).ok_or(Refusal::ForeignRoot)?;
    match SegmentKey::parse(key) {
        Some(SegmentKey::State) => {
            let now = schema::string(&entry, SegmentKey::State)
                .as_deref()
                .and_then(SegmentState::parse);
            let next = SegmentState::parse(value).ok_or(Refusal::ForeignRoot)?;
            now.is_some_and(|now| steps(now, next))
                .then_some(())
                .ok_or(Refusal::ForeignRoot)
        }
        // A fold erased the amendments it names, so a later edit of the
        // segment starts another document (`MURMURE-077`).
        Some(SegmentKey::Amendments) => {
            let named = schema::string(&entry, SegmentKey::Amendments);
            let folded = named.is_some() && named == schema::string(&entry, SegmentKey::Folded);
            (named.as_deref().is_none_or(|named| named == value) || folded)
                .then_some(())
                .ok_or(Refusal::ForeignRoot)
        }
        Some(SegmentKey::Folded) => {
            let own = schema::string(&entry, SegmentKey::Amendments).as_deref() == Some(value);
            let last = schema::string(&entry, SegmentKey::State)
                .as_deref()
                .and_then(SegmentState::parse)
                == Some(SegmentState::Final);
            (own && last).then_some(()).ok_or(Refusal::ForeignRoot)
        }
        _ => Err(Refusal::ForeignRoot),
    }
}

/// The entry of the `segments` list of `doc` that `container` names.
fn listed_entry(doc: &LoroDoc, container: &ContainerID) -> Option<schema::Fields<SegmentKey>> {
    let list = schema::held_root_list(doc, Root::Segments)?;
    (0..list.len())
        .filter_map(|index| list.get(index).and_then(schema::fields_of::<SegmentKey>))
        .find(|entry| entry.map().id() == *container)
}

/// Whether a state may follow `now`: the same state again, or the next one.
/// A segment closes before it is final.
fn steps(now: SegmentState, next: SegmentState) -> bool {
    matches!(
        (now, next),
        (
            SegmentState::Active,
            SegmentState::Active | SegmentState::Closing
        ) | (
            SegmentState::Closing,
            SegmentState::Closing | SegmentState::Final
        ) | (SegmentState::Final, SegmentState::Final)
    )
}

/// Whether `doc` lists an active segment, the one every open reads first.
fn has_active(doc: &LoroDoc) -> bool {
    schema::held_root_list(doc, Root::Segments).is_some_and(|list| {
        (0..list.len())
            .filter_map(|index| list.get(index).and_then(schema::fields_of::<SegmentKey>))
            .any(|entry| {
                schema::string(&entry, SegmentKey::State).as_deref()
                    == Some(SegmentState::Active.as_str())
            })
    })
}

/// Whether one operation on a space document is allowed (`MURMURE-877`).
/// The `space` map takes its name and its mark. The `categories` and the
/// `channels` maps take their entries, each a map Loro merges by its key.
/// Every other container is refused.
fn space_allowed(container: &ContainerID, op: &JsonOp) -> Result<(), Refusal> {
    if is_root(container, Root::Space, ContainerType::Map) {
        return match &op.content {
            JsonOpContent::Map(MapOp::Insert { key, value })
                if !matches!(value, LoroValue::Container(_)) && SpaceKey::parse(key).is_some() =>
            {
                Ok(())
            }
            JsonOpContent::Map(MapOp::Delete { key }) if SpaceKey::parse(key).is_some() => Ok(()),
            _ => Err(Refusal::ForeignRoot),
        };
    }
    // Clients hide a channel and drop its entry on this field, so it holds an
    // instant or nothing (`MURMURE-961`).
    if merged_under(container, Root::Catalogue)
        && let JsonOpContent::Map(MapOp::Insert { key, value }) = &op.content
        && key == EntryKey::DeletedAt.as_str()
        && read_deleted_at(value).is_none()
    {
        return Err(Refusal::ForeignRoot);
    }
    let catalogue = [Root::Categories, Root::Catalogue];
    if catalogue
        .iter()
        .any(|root| is_root(container, *root, ContainerType::Map) || merged_under(container, *root))
    {
        return Ok(());
    }
    Err(Refusal::ForeignRoot)
}

/// The prefix Loro gives the name of a map it merges by its key.
const MERGEABLE: &str = "\u{1f91d}:$";

/// Whether `container` is a map Loro merges by its key under the root map
/// `root`: an entry of a category or of a listed channel.
fn merged_under(container: &ContainerID, root: Root) -> bool {
    match container {
        ContainerID::Root {
            name,
            container_type: ContainerType::Map,
        } => name
            .as_str()
            .strip_prefix(MERGEABLE)
            .and_then(|rest| rest.strip_prefix(root.as_str()))
            .is_some_and(|rest| rest.starts_with('>')),
        _ => false,
    }
}

/// The text of a plain string value.
fn text(value: &LoroValue) -> Option<&str> {
    match value {
        LoroValue::String(text) => Some(text.as_str()),
        _ => None,
    }
}

/// The unit tests of the check of a binary delta.
#[cfg(test)]
#[path = "binary_tests.rs"]
mod tests;
