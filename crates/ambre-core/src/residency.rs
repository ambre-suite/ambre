//! Which documents a client holds, and which leave first
//! (`ambre-spec-residency.md`).
//!
//! The policy reads no document. It knows each held document by its key and
//! its size in bytes. It also knows whether a view pins it and whether its
//! application marks it immutable. It knows whether it carries a change the
//! relay has not acknowledged, and when it was last viewed. The local store
//! of the Main thread runs one.

use std::collections::HashMap;
use std::hash::Hash;

use crate::seq::{Seq, SeqKind, Wire};
use crate::{Count, Octets};

/// The order of a view among the views of one tier: a counter, not a clock.
/// A lower tick was viewed earlier, so it leaves first (`RESID-008`). The
/// local store keeps it across a reload, so the family is [`Wire`].
pub enum ViewTick {}

impl SeqKind for ViewTick {
    type IssueRight = ();
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("ViewTick");
}

impl Wire for ViewTick {}

/// Whether the relay acknowledged every change of a held document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Delivery {
    /// The relay acknowledged every change, so the copy may leave.
    #[default]
    Sent,
    /// It carries a change the relay has not acknowledged, so it stays
    /// (`RESID-009`, `RESID-019`).
    Unsent,
}

/// Whether the application of a held document marks it immutable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Mutability {
    /// It may still change, so it leaves in the order of its last view.
    #[default]
    Mutable,
    /// It never changes, so it leaves first (`RESID-007`).
    Immutable,
}

/// Whether a view shows a held document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Pinning {
    /// No view shows it, so it may leave.
    #[default]
    Free,
    /// A view shows it, so it never leaves (`RESID-003`).
    Pinned,
}

/// What the policy knows of one held document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Held {
    /// The bytes the document costs in this tier.
    pub bytes: Count<Octets>,
    /// A view shows it, so it never leaves (`RESID-003`).
    pub pinned: Pinning,
    /// Its application marks it immutable, so it leaves first (`RESID-007`).
    pub immutable: Mutability,
    /// It carries a change the relay has not acknowledged, so it stays
    /// (`RESID-009`, `RESID-019`).
    pub unsent: Delivery,
    /// The tick of its last view. A lower tick leaves first (`RESID-008`).
    viewed: Seq<ViewTick>,
}

impl Held {
    /// The tick of its last view, kept so a reload restores the order.
    #[must_use]
    pub fn viewed(&self) -> Seq<ViewTick> {
        self.viewed
    }
}

/// The documents one tier holds, and the order they leave in.
#[derive(Debug, Clone)]
pub struct Residency<K> {
    held: HashMap<K, Held>,
    /// A counter, not a clock: it orders the views and reads no time.
    tick: Seq<ViewTick>,
}

impl<K> Default for Residency<K> {
    fn default() -> Self {
        Self {
            held: HashMap::new(),
            tick: Seq::ZERO,
        }
    }
}

impl<K: Copy + Eq + Hash> Residency<K> {
    /// An empty tier.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The next tick, so the latest view always sorts last.
    fn next_tick(&mut self) -> Seq<ViewTick> {
        self.tick = self.tick.next();
        self.tick
    }

    /// Hold a document of `bytes`, or record its new size. A document held for
    /// the first time counts as viewed now.
    pub fn hold(&mut self, key: K, bytes: Count<Octets>) {
        let tick = self.next_tick();
        self.held
            .entry(key)
            .and_modify(|held| held.bytes = bytes)
            .or_insert(Held {
                bytes,
                viewed: tick,
                ..Held::default()
            });
    }

    /// Pin a document a view shows (`RESID-003`). A document not held is left
    /// alone: the caller holds it first.
    pub fn pin(&mut self, key: K) {
        let tick = self.next_tick();
        if let Some(held) = self.held.get_mut(&key) {
            held.pinned = Pinning::Pinned;
            held.viewed = tick;
        }
    }

    /// Unpin a document that left the screen. It was viewed until now, so it
    /// is the last of its rank to leave (`RESID-008`).
    pub fn unpin(&mut self, key: K) {
        let tick = self.next_tick();
        if let Some(held) = self.held.get_mut(&key) {
            held.pinned = Pinning::Free;
            held.viewed = tick;
        }
    }

    /// Record whether the application marks a document immutable.
    pub fn set_immutable(&mut self, key: K, immutable: Mutability) {
        if let Some(held) = self.held.get_mut(&key) {
            held.immutable = immutable;
        }
    }

    /// Record whether a document carries a change the relay has not
    /// acknowledged.
    pub fn set_unsent(&mut self, key: K, unsent: Delivery) {
        if let Some(held) = self.held.get_mut(&key) {
            held.unsent = unsent;
        }
    }

    /// Hold a document as an earlier run of the tier knew it, its view tick
    /// included, so the order survives a reload (`RESID-008`). Later ticks
    /// are drawn past it.
    pub fn restore(&mut self, key: K, held: Held, viewed: Seq<ViewTick>) {
        self.tick = self.tick.max(viewed);
        self.held.insert(key, Held { viewed, ..held });
    }

    /// Stop holding a document, returning what was known of it.
    pub fn release(&mut self, key: K) -> Option<Held> {
        self.held.remove(&key)
    }

    /// What is known of one held document.
    #[must_use]
    pub fn get(&self, key: K) -> Option<&Held> {
        self.held.get(&key)
    }

    /// Whether the tier holds a document.
    #[must_use]
    pub fn holds(&self, key: K) -> bool {
        self.held.contains_key(&key)
    }

    /// The bytes every held document costs together.
    #[must_use]
    pub fn bytes(&self) -> Count<Octets> {
        self.held.values().map(|held| held.bytes).sum()
    }

    /// The documents to evict, in order, so the rest fits in `budget`.
    ///
    /// A pinned document and one with an unsent change are never named
    /// (`RESID-003`, `RESID-009`, `RESID-019`). The immutable ones come first,
    /// then the least recently viewed (`RESID-007`, `RESID-008`). When the
    /// documents that cannot leave exceed the budget alone, every other one is
    /// named and the tier stays over it.
    #[must_use]
    pub fn evictions(&self, budget: Count<Octets>) -> Vec<K> {
        let mut over = self.bytes().minus(budget);
        if over.is_zero() {
            return Vec::new();
        }
        let mut candidates: Vec<(&K, &Held)> = self
            .held
            .iter()
            .filter(|(_, held)| held.pinned == Pinning::Free && held.unsent == Delivery::Sent)
            .collect();
        // Every tick is drawn once, so two documents never tie and the order
        // never depends on the map's.
        candidates.sort_by_key(|(_, held)| (held.immutable == Mutability::Mutable, held.viewed));
        candidates
            .into_iter()
            .take_while(|(_, held)| {
                let take = !over.is_zero();
                over = over.minus(held.bytes);
                take
            })
            .map(|(key, _)| *key)
            .collect()
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "residency_tests.rs"]
mod tests;
