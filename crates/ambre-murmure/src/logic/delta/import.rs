//! The import of checked deltas: what a document keeps, the verdict on each
//! arrival, and the order they land in.

use super::{
    Founding, Held, ThreadField, author_in, check, check_amendments, held_identifiers,
    names_thread, peer_unclaimed, registered, thread_field, thread_in,
};
use crate::logic::document::schema::{self, Root};
use crate::logic::error::MurmureError;
use crate::logic::reaction;
use crate::{Refusal, Signer};
use ambre_core::crdt::CrdtName;
use ambre_core::id::{Document, Id, Message};
use ambre_core::{DeltaBytes, LoroPayload, Payload};
use loro::json::JsonSchema;
use loro::{ContainerID, LoroDoc, LoroValue, ValueOrContainer};

/// One payload of a segment, kept until the segment opens.
#[derive(Debug, Clone)]
pub(crate) enum Arrival {
    /// A snapshot, or a delta read back from the local store: Loro bytes,
    /// checked where they came from.
    Bytes(LoroPayload),
    /// A delta a member signed, read and not checked yet.
    Signed { update: JsonSchema, signer: Signer },
}

/// One payload of a binary document, a channel `meta` or a space, kept until
/// the document opens. The signer of a delta stays with its bytes, so the
/// open checks its PeerID (`AUTHOR-037`).
#[derive(Debug, Clone)]
pub(crate) enum Kept {
    /// A snapshot, or a delta read back from the local store: Loro bytes,
    /// checked where they came from.
    Bytes(LoroPayload),
    /// A delta a member signed, whose PeerID is not checked yet.
    Signed {
        payload: Payload<DeltaBytes>,
        signer: Signer,
    },
}

/// Import `kept` into `doc`, in order. A signed delta passes the check of a
/// binary delta of `kind` first, against what `doc` holds so far
/// (`MURMURE-876`, `MURMURE-877`). A refused one is left out and changes
/// nothing (`AUTHOR-037`). So the first session that registers a PeerID
/// keeps it, as in an open document.
///
/// # Errors
/// [`MurmureError::Schema`] for Loro bytes the engine refuses.
pub(crate) fn import_kept(
    doc: &LoroDoc,
    kept: &[Kept],
    document_id: Id<Document>,
    kind: super::Binary,
) -> Result<(), MurmureError> {
    for payload in kept {
        match payload {
            Kept::Bytes(bytes) => {
                crate::logic::document::schema::import_bytes(doc, bytes.borrowed(), document_id)?;
            }
            Kept::Signed { payload, signer } => {
                if let Err(refusal) = super::check_binary(doc, kind, payload, *signer) {
                    tracing::warn!("[Murmure] a delta for {document_id} refused: {refusal}");
                    continue;
                }
                crate::logic::document::schema::import_bytes(doc, payload.into(), document_id)?;
            }
        }
    }
    Ok(())
}

/// What the deltas of a document are checked against.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Rules<'a> {
    /// A segment: its own registry and its own messages, whose `thread`
    /// field any member sets once (`MURMURE-255`).
    Segment,
    /// A thread document: its own registry and its own replies. A reply
    /// starts no thread, so no other member writes in it.
    Thread,
    /// An amendments document: its own registry, and the locked segment that
    /// names the author of each message.
    Amendments { segment: &'a LoroDoc },
}

/// Whether every operation `update` depends on is one `doc` holds, or one
/// an earlier change of `update` writes (`MURMURE-885`). Loro holds back a
/// change that waits on another, and applies it once that one lands with
/// no check run again. So a delta checked against `doc` now must also land
/// now (audit `W421`).
fn lands_whole(doc: &LoroDoc, update: &JsonSchema) -> bool {
    let mut held = doc.oplog_vv();
    update.changes.iter().all(|change| {
        let next = held.get(&change.id.peer).copied().unwrap_or(0);
        let lands =
            change.id.counter <= next && change.deps.iter().all(|dep| held.includes_id(*dep));
        let len = i32::try_from(change.op_len()).unwrap_or(i32::MAX);
        if lands && len > 0 {
            held.extend_to_include_last_id(loro::ID::new(
                change.id.peer,
                change.id.counter.saturating_add(len - 1),
            ));
        }
        lands
    })
}

/// Check `update` against what its signer may write in `doc`, under `rules`.
///
/// # Errors
/// The first [`Refusal`] an operation earns.
pub(crate) fn verdict(
    doc: &LoroDoc,
    rules: Rules<'_>,
    update: &JsonSchema,
    signer: Signer,
) -> Result<(), Refusal> {
    if !peer_unclaimed(doc, signer) {
        return Err(Refusal::PeerClaimed);
    }
    if !lands_whole(doc, update) {
        return Err(Refusal::Waiting);
    }
    let version = doc.oplog_vv();
    let index = std::cell::OnceCell::new();
    let elsewhere = |key: Id<Message>, container: &ContainerID| {
        index
            .get_or_init(|| held_identifiers(doc))
            .get(&key)
            .is_some_and(|maps: &Vec<ContainerID>| maps.iter().any(|map| map != container))
    };
    let named = |thread: Id<Document>| match rules {
        Rules::Segment => names_thread(doc, thread),
        Rules::Thread => false,
        Rules::Amendments { segment } => {
            names_thread(segment, thread)
                || schema::held_root_map(doc, Root::Threads.as_str()).is_some_and(|threads| {
                    let wanted = thread.to_string();
                    let mut found = false;
                    threads.for_each(|_, value| {
                        found |= matches!(
                            value,
                            ValueOrContainer::Value(LoroValue::String(held)) if *held == *wanted
                        );
                    });
                    found
                })
        }
    };
    let placed = |deps: &[loro::ID]| {
        let seen = doc.frontiers_to_vv(&loro::Frontiers::from(deps.to_vec()))?;
        let list = schema::root_list(doc, Root::Messages);
        Some(
            (0..list.len())
                .filter_map(|at| list.get_id_at(at))
                .filter(|id| seen.includes_id(*id))
                .count(),
        )
    };
    let held = Held {
        founding: Founding::of(doc),
        version: &version,
        elsewhere: &elsewhere,
        named: &named,
        placed: &placed,
    };
    match rules {
        Rules::Segment => check(
            update,
            signer,
            |peer| registered(doc, peer),
            |id| reaction::is_map(doc, id),
            |id| crate::logic::call::is_end_map(doc, id),
            |id| thread_field(doc, id),
            held,
        ),
        Rules::Thread => check(
            update,
            signer,
            |peer| registered(doc, peer),
            |id| reaction::is_map(doc, id),
            |_| false,
            |_| None,
            held,
        ),
        Rules::Amendments { segment } => check_amendments(
            update,
            signer,
            |peer| registered(doc, peer),
            |key| author_in(segment, key),
            |key| {
                schema::string_value(
                    schema::held_root_map(doc, Root::Threads.as_str())
                        .and_then(|threads| threads.get(&key.to_string())),
                )
                .map_or_else(
                    || thread_in(segment, key),
                    |named| ThreadField::read(Some(named)),
                )
            },
            held,
        ),
    }
}

/// Import `arrivals` into `doc`, in order. A signed delta passes the check
/// first, against the registry `doc` holds so far. A refused one is left out,
/// and changes nothing (`MURMURE-030`). So is a checked one Loro refuses: one
/// member's delta never makes the document unopenable (`MURMURE-680`).
///
/// # Errors
/// [`MurmureError::Schema`] for Loro bytes the engine refuses.
pub(crate) fn import_arrivals(
    doc: &LoroDoc,
    arrivals: Vec<Arrival>,
    document_id: Id<Document>,
    rules: Rules<'_>,
) -> Result<(), MurmureError> {
    for arrival in arrivals {
        match arrival {
            Arrival::Bytes(bytes) => {
                crate::logic::document::schema::import_bytes(doc, bytes.borrowed(), document_id)?
            }
            Arrival::Signed { update, signer } => {
                let verdict = verdict(doc, rules, &update, signer);
                if let Err(refusal) = verdict {
                    tracing::warn!("[Murmure] a delta for {document_id} refused: {refusal}");
                    continue;
                }
                // Loro decodes the whole update before it applies any of it,
                // so a refused update changes nothing.
                if let Err(error) = doc.import_json_updates(update) {
                    tracing::warn!("[Murmure] a delta for {document_id} Loro refused: {error}");
                }
            }
        }
    }
    Ok(())
}

/// Whether every operation of a binary update was written under `peer`
/// (`AUTHOR-012`). The `meta` document travels binary, and is checked so.
pub(crate) fn binary_by(payload: &Payload<DeltaBytes>, peer: ambre_core::PeerId) -> bool {
    LoroDoc::decode_import_blob_meta(payload.as_bytes(), false).is_ok_and(|meta| {
        meta.mode == loro::EncodedBlobMode::Updates
            && meta.partial_end_vv.keys().all(|p| *p == peer.get())
    })
}
