//! What the local store holds, and which copies leave it
//! (`ambre-spec-residency.md` section 3).
//!
//! The Main thread owns the store and runs one ledger beside it. The ledger
//! reads no bytes from the store: it counts what each write costs, and knows
//! what Logic tells it about each document. It names the copies to delete so
//! the store stays within its budget, and decides what a refused write does.

use std::collections::HashMap;

use ambre_core::Seq;
use ambre_core::id::{Document, Id, User};
use ambre_core::residency::{Delivery, Held, Mutability, Residency, ViewTick};
use ambre_core::{Count, Octets};

use crate::SealedWrite;
use ambre_core::Flag as _;

/// The bytes the local store may hold on one client: the row "Local store,
/// per client" of `ambre-spec-budgets.md` section 6.
pub const LOCAL_STORE_BUDGET: Count<Octets> = Count::<Octets>::new(500 << 20);

/// What one document costs in the store, by kind of row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Cost {
    /// The bytes of its snapshot.
    snapshot: Count<Octets>,
    /// The bytes of the deltas logged since that snapshot.
    deltas: Count<Octets>,
}

impl Cost {
    /// The two together.
    fn total(self) -> Count<Octets> {
        self.snapshot.plus(self.deltas)
    }
}

/// Whether a sealed write starts a copy or adds to the rows already there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Start {
    /// No row of the copy precedes the write.
    Fresh,
    /// The write lands after rows of the copy.
    Appended,
}

/// Which try of one write the quota refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuotaAttempt {
    /// The write as Logic sent it: evicting a copy may make room.
    First,
    /// The one retry after an eviction: nothing more is evicted.
    Retried,
}

/// What the store does about a write the browser refused for its quota.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// Delete these copies, which the relay holds, then write again once
    /// (`RESID-017`).
    Retry {
        /// The copies to delete, in the order they leave.
        evict: Vec<Id<Document>>,
    },
    /// The write carries a change the relay has not acknowledged and nothing
    /// is left to free: editing stops until it is sent (`RESID-018`).
    Full,
    /// The relay holds every change of the document, so the write is a copy
    /// it can serve again: the store goes without it.
    Drop,
}

/// What the ledger knows of one document, as the store keeps it across a
/// reload. Its encoding is [`Meta::LEN`] bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Meta {
    cost: Cost,
    viewed: Seq<ViewTick>,
    immutable: Mutability,
    unsent: Delivery,
    /// The account whose session sealed the copy. `None` for a copy no
    /// session named, which no account counts as held (`CHROME-529`).
    owner: Option<Id<User>>,
}

impl Meta {
    /// The length of an encoded row: three little-endian `u64`, a flag
    /// byte and the owner's 16 bytes.
    pub const LEN: usize = 41;

    /// The length of a row written before the owner was kept. It reads back
    /// with no owner, so its copy stays counted against the budget.
    const UNOWNED_LEN: usize = 25;

    /// The row the store keeps.
    #[must_use]
    pub fn encode(&self) -> [u8; Self::LEN] {
        let mut row = [0u8; Self::LEN];
        let fields = [
            self.cost.snapshot.get(),
            self.cost.deltas.get(),
            self.viewed.get(),
        ];
        for (chunk, field) in row.as_chunks_mut::<8>().0.iter_mut().zip(fields) {
            *chunk = field.to_le_bytes();
        }
        let (head, owner) = row.split_at_mut(Self::UNOWNED_LEN);
        if let Some(flags) = head.last_mut() {
            *flags = u8::from(self.immutable == Mutability::Immutable)
                | (u8::from(self.unsent == Delivery::Unsent) << 1)
                | (u8::from(self.owner.is_some()) << 2);
        }
        if let Some(user) = self.owner {
            owner.copy_from_slice(user.as_bytes());
        }
        row
    }

    /// The row without its delta bytes, which change at every keystroke.
    fn settled(self) -> Self {
        Self {
            cost: Cost {
                deltas: Count::<Octets>::new(0),
                ..self.cost
            },
            ..self
        }
    }

    /// Read a row back. `None` for a row of another length.
    #[must_use]
    pub fn decode(row: &[u8]) -> Option<Self> {
        let (row, owner) = match row.len() {
            Self::LEN => row.split_at(Self::UNOWNED_LEN),
            Self::UNOWNED_LEN => (row, [].as_slice()),
            _ => return None,
        };
        let (fields, flags) = row.split_at(24);
        let mut words = fields
            .as_chunks::<8>()
            .0
            .iter()
            .copied()
            .map(u64::from_le_bytes);
        let (snapshot, deltas, viewed) = (words.next()?, words.next()?, words.next()?);
        let flags = *flags.first()?;
        Some(Self {
            cost: Cost {
                snapshot: Count::<Octets>::new(snapshot),
                deltas: Count::<Octets>::new(deltas),
            },
            viewed: Seq::new(viewed),
            immutable: if flags & 1 == 0 {
                Mutability::Mutable
            } else {
                Mutability::Immutable
            },
            unsent: if flags & 2 == 0 {
                Delivery::Sent
            } else {
                Delivery::Unsent
            },
            owner: (flags & 4 != 0)
                .then(|| owner.try_into().ok().map(Id::from_bytes))
                .flatten(),
        })
    }
}

/// What the store does after it observes one write.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Observed {
    /// The copies to delete so the store fits its budget (`RESID-002`).
    pub evict: Vec<Id<Document>>,
    /// Whether the document's [`Meta`] changed, so its row is written again.
    pub record: RowChange,
}

ambre_core::define_flag! {
    /// Whether one write changed the [`Meta`] row the store keeps of a
    /// document.
    pub enum RowChange {
        /// The row keeps what it held, so it is not written.
        Unchanged,
        /// The row changed, so it is written again.
        Changed,
    }
}

/// The documents the local store holds, what each costs, and which leave
/// first (`RESID-002`, `RESID-007`, `RESID-008`).
#[derive(Debug, Clone)]
pub struct StoreLedger {
    residency: Residency<Id<Document>>,
    costs: HashMap<Id<Document>, Cost>,
    /// The account whose session sealed each copy. A browser two accounts
    /// sign in to in turn keeps the copies of both, under one budget.
    owners: HashMap<Id<Document>, Id<User>>,
    /// The account of the session that seals the writes from now on.
    /// `None` before a session.
    sealer: Option<Id<User>>,
    budget: Count<Octets>,
}

impl Default for StoreLedger {
    fn default() -> Self {
        Self::new(LOCAL_STORE_BUDGET)
    }
}

impl StoreLedger {
    /// An empty ledger that keeps the store within `budget` bytes.
    #[must_use]
    pub fn new(budget: Count<Octets>) -> Self {
        Self {
            residency: Residency::new(),
            costs: HashMap::new(),
            owners: HashMap::new(),
            sealer: None,
            budget,
        }
    }

    /// Count one write or signal from Logic, and name the copies that leave.
    ///
    /// Any write marks the document unsent: only the relay's acknowledgement,
    /// [`SealedWrite::Sent`], clears it (`RESID-019`).
    pub fn observe(&mut self, id: Id<Document>, write: &SealedWrite) -> Observed {
        let before = self.meta(id);
        let mut cost = self.costs.get(&id).copied().unwrap_or_default();
        match write {
            SealedWrite::Snapshot(bytes) => {
                cost = Cost {
                    snapshot: bytes.len(),
                    deltas: Count::<Octets>::new(0),
                };
                self.charge(id, cost, Delivery::Unsent);
                self.seal(id, Start::Fresh);
            }
            SealedWrite::Delta(bytes) => {
                let start = if cost.total().is_zero() {
                    Start::Fresh
                } else {
                    Start::Appended
                };
                cost.deltas = cost.deltas.plus(bytes.len());
                self.charge(id, cost, Delivery::Unsent);
                self.seal(id, start);
            }
            SealedWrite::Session { .. } => self.charge(id, cost, Delivery::Unsent),
            SealedWrite::Shown => {
                if !self.residency.holds(id) {
                    self.charge(id, cost, Delivery::Sent);
                }
                self.residency.pin(id);
            }
            SealedWrite::Hidden => self.residency.unpin(id),
            SealedWrite::Sent => self.residency.set_unsent(id, Delivery::Sent),
            SealedWrite::Erase => self.forget(id),
            SealedWrite::ForgetSession { .. }
            | SealedWrite::ReadBack { .. }
            | SealedWrite::KeepInviter(_)
            | SealedWrite::KeepSettings
            | SealedWrite::KeepLog(_)
            | SealedWrite::Reload
            | SealedWrite::Ack => {}
        }
        // The delta bytes alone change at every keystroke: a reload counts
        // them from the last row, which the next snapshot corrects.
        let record =
            RowChange::from_bool(self.meta(id).map(Meta::settled) != before.map(Meta::settled));
        let evict = self.residency.evictions(self.budget);
        for gone in &evict {
            self.forget(*gone);
        }
        Observed { evict, record }
    }

    /// Record what `id` costs, and mark it unsent when a write changed it.
    fn charge(&mut self, id: Id<Document>, cost: Cost, unsent: Delivery) {
        self.costs.insert(id, cost);
        self.residency.hold(id, cost.total());
        if unsent == Delivery::Unsent {
            self.residency.set_unsent(id, Delivery::Unsent);
        }
    }

    /// Record who owns `id` once rows sealed by the session's account land.
    /// A snapshot starts the copy, so its sealer owns the whole. A delta on
    /// rows another account sealed leaves a copy that opens for neither.
    fn seal(&mut self, id: Id<Document>, start: Start) {
        let owner = match start {
            Start::Fresh => self.sealer,
            Start::Appended => self
                .sealer
                .filter(|user| self.owners.get(&id) == Some(user)),
        };
        match owner {
            Some(user) => self.owners.insert(id, user),
            None => self.owners.remove(&id),
        };
    }

    /// Name the account whose session seals the writes from now on. Only
    /// the copies it sealed count as its own (`CHROME-529`).
    pub fn signed_in(&mut self, user: Id<User>) {
        self.sealer = Some(user);
    }

    /// Decide what a write of `need` bytes on `id`, refused for the quota,
    /// does. A write met on its `Retried` attempt was already retried once
    /// (`RESID-017`).
    ///
    /// A copy named to leave is never `id`, and never a document with a
    /// change the relay has not acknowledged (`RESID-019`).
    pub fn refused(
        &mut self,
        id: Id<Document>,
        need: Count<Octets>,
        attempt: QuotaAttempt,
    ) -> Refusal {
        if attempt == QuotaAttempt::First {
            let room = self.residency.bytes().minus(need);
            let evict: Vec<Id<Document>> = self
                .residency
                .evictions(room)
                .into_iter()
                .filter(|gone| *gone != id)
                .collect();
            if !evict.is_empty() {
                for gone in &evict {
                    self.forget(*gone);
                }
                return Refusal::Retry { evict };
            }
        }
        if self.unsent(id) {
            Refusal::Full
        } else {
            Refusal::Drop
        }
    }

    /// Record whether the application marks a document immutable
    /// (`RESID-007`).
    pub fn set_immutable(&mut self, id: Id<Document>, immutable: Mutability) {
        self.residency.set_immutable(id, immutable);
    }

    /// Stop counting a document whose copy left the store.
    pub fn forget(&mut self, id: Id<Document>) {
        self.residency.release(id);
        self.costs.remove(&id);
        self.owners.remove(&id);
    }

    /// Whether the document carries a change the relay has not acknowledged.
    #[must_use]
    pub fn unsent(&self, id: Id<Document>) -> bool {
        self.residency
            .get(id)
            .is_some_and(|held| held.unsent == Delivery::Unsent)
    }

    /// The bytes every copy costs together.
    #[must_use]
    pub fn bytes(&self) -> Count<Octets> {
        self.residency.bytes()
    }

    /// The documents whose copy holds bytes in the store, sealed for the
    /// account signed in: a snapshot, or deltas. A document only shown, with
    /// nothing written, holds no copy. A copy another account sealed cannot
    /// open in this session, so it holds none either (`CHROME-529`).
    pub fn copies(&self) -> impl Iterator<Item = Id<Document>> + '_ {
        self.costs
            .iter()
            .filter(|(id, cost)| {
                !cost.total().is_zero()
                    && self.sealer.is_some()
                    && self.owners.get(id) == self.sealer.as_ref()
            })
            .map(|(id, _)| *id)
    }

    /// The row the store keeps for `id`, if it holds it.
    #[must_use]
    pub fn meta(&self, id: Id<Document>) -> Option<Meta> {
        let held = self.residency.get(id)?;
        Some(Meta {
            cost: self.costs.get(&id).copied().unwrap_or_default(),
            viewed: held.viewed(),
            immutable: held.immutable,
            unsent: held.unsent,
            owner: self.owners.get(&id).copied(),
        })
    }

    /// Count a document as an earlier run left it. No view shows it yet.
    pub fn restore(&mut self, id: Id<Document>, meta: Meta) {
        let mut held = Held::default();
        held.bytes = meta.cost.total();
        held.immutable = meta.immutable;
        held.unsent = meta.unsent;
        self.costs.insert(id, meta.cost);
        if let Some(owner) = meta.owner {
            self.owners.insert(id, owner);
        }
        self.residency.restore(id, held, meta.viewed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambre_core::{Payload, SealedRowBytes};

    fn doc(n: u8) -> Id<Document> {
        Id::from_bytes([n; 16])
    }

    /// A document written once, then acknowledged by the relay and closed.
    /// Returns every copy that left on the way.
    fn settled(ledger: &mut StoreLedger, id: Id<Document>, bytes: usize) -> Vec<Id<Document>> {
        [
            SealedWrite::Shown,
            SealedWrite::Snapshot(Payload::<SealedRowBytes>::new(vec![0; bytes])),
            SealedWrite::Hidden,
            SealedWrite::Sent,
        ]
        .iter()
        .flat_map(|write| ledger.observe(id, write).evict)
        .collect()
    }

    fn user(n: u8) -> Id<User> {
        Id::from_bytes([n; 16])
    }

    /// `CHROME-529`: a copy is a document with bytes in the store. A shown
    /// document with nothing written holds none, and an erased copy leaves.
    #[test]
    fn a_copy_is_a_document_with_bytes_in_the_store() {
        let mut ledger = StoreLedger::default();
        ledger.signed_in(user(1));
        ledger.observe(doc(1), &SealedWrite::Shown);
        settled(&mut ledger, doc(2), 10);
        ledger.restore(doc(3), ledger.meta(doc(2)).expect("a row"));
        let held: std::collections::HashSet<Id<Document>> = ledger.copies().collect();
        assert_eq!(held, [doc(2), doc(3)].into_iter().collect());

        ledger.observe(doc(2), &SealedWrite::Erase);
        assert_eq!(ledger.copies().collect::<Vec<_>>(), [doc(3)]);
    }

    /// `CHROME-529`: a copy counts for the account whose session sealed it.
    /// A delta on rows another account sealed leaves a copy for neither,
    /// and the owner survives a reload. A row with no owner counts for none.
    #[test]
    fn a_copy_counts_for_the_account_that_sealed_it() {
        let snapshot = SealedWrite::Snapshot(Payload::<SealedRowBytes>::new(vec![0; 10]));
        let delta = SealedWrite::Delta(Payload::<SealedRowBytes>::new(vec![0; 4]));
        let mut ledger = StoreLedger::default();
        assert!(ledger.observe(doc(9), &snapshot).evict.is_empty());
        ledger.signed_in(user(1));
        ledger.observe(doc(1), &snapshot);
        ledger.observe(doc(1), &delta);
        ledger.observe(doc(2), &snapshot);
        ledger.observe(doc(4), &delta);
        let held: std::collections::HashSet<Id<Document>> = ledger.copies().collect();
        assert_eq!(
            held,
            [doc(1), doc(2), doc(4)].into(),
            "no session sealed doc(9)"
        );

        ledger.signed_in(user(2));
        assert_eq!(ledger.copies().count(), 0, "user 1 sealed every copy");
        ledger.observe(doc(3), &snapshot);
        ledger.observe(doc(2), &delta);
        assert_eq!(ledger.copies().collect::<Vec<_>>(), [doc(3)]);

        let mut reloaded = StoreLedger::default();
        for id in [doc(1), doc(2), doc(3), doc(9)] {
            let row = ledger.meta(id).expect("a row").encode();
            reloaded.restore(id, Meta::decode(&row).expect("the row decodes"));
        }
        reloaded.signed_in(user(1));
        assert_eq!(reloaded.copies().collect::<Vec<_>>(), [doc(1)]);
        reloaded.signed_in(user(2));
        assert_eq!(reloaded.copies().collect::<Vec<_>>(), [doc(3)]);

        let unowned = ledger.meta(doc(3)).expect("a row").encode();
        let unowned = unowned.get(..25).expect("the head");
        let legacy = Meta::decode(unowned).expect("a row without an owner");
        assert_eq!(legacy.owner, None);
        assert_eq!(legacy.cost, ledger.meta(doc(3)).expect("a row").cost);
    }

    /// `RESID-002`: past its budget, the store names the copies to delete
    /// until the rest fits, and stops counting them.
    #[test]
    fn the_store_stays_within_its_budget() {
        let mut ledger = StoreLedger::new(Count::<Octets>::new(100));
        assert!(settled(&mut ledger, doc(1), 60).is_empty());
        assert_eq!(settled(&mut ledger, doc(2), 60), vec![doc(1)]);
        assert_eq!(ledger.bytes(), Count::<Octets>::new(60));
        assert!(ledger.meta(doc(1)).is_none());
    }

    /// `SYNC-233`: an erased copy leaves the count whole, unsent or not, and
    /// the store keeps no row of it.
    #[test]
    fn an_erased_copy_leaves_the_count() {
        let mut ledger = StoreLedger::new(Count::<Octets>::new(100));
        ledger.observe(
            doc(1),
            &SealedWrite::Snapshot(Payload::<SealedRowBytes>::new(vec![0; 80])),
        );
        assert!(ledger.unsent(doc(1)));
        ledger.observe(doc(1), &SealedWrite::Erase);
        assert_eq!(ledger.bytes(), Count::<Octets>::new(0));
        assert!(ledger.meta(doc(1)).is_none());
        assert!(!ledger.unsent(doc(1)));
    }

    /// `RESID-019`: a copy shown, or holding a change the relay has not
    /// acknowledged, never leaves, even past the budget.
    #[test]
    fn a_shown_or_unsent_copy_never_leaves() {
        let mut ledger = StoreLedger::new(Count::<Octets>::new(100));
        ledger.observe(doc(1), &SealedWrite::Shown);
        ledger.observe(
            doc(1),
            &SealedWrite::Snapshot(Payload::<SealedRowBytes>::new(vec![0; 80])),
        );
        ledger.observe(doc(1), &SealedWrite::Hidden);
        assert!(ledger.unsent(doc(1)));
        ledger.observe(doc(2), &SealedWrite::Shown);
        let observed = ledger.observe(
            doc(2),
            &SealedWrite::Delta(Payload::<SealedRowBytes>::new(vec![0; 80])),
        );
        assert!(observed.evict.is_empty(), "both stay");
        assert_eq!(
            ledger.refused(doc(2), Count::<Octets>::new(10), QuotaAttempt::First),
            Refusal::Full
        );
        let observed = ledger.observe(doc(1), &SealedWrite::Sent);
        assert_eq!(observed.evict, vec![doc(1)], "once acknowledged, it may go");
    }

    /// `RESID-017`: a refused write frees what the relay holds, then retries
    /// once. A second refusal stops editing only for an unsent change.
    #[test]
    fn a_refused_write_frees_what_the_relay_holds_then_retries_once() {
        let mut ledger = StoreLedger::new(Count::<Octets>::new(1_000));
        settled(&mut ledger, doc(1), 30);
        settled(&mut ledger, doc(2), 30);
        settled(&mut ledger, doc(3), 30);
        ledger.observe(doc(4), &SealedWrite::Shown);
        ledger.observe(
            doc(4),
            &SealedWrite::Delta(Payload::<SealedRowBytes>::new(vec![0; 10])),
        );
        assert_eq!(
            ledger.refused(doc(4), Count::<Octets>::new(50), QuotaAttempt::First),
            Refusal::Retry {
                evict: vec![doc(1), doc(2)]
            },
            "the least recently viewed leave until the write fits"
        );
        assert_eq!(ledger.bytes(), Count::<Octets>::new(40));
        assert_eq!(
            ledger.refused(doc(4), Count::<Octets>::new(50), QuotaAttempt::Retried),
            Refusal::Full
        );
        assert_eq!(
            ledger.refused(doc(3), Count::<Octets>::new(50), QuotaAttempt::Retried),
            Refusal::Drop
        );
    }

    /// `RESID-008`: what a reload restores keeps the order of the views.
    #[test]
    fn a_reload_keeps_the_order_of_the_views() {
        let mut ledger = StoreLedger::new(Count::<Octets>::new(100));
        settled(&mut ledger, doc(1), 40);
        settled(&mut ledger, doc(2), 40);
        ledger.observe(doc(1), &SealedWrite::Shown);
        ledger.observe(doc(1), &SealedWrite::Hidden);
        let mut reloaded = StoreLedger::new(Count::<Octets>::new(100));
        for id in [doc(1), doc(2)] {
            let row = ledger.meta(id).map(|meta| meta.encode());
            let meta = row.and_then(|row| Meta::decode(&row));
            assert_eq!(meta, ledger.meta(id), "the row round-trips");
            if let Some(meta) = meta {
                reloaded.restore(id, meta);
            }
        }
        assert_eq!(
            settled(&mut reloaded, doc(3), 40),
            vec![doc(2)],
            "the one viewed longest ago"
        );
    }

    /// A write that changes nothing the row keeps is not recorded again.
    #[test]
    fn only_a_change_of_the_row_is_recorded() {
        let mut ledger = StoreLedger::default();
        assert_eq!(
            ledger.observe(doc(1), &SealedWrite::Shown).record,
            RowChange::Changed
        );
        assert_eq!(
            ledger
                .observe(
                    doc(1),
                    &SealedWrite::Delta(Payload::<SealedRowBytes>::new(vec![1]))
                )
                .record,
            RowChange::Changed
        );
        assert_eq!(
            ledger
                .observe(
                    doc(1),
                    &SealedWrite::ForgetSession {
                        peer: ambre_core::PeerId::new(1)
                    }
                )
                .record,
            RowChange::Unchanged
        );
        assert_eq!(Meta::decode(&[0; 3]), None);
    }
}
