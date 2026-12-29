//! The schema version register of a document, as every application reads it
//! (`ambre-spec-schema-version.md`).
//!
//! `ambre_core::schema` holds the protocol and links no CRDT. This module holds
//! the half that reads the register of a Loro document.

use ambre_core::crdt::{CrdtName as _, FoundationRoot};
use ambre_core::schema::{MetaKey, SCHEMA_VERSION_ABSENT, Schema, SchemaError, migration_peer};
use ambre_core::{LamportStamp, OpCounter, PeerId, PeerKey, Version};
use loro::json::{JsonChange, JsonOpContent, MapOp};
use loro::{ContainerID, ContainerType, Frontiers, ID, IdSpan, LoroDoc, LoroValue};

/// The schema version a document carries, or the refusal when the register is
/// present and unreadable.
///
/// An **absent** register is [`SCHEMA_VERSION_ABSENT`] (`SCHEMA-005`). A
/// present register holding something other than a `u32` earns a refusal
/// instead (`SCHEMA-013`). Reading it as 0 would send a document this build
/// cannot understand down the migration path, and open it.
///
/// # Errors
/// [`SchemaError::VersionUnreadable`] for a register holding a non-integer, a
/// container, or an integer outside `u32`.
pub fn read(doc: &LoroDoc) -> Result<Version<Schema>, SchemaError> {
    let Some(value) = doc
        .get_map(FoundationRoot::Meta.as_str())
        .get(MetaKey::SchemaVersion.as_str())
    else {
        return Ok(SCHEMA_VERSION_ABSENT);
    };
    let found = match value.into_value() {
        Ok(LoroValue::I64(n)) => match u32::try_from(n) {
            Ok(version) => return Ok(Version::new(version)),
            Err(_) => format!("the integer {n}"),
        },
        // A peer writes the register: the error names its kind, never a text
        // of the peer's, since the client console logs it (audit `W447`).
        Ok(LoroValue::String(text)) => format!("a text of {} bytes", text.len()),
        Ok(LoroValue::Binary(bytes)) => format!("{} bytes", bytes.len()),
        Ok(LoroValue::List(_) | LoroValue::Map(_)) => "a list or a map".to_owned(),
        Ok(other) => format!("{other:?}"),
        Err(_) => "a container".to_owned(),
    };
    Err(SchemaError::VersionUnreadable { found })
}

/// The schema version of the build that wrote a document, whatever a session
/// wrote into the register since (`SCHEMA-021`, audit `W444`).
///
/// No session writes the register honestly: a scaffolding and a migration each
/// write it, under an identity of their own. An editor that writes it anyway
/// would have every member refuse the document. So a register a session wrote
/// last is read past, down to the last honest write the history holds.
///
/// Nothing is written back. A repair on each peer's copy would be an operation
/// the others lack, and every later edit of that peer would wait on it.
///
/// # Errors
/// Those of [`read`].
pub fn written(doc: &LoroDoc) -> Result<Version<Schema>, SchemaError> {
    let last = doc
        .get_map(FoundationRoot::Meta.as_str())
        .get_last_editor(MetaKey::SchemaVersion.as_str());
    if last.is_none_or(|peer| writer(doc, PeerId::new(peer)) == Writer::Build) {
        return read(doc);
    }
    let history = doc.oplog_vv();
    history
        .iter()
        .filter(|(peer, _)| writer(doc, PeerId::new(**peer)) == Writer::Build)
        .flat_map(|(peer, end)| doc.export_json_in_id_span(IdSpan::new(*peer, 0, *end)))
        .filter_map(|change| last_stamp(&change))
        .max()
        .map_or_else(|| read(doc), |(_, version)| Ok(version))
}

/// What an identity of the history is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Writer {
    /// A scaffolding or a migration.
    Build,
    /// Any other writer.
    Session,
}

/// What `peer` is in the history of `doc`.
///
/// A migration takes the hash of the heads it starts from, which is what its
/// first change depends on. No session can pick its PeerID, so none passes for
/// one (`SCHEMA-020`). A scaffolding depends on nothing, and no registry entry
/// names it.
fn writer(doc: &LoroDoc, peer: PeerId) -> Writer {
    let Some(first) = doc.get_change(ID::new(peer.get(), 0)) else {
        return Writer::Session;
    };
    let registered = || {
        doc.get_map(FoundationRoot::Peers.as_str())
            .get_last_editor(PeerKey::of(peer).as_str())
            == Some(peer.get())
    };
    match first.deps.is_empty() {
        true if registered() => Writer::Session,
        true => Writer::Build,
        false if identity_after(&first.deps) == peer => Writer::Build,
        false => Writer::Session,
    }
}

/// The last version `change` writes into the register, with the Lamport time
/// that orders it.
fn last_stamp(change: &JsonChange) -> Option<(LamportStamp, Version<Schema>)> {
    let register = ContainerID::new_root(FoundationRoot::Meta.as_str(), ContainerType::Map);
    change.ops.iter().rev().find_map(|op| {
        let JsonOpContent::Map(MapOp::Insert { key, value }) = &op.content else {
            return None;
        };
        if op.container != register || key != MetaKey::SchemaVersion.as_str() {
            return None;
        }
        let version = u32::try_from(*value.as_i64()?).ok()?;
        let offset = u32::try_from(op.counter.checked_sub(change.id.counter)?).ok()?;
        let lamport = change.lamport.checked_add(offset)?;
        Some((LamportStamp::new(lamport.into()), Version::new(version)))
    })
}

/// The identity a migration of `doc` writes under (`SCHEMA-020`).
#[must_use]
pub fn migration_identity(doc: &LoroDoc) -> PeerId {
    identity_after(&doc.oplog_frontiers())
}

fn identity_after(heads: &Frontiers) -> PeerId {
    migration_peer(
        heads
            .iter()
            .map(|id| (PeerId::new(id.peer), OpCounter::new(id.counter))),
    )
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "version_tests.rs"]
mod tests;
