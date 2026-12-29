//! The check of a segment snapshot another member built
//! (`features/ambre-spec-murmure-segments.md section 3`).
//!
//! A final snapshot is shallow: it holds the state and none of the history,
//! so the operation check of the document plane cannot read it. A member
//! holding every delta it covers compares the two states instead. The check
//! reads this copy and never writes it (`MURMURE-153`).

use ambre_bus::SnapshotVerdict;
use ambre_core::id::{Document, Id, Segment};
use ambre_core::{LoroPayloadRef, Payload, Relay, Seq, SnapshotBytes};
use loro::{Container, LoroDoc, LoroValue, VersionVector};

use super::{ChannelState, folding};
use crate::logic::delta::{self, Checked, Rules};
use crate::logic::error::MurmureError;
use crate::logic::sequence::{self, Sequence};

impl ChannelState {
    /// Check `snapshot`, a snapshot of `document_id` covering every delta up
    /// to `covered`, against this copy (`MURMURE-071`).
    ///
    /// It matches when it holds the state this copy had at its version. One
    /// holding an operation no delta carried is a mismatch (`MURMURE-012`).
    /// So is one dropping a delta the relay sequenced (`MURMURE-072`).
    /// An edit of this client the relay never sequenced is left out of the
    /// comparison. Unchecked when this copy holds a delta past `covered`.
    ///
    /// # Errors
    /// [`MurmureError::NotHeld`] for a document the channel does not hold.
    pub fn check_snapshot(
        &self,
        document_id: Id<Document>,
        covered: Seq<Relay>,
        snapshot: &Payload<SnapshotBytes>,
    ) -> Result<SnapshotVerdict, MurmureError> {
        let own = self
            .doc(document_id)
            .ok_or(MurmureError::NotHeld(document_id))?;
        if self.delivered(document_id) != covered {
            return Ok(SnapshotVerdict::Unchecked);
        }
        let theirs = LoroDoc::new();
        if sequence::import(&theirs, LoroPayloadRef::Snapshot(snapshot)).is_err() {
            return Ok(SnapshotVerdict::Mismatch);
        }
        // A fold holds operations no delta carried: it is checked by folding
        // this copy the same way (`MURMURE-075`).
        if let Some((amendments, seq)) = folding::header_fold(&theirs) {
            return Ok(self.check_fold(document_id, &theirs, amendments, seq));
        }
        let (own_vv, their_vv) = (own.oplog_vv(), theirs.oplog_vv());
        let held = |vv: &VersionVector, peer| vv.get(peer).copied().unwrap_or(0);
        if their_vv
            .iter()
            .any(|(peer, &end)| held(&own_vv, peer) < end)
        {
            return Ok(SnapshotVerdict::Mismatch);
        }
        let empty = VersionVector::new();
        let relayed = self
            .sequences
            .get(&document_id)
            .map_or(&empty, Sequence::relayed);
        // A delta the check refused, or one Loro holds pending, is no
        // operation of this copy: the snapshot owes it nothing
        // (`MURMURE-883`, audit `W424`).
        if relayed
            .iter()
            .any(|(peer, &end)| held(&their_vv, peer) < end.min(held(&own_vv, peer)))
        {
            return Ok(SnapshotVerdict::Mismatch);
        }
        let ours = if own_vv == their_vv {
            reader_view(own)
        } else {
            match own.fork_at(&own.vv_to_frontiers(&their_vv)) {
                Ok(fork) => reader_view(&fork),
                Err(_) => return Ok(SnapshotVerdict::Unchecked),
            }
        };
        Ok(if ours == reader_view(&theirs) {
            SnapshotVerdict::Match { extras: Vec::new() }
        } else {
            SnapshotVerdict::Mismatch
        })
    }
}

impl ChannelState {
    /// Check the snapshot the open of `document_id` held back, while its
    /// bytes still arrive (`MURMURE-950`). It is an older segment, a thread,
    /// an amendments document, or one open for one read.
    ///
    /// `None` when none of that identifier is arriving.
    pub(crate) fn check_arriving(
        &self,
        document_id: Id<Document>,
        covered: Seq<Relay>,
        snapshot: &Payload<SnapshotBytes>,
    ) -> Option<SnapshotVerdict> {
        let (rules, arrivals) = self
            .alone_rules(document_id)
            .or_else(|| {
                let pending = self.amendments_pending.get(&document_id)?;
                let segment = self.doc(pending.segment.document_id())?;
                Some((Rules::Amendments { segment }, &pending.arrivals))
            })
            .or_else(|| {
                let pending = self.threads_pending.get(&document_id)?;
                Some((Rules::Thread, &pending.arrivals))
            })
            .or_else(|| {
                let segment = Id::<Segment>::from_document(document_id);
                Some((Rules::Segment, self.pending.get(&segment)?))
            })?;
        let kept = arrivals.iter().map(Into::into);
        Some(delta::vouch(
            document_id,
            Checked::Json(rules),
            kept,
            covered,
            snapshot,
        ))
    }
}

/// What a reader reads of `doc`, as a snapshot check compares it
/// (`MURMURE-881`, audit `W422`). Each container stands with its identity,
/// and each text with its marks. A deep value holds the plain string of a
/// text alone, so a changed link or mention would pass unseen.
///
/// An empty root is left out. A document names a root once anything asked for
/// it, so one copy lists it and an equal one does not.
pub(crate) fn reader_view(doc: &LoroDoc) -> LoroValue {
    let LoroValue::Map(roots) = doc.get_value() else {
        return LoroValue::Null;
    };
    let roots: std::collections::HashMap<_, _> = roots
        .iter()
        .filter(|(_, root)| !is_empty_root(doc, root))
        .map(|(name, root)| (name.clone(), view_of(doc, root)))
        .collect();
    LoroValue::Map(roots.into())
}

/// Whether `root` is a container that holds nothing.
fn is_empty_root(doc: &LoroDoc, root: &LoroValue) -> bool {
    let LoroValue::Container(id) = root else {
        return false;
    };
    match doc.get_container(id.clone()) {
        Some(Container::Text(text)) => text.is_empty(),
        Some(Container::Map(map)) => map.is_empty(),
        Some(Container::List(list)) => list.is_empty(),
        Some(Container::MovableList(list)) => list.is_empty(),
        Some(_) => false,
        None => true,
    }
}

/// The view of one value: a plain value as it stands, and a container as
/// its identity beside what it holds.
fn view_of(doc: &LoroDoc, value: &LoroValue) -> LoroValue {
    match value {
        LoroValue::Container(id) => {
            let held = match doc.get_container(id.clone()) {
                Some(Container::Text(text)) => text.get_richtext_value(),
                Some(Container::Map(map)) => view_of(doc, &map.get_value()),
                Some(Container::List(list)) => view_of(doc, &list.get_value()),
                Some(Container::MovableList(list)) => view_of(doc, &list.get_value()),
                Some(Container::Tree(tree)) => tree.get_value(),
                Some(_) => LoroValue::Null,
                None => LoroValue::Null,
            };
            LoroValue::List(vec![LoroValue::from(id.to_string()), held].into())
        }
        LoroValue::Map(map) => LoroValue::Map(
            map.iter()
                .map(|(key, value)| (key.clone(), view_of(doc, value)))
                .collect::<std::collections::HashMap<_, _>>()
                .into(),
        ),
        LoroValue::List(items) => LoroValue::List(
            items
                .iter()
                .map(|value| view_of(doc, value))
                .collect::<Vec<_>>()
                .into(),
        ),
        other => other.clone(),
    }
}

/// The unit tests of the snapshot check.
#[cfg(test)]
#[path = "confirming_tests.rs"]
mod tests;
