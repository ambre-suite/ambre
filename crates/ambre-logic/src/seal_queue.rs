//! The order of the local store's writes while their rows are sealed
//! (`ambre-spec-residency.md` section 3).
//!
//! A snapshot or a delta reaches the store sealed, and its seal is a round
//! trip to the Sync worker (`RESID-025`). The writes behind it wait their
//! turn, so the store sees them in the order Logic made them. A delta never
//! lands under a snapshot that holds it, and a read back comes after every
//! write before it (`RESID-010`).

use std::collections::VecDeque;

use ambre_bus::{Confidential, Plaintext};
use ambre_core::id::{Document, Id};
use ambre_core::{Issuer, Payload, SealedRowBytes, Seq, SeqKind};

use crate::{PersistWrite, SealedWrite};

/// The answer one seal waits for.
///
/// The family is sealed: only this module builds a [`SealRight`], so only a
/// queue issues a ticket. No other crate can forge one that lands on a write
/// it did not seal.
pub enum SealTicket {}

/// The right to issue seal tickets. Its field is private, so a queue of this
/// module alone holds an issuer.
#[derive(Clone, Copy)]
pub struct SealRight(());

impl SeqKind for SealTicket {
    type IssueRight = SealRight;
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("SealTicket");
}

/// The writes on their way to the store, in the order Logic made them.
#[derive(Debug)]
pub struct SealQueue {
    /// The source of the tickets: each seal has its own.
    tickets: Issuer<SealTicket>,
    entries: VecDeque<Entry>,
    /// The proved inviters, which wait for no other write.
    ahead: Vec<(Id<Document>, SealedWrite)>,
    session: SessionRow,
}

impl Default for SealQueue {
    fn default() -> Self {
        Self {
            tickets: Issuer::new(SealRight(())),
            entries: VecDeque::new(),
            ahead: Vec::new(),
            session: SessionRow::default(),
        }
    }
}

#[derive(Debug)]
struct Entry {
    document_id: Id<Document>,
    slot: Slot,
}

/// Where one write stands. A row waiting for its seal holds no bytes: the
/// plaintext left with the ticket, and the sealed row replaces the slot.
#[derive(Debug)]
enum Slot {
    Waiting {
        ticket: Seq<SealTicket>,
        row: RowKind,
    },
    Ready(SealedWrite),
}

/// Whether the last session row handed out still travels to the store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum SessionRow {
    /// None does.
    #[default]
    Kept,
    /// The writes behind it hold the operations it names, so they wait.
    Writing,
}

/// The kind of row a seal answers for.
#[derive(Debug, Clone, Copy)]
enum RowKind {
    Snapshot,
    Delta,
}

impl SealQueue {
    /// Queue one write. A snapshot or a delta waits for its seal. Its
    /// plaintext comes back with the ticket the seal answers, and the queue
    /// keeps none of it. Any other write holds no content and waits only for
    /// the writes ahead of it.
    ///
    /// A proved inviter depends on no row, so it goes ahead of them all: a user
    /// may leave the page as soon as the text shows (`RESID-056`). It waits
    /// behind an erase of its document alone, which would take it.
    pub fn push(
        &mut self,
        document_id: Id<Document>,
        write: PersistWrite,
    ) -> Option<(Seq<SealTicket>, Confidential<Plaintext>)> {
        let erased = |entry: &Entry| {
            entry.document_id == document_id
                && matches!(entry.slot, Slot::Ready(SealedWrite::Erase))
        };
        if let PersistWrite::KeepInviter(pin) = write
            && !self.entries.iter().any(erased)
        {
            self.ahead
                .push((document_id, SealedWrite::KeepInviter(pin)));
            return None;
        }
        let (slot, plaintext) = match write {
            PersistWrite::Snapshot(bytes) => {
                let ticket = self.ticket();
                let row = RowKind::Snapshot;
                (
                    Slot::Waiting { ticket, row },
                    Some((ticket, bytes.into_bytes())),
                )
            }
            PersistWrite::Delta(bytes) => {
                let ticket = self.ticket();
                let row = RowKind::Delta;
                (
                    Slot::Waiting { ticket, row },
                    Some((ticket, bytes.into_bytes())),
                )
            }
            PersistWrite::Session { peer, nonce } => {
                (Slot::Ready(SealedWrite::Session { peer, nonce }), None)
            }
            PersistWrite::ForgetSession { peer } => {
                (Slot::Ready(SealedWrite::ForgetSession { peer }), None)
            }
            PersistWrite::ReadBack { doc_type } => {
                (Slot::Ready(SealedWrite::ReadBack { doc_type }), None)
            }
            PersistWrite::Shown => (Slot::Ready(SealedWrite::Shown), None),
            PersistWrite::Hidden => (Slot::Ready(SealedWrite::Hidden), None),
            PersistWrite::Sent => (Slot::Ready(SealedWrite::Sent), None),
            PersistWrite::Erase => (Slot::Ready(SealedWrite::Erase), None),
            PersistWrite::KeepInviter(pin) => (Slot::Ready(SealedWrite::KeepInviter(pin)), None),
            PersistWrite::AccountInviters(pins) => {
                (Slot::Ready(SealedWrite::AccountInviters(pins)), None)
            }
            PersistWrite::KeepLog(kept) => (Slot::Ready(SealedWrite::KeepLog(kept)), None),
            PersistWrite::KeepSettings => (Slot::Ready(SealedWrite::KeepSettings), None),
            PersistWrite::Reload => (Slot::Ready(SealedWrite::Reload), None),
            PersistWrite::Ack => (Slot::Ready(SealedWrite::Ack), None),
        };
        self.entries.push_back(Entry { document_id, slot });
        plaintext.map(|(ticket, bytes)| (ticket, Confidential::<Plaintext>::new(bytes)))
    }

    fn ticket(&mut self) -> Seq<SealTicket> {
        self.tickets.issue()
    }

    /// The seal of `ticket` came back. `None` is a seal that did not happen,
    /// and its write is dropped: the store never holds a row in the clear.
    pub fn sealed(&mut self, ticket: Seq<SealTicket>, sealed: Option<Payload<SealedRowBytes>>) {
        let Some(at) = self.entries.iter().position(
            |entry| matches!(entry.slot, Slot::Waiting { ticket: waits, .. } if waits == ticket),
        ) else {
            return;
        };
        let Some(sealed) = sealed else {
            self.entries.remove(at);
            return;
        };
        if let Some(entry) = self.entries.get_mut(at)
            && let Slot::Waiting { row, .. } = entry.slot
        {
            entry.slot = Slot::Ready(match row {
                RowKind::Snapshot => SealedWrite::Snapshot(sealed),
                RowKind::Delta => SealedWrite::Delta(sealed),
            });
        }
    }

    /// The writes that may go now, in order: each one up to the first that
    /// still waits for its seal. A session row ends the list, and nothing
    /// follows until [`Self::session_kept`] (`RESID-055`), save a proved
    /// inviter.
    pub fn ready(&mut self) -> Vec<(Id<Document>, SealedWrite)> {
        let mut ready = std::mem::take(&mut self.ahead);
        while self.session == SessionRow::Kept
            && self
                .entries
                .front()
                .is_some_and(|entry| matches!(entry.slot, Slot::Ready(_)))
        {
            if let Some(Entry {
                document_id,
                slot: Slot::Ready(write),
            }) = self.entries.pop_front()
            {
                if matches!(write, SealedWrite::Session { .. }) {
                    self.session = SessionRow::Writing;
                }
                ready.push((document_id, write));
            }
        }
        ready
    }

    /// The store answered for the session row handed out last, kept or lost:
    /// the writes behind it may go.
    pub fn session_kept(&mut self) {
        self.session = SessionRow::Kept;
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "seal_queue_tests.rs"]
mod tests;
