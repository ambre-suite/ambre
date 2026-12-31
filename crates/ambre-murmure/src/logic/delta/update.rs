//! The JSON update of a segment delta, its signer, its refusal and its codec.

use super::authorship::is_root;
use crate::logic::error::MurmureError;
use ambre_core::crdt::FoundationRoot;
use ambre_core::id::{Id, User};
use ambre_core::version::{Current, OpenRange, Version, VersionKind};
use ambre_core::{DeltaBytes, Payload};
use loro::json::{JsonOpContent, JsonSchema, MapOp};
use loro::{ContainerType, LoroValue};
use serde::Deserialize;
use std::borrow::Cow;

/// The space of Loro's JSON update form, the number a segment delta
/// carries in its `schema_version` field. A space of its own, apart from the
/// document's `SCHEMA_VERSION`: a change of it is a bump of that one
/// (`MURMURE-020`), never the same number.
pub enum JsonUpdate {}

impl VersionKind for JsonUpdate {
    type Repr = u8;
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("JsonSchemaVersion");
}

impl OpenRange for JsonUpdate {}

/// One JSON form this build writes and reads.
impl Current for JsonUpdate {
    const CURRENT: Version<Self> = Version::new(1);
}

/// The Loro JSON schema version a segment delta carries (`MURMURE-227`).
pub const JSON_SCHEMA_VERSION: Version<JsonUpdate> = Version::CURRENT;

/// Who signed a delta, as the Sync worker verified it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Signer {
    /// The only PeerID the operations of the delta may carry (`AUTHOR-012`).
    pub peer: ambre_core::PeerId,
    /// The member the signing key resolves to, `None` when the directory does
    /// not name it (`AUTHOR-013`).
    pub user: Option<Id<User>>,
    /// The session nonce `peer` derives from. A registry entry of `peer` that
    /// another session wrote claims the PeerID (`AUTHOR-033`).
    pub nonce: ambre_core::FixedBytes<ambre_core::SessionNonce>,
}

/// The nonce the test sessions register under, with their signers.
#[cfg(test)]
pub(crate) const TEST_NONCE: ambre_core::FixedBytes<ambre_core::SessionNonce> =
    ambre_core::FixedBytes::from_array([7; 16]);

/// What `write` makes of `from` as `to` holds it too, under the PeerID of
/// `from`, as one segment delta. It depends on nothing `to` lacks, so it
/// lands whole (`MURMURE-885`), and no forgery of a test rides on an
/// earlier one `to` refused.
#[cfg(test)]
pub(crate) fn forged(
    from: &loro::LoroDoc,
    to: &loro::LoroDoc,
    write: impl FnOnce(&loro::LoroDoc),
) -> Payload<DeltaBytes> {
    let held = to.oplog_vv();
    let shared = from.vv_to_frontiers(&held.intersection(&from.oplog_vv()));
    let doc = from.fork_at(&shared).expect("a shared version");
    doc.set_peer_id(from.peer_id()).expect("a PeerID");
    write(&doc);
    doc.commit();
    encode(
        &doc.export_json_updates_without_peer_compression(&held, &doc.oplog_vv())
            .expect("export"),
    )
    .expect("encode")
}

/// Why the check refused a delta. Every refusal leaves the document as it
/// was, since the check runs before import.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    /// A binary Loro update, where a JSON update is due (`MURMURE-224`).
    #[error("a binary update on a document that takes JSON updates")]
    Binary,
    /// A JSON update of a schema version this build does not compile
    /// (`MURMURE-228`).
    #[error("a JSON update of schema version {0}, where this build reads {JSON_SCHEMA_VERSION}")]
    Version(Version<JsonUpdate>),
    /// Bytes that read as no JSON update of the pinned form.
    #[error("bytes that read as no JSON update")]
    Malformed,
    /// A signer the directory does not name, so no message is attributable.
    #[error("a signer the directory does not name")]
    Unattributed,
    /// An operation under another PeerID than its signer's (`AUTHOR-012`).
    #[error("an operation under another PeerID than its signer's")]
    NotSigners,
    /// A message under another author, or with no author (`MURMURE-082`).
    #[error("a message under another author than its signer")]
    ForeignAuthor,
    /// A change to what another user created (`MURMURE-085`, `MURMURE-089`).
    #[error("a change to a message of another author")]
    ForeignMessage,
    /// A registry entry for another PeerID, or naming another user.
    #[error("a registry entry its signer may not write")]
    ForeignEntry,
    /// A message taken out of the list. A delete marks it instead.
    #[error("a message removed from the list")]
    Removed,
    /// A reaction under another member's key, or a `reactions` map replaced
    /// after its message was sent (`MURMURE-094`).
    #[error("a reaction its signer may not write")]
    ForeignReaction,
    /// An end of a call under another member's key, an end removed, or a
    /// `call_end` map replaced after its message was sent (`MURMURE-593`).
    #[error("an end of a call its signer may not write")]
    ForeignCallEnd,
    /// An amendment of a message its locked segment does not hold
    /// (`MURMURE-013`).
    #[error("an amendment of a message its segment does not hold")]
    NotInSegment,
    /// A message identifier written on a map the delta did not create, written
    /// twice, or already held by another message (`MURMURE-002`, `MURMURE-678`).
    #[error("a message identifier its signer may not write")]
    MessageId,
    /// A delta under a PeerID whose registry entry another session wrote
    /// (`AUTHOR-033`). A second preimage of a member's PeerID buys this.
    #[error("a PeerID another session registered")]
    PeerClaimed,
    /// A write to a root container that members may not write. The `header`
    /// and the `meta` roots close once the document is created. A root the
    /// kind of the document does not hold never opens (`MURMURE-679`).
    #[error("a write to a root container its signer may not write")]
    ForeignRoot,
    /// A fresh link receipt under another member's key, of a thread the
    /// document names nowhere, that is no signature, or removed
    /// (`MURMURE-739`).
    #[error("a fresh link receipt its signer may not write")]
    ForeignReceipt,
    /// A delta that waits on an operation the document lacks: Loro would
    /// hold it back and apply it later, with no check (`MURMURE-885`).
    #[error("a delta that waits on an operation the document lacks")]
    Waiting,
    /// A message inserted anywhere but at the end of the list its writer
    /// held: a message placed among older ones reads as said then
    /// (`MURMURE-890`).
    #[error("a message placed before the end of the list its signer held")]
    Misplaced,
    /// A delta that names more threads than a link does (`MURMURE-894`).
    #[error("a delta that names more threads than one link")]
    ThreadNames,
}

impl Refusal {
    /// Whether the delta came from a newer build, so the user is asked to
    /// update (`MURMURE-228`).
    pub fn asks_update(self) -> bool {
        matches!(self, Self::Version(_))
    }
}

/// The bytes of a JSON update, as a segment delta travels.
///
/// The peers stay uncompressed: the check then reads each PeerID where it
/// stands. A registry entry travels as a list of bytes. Loro writes bytes as
/// a tagged string from 1.19 on, and a client on an older Loro refuses it.
///
/// # Errors
/// [`MurmureError::Crdt`] when the update does not serialise.
pub(crate) fn encode(update: &JsonSchema) -> Result<Payload<DeltaBytes>, MurmureError> {
    serde_json::to_vec(&*listed_entries(update))
        .map(Payload::<DeltaBytes>::new)
        .map_err(|e| MurmureError::Crdt(e.to_string()))
}

/// Read a segment delta as a JSON update of the pinned version.
///
/// The version is read first, so an update of a newer build is told apart
/// from bytes no build wrote. A registry entry travels as a list of bytes in
/// JSON, and is read back as bytes, the value the registry holds.
///
/// # Errors
/// [`Refusal::Binary`] for a Loro blob, [`Refusal::Version`] for another
/// schema version, and [`Refusal::Malformed`] for anything else unreadable.
pub(crate) fn read(payload: &Payload<DeltaBytes>) -> Result<JsonSchema, Refusal> {
    #[derive(Deserialize)]
    struct Header {
        schema_version: Version<JsonUpdate>,
    }
    let payload = payload.as_bytes();
    if payload.starts_with(b"loro") || payload.starts_with(crate::logic::sequence::FRAME_MAGIC) {
        return Err(Refusal::Binary);
    }
    let version = serde_json::from_slice::<Header>(payload)
        .map_err(|_| Refusal::Malformed)?
        .schema_version;
    if version != JSON_SCHEMA_VERSION {
        return Err(Refusal::Version(version));
    }
    let mut update: JsonSchema = serde_json::from_slice(payload).map_err(|_| Refusal::Malformed)?;
    if update.peers.is_some() {
        return Err(Refusal::Malformed);
    }
    restore_entries(&mut update);
    Ok(update)
}

/// `update` with each registry entry spelled as a list of bytes, the form
/// [`restore_entries`] reads back. Only the first delta of a session holds an
/// entry, so the others are lent as they are.
fn listed_entries(update: &JsonSchema) -> Cow<'_, JsonSchema> {
    let holds_entry = update.changes.iter().flat_map(|c| &c.ops).any(|op| {
        is_root(&op.container, FoundationRoot::Peers, ContainerType::Map)
            && matches!(
                &op.content,
                JsonOpContent::Map(MapOp::Insert {
                    value: LoroValue::Binary(_),
                    ..
                })
            )
    });
    if !holds_entry {
        return Cow::Borrowed(update);
    }
    let mut update = update.clone();
    for value in registry_values(&mut update) {
        if let LoroValue::Binary(bytes) = value {
            let list: Vec<LoroValue> = bytes.iter().map(|b| i64::from(*b).into()).collect();
            *value = LoroValue::List(list.into());
        }
    }
    Cow::Owned(update)
}

/// Each value `update` writes in the peer registry.
fn registry_values(update: &mut JsonSchema) -> impl Iterator<Item = &mut LoroValue> {
    update
        .changes
        .iter_mut()
        .flat_map(|c| c.ops.iter_mut())
        .filter(|op| is_root(&op.container, FoundationRoot::Peers, ContainerType::Map))
        .filter_map(|op| match &mut op.content {
            JsonOpContent::Map(MapOp::Insert { value, .. }) => Some(value),
            _ => None,
        })
}

/// Turn each registry entry back into the bytes it was written as.
fn restore_entries(update: &mut JsonSchema) {
    for value in registry_values(update) {
        let LoroValue::List(items) = value else {
            continue;
        };
        let bytes: Option<Vec<u8>> = items
            .iter()
            .map(|item| match item {
                LoroValue::I64(b) => u8::try_from(*b).ok(),
                _ => None,
            })
            .collect();
        if let Some(bytes) = bytes {
            *value = LoroValue::Binary(bytes.into());
        }
    }
}

/// The unit tests of the authorship check.
#[cfg(test)]
#[path = "update_tests.rs"]
mod tests;

/// A delta of a fresh session that waits on the one before it, which no
/// document holds, and its signer.
#[cfg(test)]
pub(crate) fn waiting_on_a_lost_one() -> (Payload<DeltaBytes>, crate::Signer) {
    let peer = ambre_core::PeerId::new(0x5CAF);
    let doc = loro::LoroDoc::new();
    doc.set_peer_id(peer.get()).expect("a PeerID");
    let meta = doc.get_map(ambre_core::crdt::CrdtName::as_str(
        ambre_core::crdt::FoundationRoot::Meta,
    ));
    meta.insert("note", 1).expect("a write");
    doc.commit();
    let lost = doc.oplog_vv();
    meta.insert("note", 2).expect("a write");
    doc.commit();
    let update = doc
        .export_json_updates_without_peer_compression(&lost, &doc.oplog_vv())
        .expect("export");
    let signer = crate::Signer {
        nonce: TEST_NONCE,
        peer,
        user: Some(ambre_core::id::Id::mint()),
    };
    (encode(&update).expect("encode"), signer)
}
