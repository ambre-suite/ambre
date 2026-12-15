// ambre-logic/src/replay.rs
// ============================================================================
// A history replay imported in slices (`SYNC-131`).
//
// A reopen after a long absence replays every delta past the local copy. One
// import of all of them would hold the Logic thread for many frames. The
// accepted deltas queue on their document instead. Each pass of the loop
// imports one slice, then the loop comes back unasked, as it does for a board
// import (`ARCH-030`).
// ============================================================================

use super::{Count, Document, HeldReady, Id, LogicState, Relay, Seq};

use std::collections::VecDeque;

use ambre_core::Octets;

/// The payload bytes one pass imports. A guess, held by no measure yet. On a
/// slow phone a Loro import of this much takes a few milliseconds. That
/// leaves the frame of `ambre-spec-budgets.md` section 2 room to paint. A
/// slice always takes one delta, whatever its size.
pub(crate) const REPLAY_SLICE_BYTES: Count<Octets> = Count::<Octets>::new(64 << 10);

impl LogicState {
    /// Queue the accepted deltas of a replay, and import its first slice now.
    pub(crate) fn replay(
        &mut self,
        document_id: Id<Document>,
        accepted: Vec<(Seq<Relay>, ambre_core::Payload<ambre_core::DeltaBytes>)>,
    ) {
        let Some(doc) = self.docs.get_mut(&document_id) else {
            return;
        };
        doc.replay.extend(accepted);
        self.resume_replay(document_id);
    }

    /// The documents a replay is still being imported into.
    pub(crate) fn docs_replaying(&self) -> Vec<Id<Document>> {
        self.docs
            .iter()
            .filter(|(_, doc)| !doc.replay.is_empty())
            .map(|(id, _)| *id)
            .collect()
    }

    /// Whether a replay is still being imported into the document.
    pub(crate) fn replaying(&self, document_id: Id<Document>) -> bool {
        self.docs
            .get(&document_id)
            .is_some_and(|doc| !doc.replay.is_empty())
    }

    /// Import the next slice of a document's replay. The last slice runs
    /// what the replay's end held back.
    pub(crate) fn resume_replay(&mut self, document_id: Id<Document>) {
        let Some(doc) = self.docs.get_mut(&document_id) else {
            return;
        };
        let slice = take_slice(&mut doc.replay);
        if slice.is_empty() {
            return;
        }
        let done = doc.replay.is_empty();
        let (seqs, payloads): (
            Vec<Seq<Relay>>,
            Vec<ambre_core::Payload<ambre_core::DeltaBytes>>,
        ) = slice.into_iter().unzip();
        self.merge_batch(document_id, &payloads);
        let applied: Vec<(Seq<Relay>, &ambre_core::Payload<ambre_core::DeltaBytes>)> =
            seqs.into_iter().zip(payloads.iter()).collect();
        self.track_waiting(document_id, &applied);
        if done {
            self.replay_landed(document_id);
        }
    }

    /// Import what is left of a document's replay, now. Called before what
    /// reads the whole document: a close, an export, a live delta.
    pub(crate) fn settle_replay(&mut self, document_id: Id<Document>) {
        while self.replaying(document_id) {
            self.resume_replay(document_id);
        }
    }

    /// The document is ready: what reads the whole replay runs now, or once
    /// its last slice lands.
    pub(crate) fn ready(&mut self, document_id: Id<Document>) {
        if self.replaying(document_id) {
            if let Some(doc) = self.docs.get_mut(&document_id) {
                doc.ready_held = HeldReady::Held;
            }
            return;
        }
        self.after_replay(document_id);
    }

    /// The last slice landed: run what a ready document held back.
    fn replay_landed(&mut self, document_id: Id<Document>) {
        let held = self
            .docs
            .get_mut(&document_id)
            .is_some_and(|doc| std::mem::take(&mut doc.ready_held) == HeldReady::Held);
        if held {
            self.after_replay(document_id);
        }
    }

    /// Every delta the relay kept is imported. A delta still waiting now waits
    /// for ever (`AUTHOR-025`). What the relay lacks of an earlier session is
    /// known (`AUTHOR-028`).
    fn after_replay(&mut self, document_id: Id<Document>) {
        self.report_stalled(document_id);
        self.send_unsent(document_id);
    }
}

/// Take the oldest deltas up to [`REPLAY_SLICE_BYTES`], and at least one.
fn take_slice(
    queue: &mut VecDeque<(Seq<Relay>, ambre_core::Payload<ambre_core::DeltaBytes>)>,
) -> Vec<(Seq<Relay>, ambre_core::Payload<ambre_core::DeltaBytes>)> {
    let mut bytes = Count::<Octets>::ZERO;
    let mut slice = Vec::new();
    while let Some((_, payload)) = queue.front() {
        let next = bytes.plus(Count::<Octets>::of(payload.as_bytes().len()));
        if !slice.is_empty() && next > REPLAY_SLICE_BYTES {
            break;
        }
        bytes = next;
        if let Some(delta) = queue.pop_front() {
            slice.push(delta);
        }
    }
    slice
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "replay_tests.rs"]
mod tests;
