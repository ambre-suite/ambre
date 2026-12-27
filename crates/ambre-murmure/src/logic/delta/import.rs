//! The import of checked deltas: what a document keeps, the verdict on each
//! arrival, and the order they land in.

use super::{
    Founding, Held, ThreadField, author_in, check, check_amendments, names_thread, peer_unclaimed,
    registered, thread_field, thread_in,
};
use crate::logic::document::schema::{self, Root};
use crate::logic::error::MurmureError;
use crate::logic::reaction;
use crate::{Refusal, Signer};
use ambre_core::crdt::CrdtName;
use ambre_core::id::{Document, Id};
use ambre_core::{DeltaBytes, LoroPayload, Payload, Relay, Seq};
use loro::json::JsonSchema;
use loro::{LoroDoc, LoroValue, ValueOrContainer};

/// One payload of a segment, kept until the segment opens.
#[derive(Debug, Clone)]
pub(crate) enum Arrival {
    /// A snapshot, or a delta read back from the local store: Loro bytes,
    /// checked where they came from.
    Bytes(LoroPayload),
    /// A delta a member signed, read and not checked yet, with the number the
    /// relay gave it.
    Signed {
        seq: Seq<Relay>,
        update: JsonSchema,
        signer: Signer,
    },
}

/// One payload of a binary document, a channel `meta` or a space, kept until
/// the document opens. The signer of a delta stays with its bytes, so the
/// open checks its PeerID (`AUTHOR-037`).
#[derive(Debug, Clone)]
pub(crate) enum Kept {
    /// A snapshot, or a delta read back from the local store: Loro bytes,
    /// checked where they came from.
    Bytes(LoroPayload),
    /// A delta a member signed, whose PeerID is not checked yet, with the
    /// number the relay gave it.
    Signed {
        seq: Seq<Relay>,
        payload: Payload<DeltaBytes>,
        signer: Signer,
    },
}

/// A delta a `meta` or a space document was opened or left without: its number,
/// and what refused it.
pub(crate) type LeftOut = (Seq<Relay>, Refusal);

/// The arrivals of a document with its snapshots first, each side in the order
/// it came. The snapshot an open held back arrives after the deltas, and
/// brings what some of them wait on. The relay dropped the deltas of its
/// author (`SRV-130`). A delta checked before it would be refused for good
/// (`MURMURE-950`).
fn snapshots_first<T>(arrivals: Vec<T>, snapshot: impl Fn(&T) -> bool) -> impl Iterator<Item = T> {
    let (snapshots, deltas): (Vec<T>, Vec<T>) = arrivals.into_iter().partition(snapshot);
    snapshots.into_iter().chain(deltas)
}

/// Import `kept` into `doc`, its snapshots first, then in order. A signed
/// delta passes the check of a binary delta of `kind` first, against what
/// `doc` holds so far (`MURMURE-876`, `MURMURE-877`). A refused one is left
/// out and changes nothing (`AUTHOR-037`). So the first session that registers
/// a PeerID keeps it, as in an open document.
///
/// Returns the deltas left out, so the caller covers none that waits on an
/// operation `doc` lacks (`AUTHOR-052`).
///
/// # Errors
/// [`MurmureError::Schema`] for Loro bytes the engine refuses.
pub(crate) fn import_kept(
    doc: &LoroDoc,
    kept: &[Kept],
    document_id: Id<Document>,
    kind: super::Binary,
) -> Result<Vec<LeftOut>, MurmureError> {
    let mut left = Vec::new();
    let snapshot = |k: &&Kept| matches!(k, Kept::Bytes(LoroPayload::Snapshot(_)));
    for payload in snapshots_first(kept.iter().collect(), snapshot) {
        match payload {
            Kept::Bytes(bytes) => {
                crate::logic::document::schema::import_bytes(doc, bytes.borrowed(), document_id)?;
            }
            Kept::Signed {
                seq,
                payload,
                signer,
            } => {
                if let Err(refusal) = super::check_binary(doc, kind, payload, *signer) {
                    tracing::warn!("[Murmure] a delta for {document_id} refused: {refusal}");
                    left.push((*seq, refusal));
                    continue;
                }
                crate::logic::document::schema::import_bytes(doc, payload.into(), document_id)?;
            }
        }
    }
    Ok(left)
}

/// The counter past the last operation `payload` carries under `peer`, whether
/// it travels as JSON or as Loro bytes. `None` for a delta that reads as
/// neither, or that carries another session beside `peer`.
pub(crate) fn end_of(payload: &Payload<DeltaBytes>, peer: ambre_core::PeerId) -> Option<i32> {
    let ends = match super::read(payload) {
        Ok(update) => super::range(&update).1,
        Err(_) => {
            LoroDoc::decode_import_blob_meta(payload.as_bytes(), false)
                .ok()?
                .partial_end_vv
        }
    };
    (ends.len() == 1).then(|| ends.get(&peer.get()).copied())?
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

/// Check `update` against what its signer may write in `doc`, under `rules`.
///
/// # Errors
/// The first [`Refusal`] an operation earns.
pub(crate) fn verdict(
    doc: &LoroDoc,
    document_id: Id<Document>,
    rules: Rules<'_>,
    update: &JsonSchema,
    signer: Signer,
) -> Result<(), Refusal> {
    if !peer_unclaimed(doc, signer) {
        return Err(Refusal::PeerClaimed);
    }
    let version = doc.oplog_vv();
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
    let at = |deps: &[loro::ID]| doc.frontiers_to_vv(&loro::Frontiers::from(deps.to_vec()));
    let placed = |seen: &loro::VersionVector| {
        let list = schema::root_list(doc, Root::Messages);
        (0..list.len())
            .filter_map(|at| list.get_id_at(at))
            .filter(|id| seen.includes_id(*id))
            .count()
    };
    let repeats = |root: &loro::ContainerID, content: &loro::json::JsonOpContent| {
        matches!(rules, Rules::Segment) && super::authorship::repeats_founding(doc, root, content)
    };
    let held = Held {
        founding: Founding::of(doc),
        version: &version,
        document: document_id,
        named: &named,
        at: &at,
        placed: &placed,
        repeats: &repeats,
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

/// Import `arrivals` into `doc`, its snapshots first, then in order. A signed delta passes the check
/// first, against the registry `doc` holds so far. A refused one is left out,
/// and changes nothing (`MURMURE-030`). So is a checked one Loro refuses: one
/// member's delta never makes the document unopenable (`MURMURE-680`).
///
/// Returns the deltas the check left out, so the reader is told of one that
/// waits on an operation `doc` lacks (`MURMURE-957`).
///
/// # Errors
/// [`MurmureError::Schema`] for Loro bytes the engine refuses.
pub(crate) fn import_arrivals(
    doc: &LoroDoc,
    arrivals: Vec<Arrival>,
    document_id: Id<Document>,
    rules: Rules<'_>,
) -> Result<Vec<LeftOut>, MurmureError> {
    let mut left = Vec::new();
    let snapshot = |a: &Arrival| matches!(a, Arrival::Bytes(LoroPayload::Snapshot(_)));
    for arrival in snapshots_first(arrivals, snapshot) {
        match arrival {
            Arrival::Bytes(bytes) => {
                crate::logic::document::schema::import_bytes(doc, bytes.borrowed(), document_id)?
            }
            Arrival::Signed {
                seq,
                update,
                signer,
            } => {
                let verdict = verdict(doc, document_id, rules, &update, signer);
                if let Err(refusal) = verdict {
                    tracing::warn!("[Murmure] a delta for {document_id} refused: {refusal}");
                    left.push((seq, refusal));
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
    Ok(left)
}

/// Whether every operation of a binary update was written under `peer`
/// (`AUTHOR-012`). The `meta` document travels binary, and is checked so.
pub(crate) fn binary_by(payload: &Payload<DeltaBytes>, peer: ambre_core::PeerId) -> bool {
    LoroDoc::decode_import_blob_meta(payload.as_bytes(), false).is_ok_and(|meta| {
        meta.mode == loro::EncodedBlobMode::Updates
            && meta.partial_end_vv.keys().all(|p| *p == peer.get())
    })
}
