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

/// What one document costs in the store, by kind of row, and whose seal
/// its rows carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Cost {
    /// The bytes of its snapshot.
    snapshot: Count<Octets>,
    /// The bytes of the deltas logged since that snapshot.
    deltas: Count<Octets>,
    /// The account whose session sealed every row. `None` for a copy no
    /// session named, or one two accounts sealed, which opens for neither.
    /// A browser two accounts sign in to in turn keeps the copies of both,
    /// under one budget (`CHROME-529`).
    owner: Option<Id<User>>,
}

impl Cost {
    /// The two together.
    fn total(self) -> Count<Octets> {
        self.snapshot.plus(self.deltas)
    }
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
                | (u8::from(self.cost.owner.is_some()) << 2);
        }
        if let Some(user) = self.cost.owner {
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
                owner: (flags & 4 != 0)
                    .then(|| owner.try_into().ok().map(Id::from_bytes))
                    .flatten(),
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
                // A snapshot starts the copy: its sealer owns the whole.
                cost = Cost {
                    snapshot: bytes.len(),
                    deltas: Count::<Octets>::new(0),
                    owner: self.sealer,
                };
                self.charge(id, cost, Delivery::Unsent);
            }
            SealedWrite::Delta(bytes) => {
                // A delta on rows another account sealed leaves a copy that
                // opens for neither.
                if cost.total().is_zero() {
                    cost.owner = self.sealer;
                } else if cost.owner != self.sealer {
                    cost.owner = None;
                }
                cost.deltas = cost.deltas.plus(bytes.len());
                self.charge(id, cost, Delivery::Unsent);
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
            | SealedWrite::AccountInviters(_)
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
            .filter(|(_, cost)| {
                !cost.total().is_zero() && cost.owner.is_some() && cost.owner == self.sealer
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
        })
    }

    /// Count a document as an earlier run left it. No view shows it yet.
    pub fn restore(&mut self, id: Id<Document>, meta: Meta) {
        let mut held = Held::default();
        held.bytes = meta.cost.total();
        held.immutable = meta.immutable;
        held.unsent = meta.unsent;
        self.costs.insert(id, meta.cost);
        self.residency.restore(id, held, meta.viewed);
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "store_ledger_tests.rs"]
mod tests;
