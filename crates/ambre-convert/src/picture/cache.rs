//! The cache of the decoded pictures of one document.

use std::collections::HashMap;
use std::sync::Arc;

use ambre_core::{ContentHash, Count, Octets, Seq, Validated};

use super::shown::{DecodedPicture, MediaFailure, PictureShown};

/// The decoded bytes the cache of one document holds before it evicts
/// (`ambre-spec-budgets.md section 6`).
pub const CACHE_CAP: Count<Octets> = Count::new(64 * 1024 * 1024);

/// One tick of the cache's paint clock: the later a picture was painted, the
/// later it is evicted.
pub enum PaintTick {}

impl ambre_core::SeqKind for PaintTick {
    type IssueRight = ();
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("PaintTick");
}

/// Where one address stands in a session. An address the cache holds no
/// entry for is unasked.
#[derive(Clone, Debug, PartialEq)]
enum Entry {
    /// Asked for, waiting on the Sync worker. Never evicted.
    Loading,
    Ready(Arc<DecodedPicture>),
    /// Failed for good: never asked again without a gesture.
    Failed(MediaFailure),
}

/// The decoded pictures of one document, held under a cap in decoded bytes.
/// It lives on the Logic thread and dies with the session: nothing of it
/// reaches the document.
#[derive(Debug, Default)]
pub struct PictureCache {
    entries: HashMap<Validated<ContentHash>, (Entry, Seq<PaintTick>)>,
    held: Count<Octets>,
    clock: Seq<PaintTick>,
}

/// What [`PictureCache::want`] decided for one address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Want {
    /// Unasked until now: the caller asks the Sync worker for it.
    Fetch,
    /// Already asked, decoded or failed: nothing to ask.
    Held,
}

impl PictureCache {
    /// The decoded bytes held now.
    #[must_use]
    pub fn held(&self) -> Count<Octets> {
        self.held
    }

    /// What the view shows for `address`.
    #[must_use]
    pub fn shown(&self, address: &Validated<ContentHash>) -> PictureShown {
        match self.entries.get(address).map(|(entry, _)| entry) {
            Some(Entry::Ready(picture)) => PictureShown::Ready(Arc::clone(picture)),
            Some(Entry::Failed(failure)) => PictureShown::Failed(*failure),
            Some(Entry::Loading) | None => PictureShown::Waiting,
        }
    }

    /// The decoded picture of `address`, if the cache holds it.
    #[must_use]
    pub fn decoded(&self, address: &Validated<ContentHash>) -> Option<Arc<DecodedPicture>> {
        match self.entries.get(address) {
            Some((Entry::Ready(picture), _)) => Some(Arc::clone(picture)),
            _ => None,
        }
    }

    /// Whether `address` waits on the Sync worker.
    #[must_use]
    pub fn is_loading(&self, address: &Validated<ContentHash>) -> bool {
        matches!(self.entries.get(address), Some((Entry::Loading, _)))
    }

    /// Mark `address` painted now, and say whether it must be asked for. An
    /// unasked address turns `Loading`. A failed one stays failed.
    pub fn want(&mut self, address: &Validated<ContentHash>) -> Want {
        self.clock = self.clock.next();
        let now = self.clock;
        match self.entries.get_mut(address) {
            Some((_, painted)) => {
                *painted = now;
                Want::Held
            }
            None => {
                self.entries.insert(address.clone(), (Entry::Loading, now));
                Want::Fetch
            }
        }
    }

    /// Hold `picture` for `address`, then evict until the total fits.
    /// Returns the addresses evicted, which are unasked again: the caller
    /// tells the view to let go of them.
    pub fn insert(
        &mut self,
        address: &Validated<ContentHash>,
        picture: Arc<DecodedPicture>,
    ) -> Vec<Validated<ContentHash>> {
        self.clock = self.clock.next();
        let held = picture.held();
        if let Some((Entry::Ready(old), _)) = self.entries.get(address) {
            self.held = self.held.minus(old.held());
        }
        self.entries
            .insert(address.clone(), (Entry::Ready(picture), self.clock));
        self.held = self.held.plus(held);
        self.evict(address)
    }

    /// Record that `address` failed for good.
    pub fn fail(&mut self, address: &Validated<ContentHash>, failure: MediaFailure) {
        self.clock = self.clock.next();
        if let Some((Entry::Ready(old), _)) = self.entries.get(address) {
            self.held = self.held.minus(old.held());
        }
        self.entries
            .insert(address.clone(), (Entry::Failed(failure), self.clock));
    }

    /// Put `address` back to unasked, whatever it was.
    /// Another address is not touched.
    pub fn forget(&mut self, address: &Validated<ContentHash>) {
        if let Some((Entry::Ready(old), _)) = self.entries.remove(address) {
            self.held = self.held.minus(old.held());
        }
    }

    /// Drop the least recently painted decoded pictures until the total fits
    /// the cap. A transfer in flight is never chosen, and neither is `kept`,
    /// the picture just held: one entry stands even over the cap.
    fn evict(&mut self, kept: &Validated<ContentHash>) -> Vec<Validated<ContentHash>> {
        let mut evicted = Vec::new();
        while self.held > CACHE_CAP {
            let victim = self
                .entries
                .iter()
                .filter(|(address, (entry, _))| {
                    *address != kept && matches!(entry, Entry::Ready(_))
                })
                .min_by_key(|(_, (_, painted))| *painted)
                .map(|(address, _)| address.clone());
            let Some(victim) = victim else {
                break;
            };
            self.forget(&victim);
            evicted.push(victim);
        }
        evicted
    }
}
