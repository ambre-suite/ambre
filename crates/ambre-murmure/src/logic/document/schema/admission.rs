//! The version gate of a Murmure document: the read of its version, the
//! migrations a stale one runs, and the import that admits it
//! (`ambre-spec-schema-version.md`).

use super::{HeaderKey, Root, header, held_root_map, string};
use crate::logic::error::MurmureError;
use crate::{DocumentKind, SCHEMA_VERSION};
use ambre_core::crdt::CrdtName as _;
use ambre_core::id::{Channel, Document, Id, Space};
use ambre_core::schema::{
    SCHEMA_VERSION_ABSENT, Schema, SchemaError, SchemaMigration, SchemaVerdict, migrate_schema,
    migration_peer, verdict,
};
use ambre_core::{LoroPayloadRef, Version};
use ambre_crdt::Fields;
use loro::{LoroDoc, LoroValue, ValueOrContainer};

/// Murmure's migration registry: one row per version bump, appended never
/// rewritten.
///
/// A document with no version reads as 0 (`SCHEMA-005`). No Murmure document
/// was ever written without one, so the walk finds no step from 0 and
/// refuses it. Version 1 is the first layout. Version 2 adds the fresh
/// link receipts of a thread. Version 3 adds the mark of a space, two keys
/// of its `space` map (`MURMURE-770`). Version 4 derives the identifier of a
/// message.
///
/// Version 5 adds the pins of a channel (`MURMURE-338`), and the delete of a
/// listed channel in its catalogue entry (`MURMURE-961`). It also adds the topic
/// and the category of a private channel (`MURMURE-967`).
///
/// A step writes no operation (`MURMURE-566`). Each member signs its own
/// writes, and the check refuses a change under any other identity, so a
/// migration's writes would never travel. A later step therefore reads the
/// document as it is and keeps its stamp.
pub(crate) const MIGRATIONS: &[SchemaMigration<LoroDoc>] = &[
    SchemaMigration {
        from: Version::new(1),
        to: Version::new(2),
        apply: fresh_receipts_v2,
    },
    SchemaMigration {
        from: Version::new(2),
        to: Version::new(3),
        apply: space_mark_v3,
    },
    SchemaMigration {
        from: Version::new(3),
        to: Version::new(4),
        apply: derived_ids_v4,
    },
    SchemaMigration {
        from: Version::new(4),
        to: Version::new(5),
        apply: pins_v5,
    },
];

/// Version 1 to 2: a segment and an amendments document may hold the
/// `thread_receipts` root (`MURMURE-739`).
///
/// The step writes nothing. A version 1 document holds no such root, and its
/// one `thread_receipt` per root reads as a set of one.
fn fresh_receipts_v2(_doc: &LoroDoc) -> Result<(), String> {
    Ok(())
}

/// Version 2 to 3: the `space` map may carry the mark of the space
/// (`MURMURE-770`).
///
/// The step writes nothing (`MURMURE-566`). An older space holds no mark. An
/// absent mark draws the initials of the name, as version 2 drew no mark.
fn space_mark_v3(_doc: &LoroDoc) -> Result<(), String> {
    Ok(())
}

/// Version 3 to 4: a message identifier derives from the operation that
/// creates its map, and a copy names its reply under `copy_of`
/// (`MURMURE-002`, `MURMURE-538`).
///
/// The step writes nothing (`MURMURE-566`). No channel of an earlier version
/// is held before the MVP, so no identifier is derived again. A copy of an
/// earlier version names no reply, and an edit of its reply leaves it as is.
fn derived_ids_v4(_doc: &LoroDoc) -> Result<(), String> {
    Ok(())
}

/// Version 4 to 5: a `meta` document may hold the `pinned` root
/// (`MURMURE-338`), and a catalogue entry may hold `deleted_at`
/// (`MURMURE-961`). The `channel` root of a private channel may hold a topic
/// and a category (`MURMURE-967`).
///
/// The step writes nothing (`MURMURE-566`). An older channel holds no such
/// root, and reads as one with no pin. An older entry reads as one no owner
/// deleted. An older private channel reads as one with no topic, outside every
/// category.
fn pins_v5(_doc: &LoroDoc) -> Result<(), String> {
    Ok(())
}

/// The key of a fresh link receipt in a `thread_receipts` root: the thread it
/// proves, and the member who wrote it (`MURMURE-739`). Each member writes
/// under their own key alone, so no member erases or shadows another's
/// receipt. The root holds one entry per thread and member at most.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FreshKey {
    pub(crate) thread: Id<Document>,
    pub(crate) by: Id<ambre_core::id::User>,
}

impl FreshKey {
    /// The map key, as the engine writes it: the thread, `:`, the member.
    pub(crate) fn spell(self) -> String {
        format!("{}:{}", self.thread, self.by)
    }

    /// The key `key` spells, or `None` for any other spelling. A reader looks
    /// a key up as written, so a second spelling would be a second entry.
    pub(crate) fn parse(key: &str) -> Option<Self> {
        let (thread, by) = key.split_once(':')?;
        let parsed = Self {
            thread: Id::<Document>::parse_str(thread).ok()?,
            by: Id::<ambre_core::id::User>::parse_str(by).ok()?,
        };
        (parsed.spell() == key).then_some(parsed)
    }
}

/// The fresh link receipts the `thread_receipts` root of `doc` holds, each
/// with the thread its key names (`MURMURE-739`). A value that is no
/// signature proves nothing, and is left out.
pub(crate) fn fresh_receipts(doc: &LoroDoc) -> Vec<ambre_bus::LinkReceipt> {
    let Some(root) = held_root_map(doc, Root::ThreadReceipts.as_str()) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    root.for_each(|key, value| {
        let signature = match value {
            ValueOrContainer::Value(LoroValue::String(hex)) => {
                ambre_core::FixedBytes::<ambre_core::Signature>::from_hex(&hex).ok()
            }
            _ => None,
        };
        if let (Some(key), Some(signature)) = (FreshKey::parse(key), signature) {
            found.push(ambre_bus::LinkReceipt {
                thread: key.thread,
                signature,
            });
        }
    });
    found
}

/// The schema version a document carries.
///
/// Absent reads as [`SCHEMA_VERSION_ABSENT`] (`SCHEMA-005`). A register this
/// build cannot read is refused, never read as absent (`SCHEMA-013`).
///
/// # Errors
/// [`SchemaError::VersionUnreadable`] for a non-integer, a container, or an
/// integer outside `u32`.
pub fn read_version(doc: &LoroDoc) -> Result<Version<Schema>, SchemaError> {
    let Some(found) = doc
        .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .get(ambre_core::schema::MetaKey::SchemaVersion.as_str())
    else {
        return Ok(SCHEMA_VERSION_ABSENT);
    };
    match found {
        ValueOrContainer::Value(LoroValue::I64(n)) => u32::try_from(n)
            .map(Version::<Schema>::new)
            .map_err(|_| SchemaError::VersionUnreadable {
                found: format!("the integer {n}"),
            }),
        ValueOrContainer::Value(other) => Err(SchemaError::VersionUnreadable {
            found: format!("{other:?}"),
        }),
        ValueOrContainer::Container(_) => Err(SchemaError::VersionUnreadable {
            found: "a container".to_owned(),
        }),
    }
}

/// Import `payload` into a fresh document and check its header, before the
/// engine holds it. The one-payload case of [`admit_all`].
///
/// # Errors
/// Every refusal of [`admit_all`].
pub(crate) fn admit(
    payload: LoroPayloadRef<'_>,
    kind: DocumentKind,
    channel_id: Id<Channel>,
    document_id: Id<Document>,
) -> Result<LoroDoc, MurmureError> {
    admit_all(&[payload], kind, channel_id, document_id)
}

/// Import every payload into a fresh document, in order, and check its header
/// before the engine holds it.
///
/// A document opened over the relay arrives as a snapshot and a replay, so the
/// check runs once on the whole. The order is the foundation's. The CRDT
/// engine reads the bytes first (`SCHEMA-014`). The version then decides
/// whether the rest is readable (`MURMURE-019`). The kind and the channel come
/// last (`MURMURE-027`). The document is returned only on success, so a
/// refusal leaves the channel as it was.
///
/// # Errors
/// [`SchemaError::PayloadRejected`] for bytes Loro refuses, the version
/// refusals of [`SchemaError`], [`MurmureError::WrongKind`],
/// [`MurmureError::HeaderMalformed`], and [`MurmureError::ForeignChannel`].
pub(crate) fn admit_all(
    payloads: &[LoroPayloadRef<'_>],
    kind: DocumentKind,
    channel_id: Id<Channel>,
    document_id: Id<Document>,
) -> Result<LoroDoc, MurmureError> {
    admit_with(kind, channel_id, document_id, |doc| {
        payloads
            .iter()
            .try_for_each(|&payload| import_bytes(doc, payload, document_id))
    })
}

/// [`admit_all`], with the document filled by `fill` rather than from bytes.
/// A segment's signed deltas pass the authorship check on the way in (the
/// Murmure messages spec).
///
/// # Errors
/// Every refusal of `fill` and of [`admit_all`].
pub(crate) fn admit_with(
    kind: DocumentKind,
    channel_id: Id<Channel>,
    document_id: Id<Document>,
    fill: impl FnOnce(&LoroDoc) -> Result<(), MurmureError>,
) -> Result<LoroDoc, MurmureError> {
    let doc = import_current(fill)?;
    let header = header(&doc);
    check_kind(&header, kind, document_id)?;
    let found_channel = string(&header, HeaderKey::Channel)
        .and_then(|s| Id::<Channel>::parse_str(&s).ok())
        .ok_or(MurmureError::HeaderMalformed {
            document_id,
            key: HeaderKey::Channel,
        })?;
    if found_channel != channel_id {
        // A document of another channel would read as a valid one of this
        // channel. The warn is the one trace a misrouted document leaves.
        tracing::warn!(
            "[Murmure] document {document_id} names channel {found_channel}, not {channel_id}; refused"
        );
        return Err(MurmureError::ForeignChannel {
            document_id,
            expected: channel_id,
            found: found_channel,
        });
    }
    Ok(doc)
}

/// Import every payload of a space document, in order, and check its header
/// before the engine holds it. The same order as [`admit_all`]: the bytes,
/// the version, the kind, then the space the header names.
///
/// # Errors
/// Every refusal of [`admit_all`], with [`MurmureError::ForeignSpace`] in
/// place of the foreign channel.
pub(crate) fn admit_space(
    payloads: &[LoroPayloadRef<'_>],
    space_id: Id<Space>,
) -> Result<LoroDoc, MurmureError> {
    let document_id = space_id.document_id();
    admit_space_with(space_id, |doc| {
        payloads
            .iter()
            .try_for_each(|&payload| import_bytes(doc, payload, document_id))
    })
}

/// [`admit_space`], with the document filled by `fill` rather than from
/// bytes. The signed deltas of an opening space pass the PeerID check on the
/// way in (`AUTHOR-037`).
///
/// # Errors
/// Every refusal of `fill` and of [`admit_space`].
pub(crate) fn admit_space_with(
    space_id: Id<Space>,
    fill: impl FnOnce(&LoroDoc) -> Result<(), MurmureError>,
) -> Result<LoroDoc, MurmureError> {
    let document_id = space_id.document_id();
    let doc = import_current(fill)?;
    let header = header(&doc);
    check_kind(&header, DocumentKind::Space, document_id)?;
    let found = string(&header, HeaderKey::Space)
        .and_then(|s| Id::<Space>::parse_str(&s).ok())
        .ok_or(MurmureError::HeaderMalformed {
            document_id,
            key: HeaderKey::Space,
        })?;
    if found != space_id {
        tracing::warn!("[Murmure] document {document_id} names space {found}; refused");
        return Err(MurmureError::ForeignSpace { document_id, found });
    }
    Ok(doc)
}

/// Import one payload of Loro bytes into `doc`.
///
/// # Errors
/// [`SchemaError::PayloadRejected`] for bytes the CRDT engine refuses.
pub(crate) fn import_bytes(
    doc: &LoroDoc,
    payload: LoroPayloadRef<'_>,
    document_id: Id<Document>,
) -> Result<(), MurmureError> {
    // A snapshot may carry the relay's numbers before its Loro bytes; the
    // document is the bytes past them.
    crate::logic::sequence::import(doc, payload).map_err(|e| {
        tracing::warn!("[Murmure] document {document_id} rejected by the CRDT engine: {e:?}");
        SchemaError::PayloadRejected
    })?;
    Ok(())
}

/// Fill a fresh document with `fill`, and bring it to the compiled version or
/// refuse it (`SCHEMA-014`, `MURMURE-019`).
fn import_current(
    fill: impl FnOnce(&LoroDoc) -> Result<(), MurmureError>,
) -> Result<LoroDoc, MurmureError> {
    import_through(MIGRATIONS, SCHEMA_VERSION, fill)
}

/// [`import_current`] over the registry `steps`, up to `target`. A test hands
/// it a step and a target of its own, so the walk stays proved while
/// [`MIGRATIONS`] holds none.
pub(crate) fn import_through(
    steps: &[SchemaMigration<LoroDoc>],
    target: Version<Schema>,
    fill: impl FnOnce(&LoroDoc) -> Result<(), MurmureError>,
) -> Result<LoroDoc, MurmureError> {
    let doc = LoroDoc::new();
    fill(&doc)?;
    let found = read_version(&doc)?;
    match verdict(found, target) {
        SchemaVerdict::Current => {}
        SchemaVerdict::Newer => {
            return Err(SchemaError::DocumentTooNew {
                document: found,
                binary: target,
            }
            .into());
        }
        SchemaVerdict::Older => {
            // Every peer migrates one document under one identity, derived
            // from its heads, so two peers write the same operations
            // (`AUTHOR-024`). No write of this session can land before its
            // own PeerID replaces it (`AUTHOR-029`).
            let heads = doc.oplog_frontiers();
            doc.set_peer_id(
                migration_peer(heads.iter().map(|id| {
                    (
                        ambre_core::PeerId::new(id.peer),
                        ambre_core::OpCounter::new(id.counter),
                    )
                }))
                .get(),
            )?;
            migrate_schema(steps, found, target, &doc)?;
        }
    }
    Ok(doc)
}

/// Refuse a header that names another kind, or none.
fn check_kind(
    header: &Fields<HeaderKey>,
    kind: DocumentKind,
    document_id: Id<Document>,
) -> Result<(), MurmureError> {
    let found = string(header, HeaderKey::Kind).ok_or(MurmureError::HeaderMalformed {
        document_id,
        key: HeaderKey::Kind,
    })?;
    if found != kind.as_str() {
        return Err(MurmureError::WrongKind {
            document_id,
            expected: kind,
            found,
        });
    }
    Ok(())
}
