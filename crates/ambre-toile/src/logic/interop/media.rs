//! Media placeholder state machine + bounded local cache (`toile-media`).
//!
//! This is the **pure, host-testable** core of the media pipeline. It models the
//! `Loading -> Ready | Failed` lifecycle of a content-addressed blob, and the
//! local LRU cache that makes zoom/pan revisits refetch-free. It deliberately
//! does **not** hash, encrypt, compress, or touch the network. The real blake2b
//! hashing, and all crypto, runs in the Sync thread, which owns the plaintext.
//! The cache is keyed by a [`ContentHash`] the caller supplies, so nothing here
//! ever inspects plaintext bytes.
//!
//! The board engine owns one, holding the stored files it decoded for the
//! screen (`TOILE-IO-208`, `TOILE-IO-212`).

use ambre_core::Count;
use ambre_core::Validated;
use ambre_core::hash::HashMap;

/// The content address of a media blob. The hash itself is computed
/// Sync-side; interop only routes it.
pub use ambre_core::ContentHash;

/// Lifecycle of one cached blob. `Loading` is in-flight (a download was issued,
/// pixels not yet back) and `Ready` holds decoded pixels. `Failed` recorded a
/// fetch/decode error, so the UI can paint a broken-image affordance without
/// re-issuing the request in a tight loop.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MediaState {
    Loading,
    Ready,
    Failed,
}

/// What a [`MediaCache::request`] resolved to. `Fetch` means this hash was not
/// known and the caller must issue a `DownloadMedia`. `CacheHit` means an entry
/// already exists (in-flight, ready, or failed) and **no** new fetch is due. That
/// is the content-addressing dedup that keeps identical images to a single blob.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RequestOutcome {
    Fetch,
    CacheHit(MediaState),
    /// As many fetches as the cache holds are in flight: nothing is fetched,
    /// and the next request tries again (`TOILE-324`, audit `W471`).
    Busy,
}

/// The longest side, in pixels, of a stored file decoded for the screen
/// (`TOILE-IO-208`, `ambre-spec-budgets.md section 6`). Four times the
/// thumbnail edge, and at four bytes a pixel at most 4 MiB a picture.
pub const SHARP_EDGE: ambre_core::Px<ambre_core::Image> = ambre_core::Px::new(1024);

/// The slots of the cache the board engine holds for the screen
/// (`ambre-spec-budgets.md section 6`). Each holds at most one picture at
/// [`SHARP_EDGE`], so the cache stays under 32 MiB.
pub const SHARP_SLOTS: Count<CachedBlobs> = Count::<CachedBlobs>::new(8);

/// One cache slot: the lifecycle state plus, once `Ready`, the decoded pixels the
/// `toile-board-rendering` texture path uploads. Pixels stay `None` while `Loading`/`Failed`.
struct Entry<P> {
    state: MediaState,
    pixels: Option<P>,
}

/// How many blobs a media cache holds.
pub enum CachedBlobs {}

impl ambre_core::NarrowCount for CachedBlobs {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("CachedBlobCount");
}

/// The most blobs a media cache keeps resident. A bound is no count: it never
/// counts up, and the cache only compares its count against it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediaCacheCapacity(Count<CachedBlobs>);

impl MediaCacheCapacity {
    /// A bound of `blobs`. A bound of zero becomes one, so a single in-flight
    /// request always has a slot.
    pub fn new(blobs: Count<CachedBlobs>) -> Self {
        Self(blobs.max(Count::<CachedBlobs>::new(1)))
    }

    /// Whether a cache that holds `held` blobs is past this bound.
    pub fn is_exceeded_by(self, held: Count<CachedBlobs>) -> bool {
        held > self.0
    }
}

/// Bounded, content-addressed LRU cache with placeholder-then-load semantics.
/// Eviction is least-recently-used, but an in-flight `Loading` entry is never
/// evicted (its pending download would resolve into a dropped slot). The cache
/// never holds plaintext beyond the session -- it lives in Logic-thread memory
/// only, consistent with the confidentiality posture.
pub struct MediaCache<P = Vec<u8>> {
    capacity: MediaCacheCapacity,
    entries: HashMap<Validated<ContentHash>, Entry<P>>,
    /// Access order, least-recently-used at the front, most-recently at the back.
    order: Vec<Validated<ContentHash>>,
}

impl<P> MediaCache<P> {
    /// A cache bounded to `capacity` resident blobs.
    pub fn new(capacity: MediaCacheCapacity) -> Self {
        Self {
            capacity,
            entries: HashMap::default(),
            order: Vec::new(),
        }
    }

    /// Number of resident entries (any state).
    pub fn len(&self) -> Count<CachedBlobs> {
        Count::<CachedBlobs>::of(self.entries.len())
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Request a blob's pixels. On the first request for `hash` the slot is
    /// created `Loading` and [`RequestOutcome::Fetch`] is returned -- the caller
    /// issues a `DownloadMedia`. A repeated request (in-flight, ready, or failed)
    /// returns [`RequestOutcome::CacheHit`] and issues no fetch: the dedup that
    /// collapses identical images to one blob.
    pub fn request(&mut self, hash: &Validated<ContentHash>) -> RequestOutcome {
        if let Some(entry) = self.entries.get(hash) {
            let state = entry.state;
            self.touch(hash);
            return RequestOutcome::CacheHit(state);
        }
        if self.is_busy() {
            return RequestOutcome::Busy;
        }
        self.insert(
            hash.clone(),
            Entry {
                state: MediaState::Loading,
                pixels: None,
            },
        );
        RequestOutcome::Fetch
    }

    /// Whether a request for a new address would find every slot in flight
    /// and answer [`RequestOutcome::Busy`].
    pub fn is_busy(&self) -> bool {
        // A board names any count of hashes. A loading slot is never evicted,
        // so the loads in flight stop at the capacity (`TOILE-324`).
        let loading = self
            .entries
            .values()
            .filter(|entry| entry.state == MediaState::Loading)
            .count();
        self.capacity
            .is_exceeded_by(Count::<CachedBlobs>::of(loading + 1))
    }

    /// Resolve an in-flight (or unknown) blob to `Ready`, storing its decoded
    /// pixels. Returns `true` if a `Loading` slot was fulfilled, `false` if it
    /// resolved an unknown or already-terminal slot. The transition is still
    /// applied: last write wins, matching a late-arriving download. Touches the
    /// entry as most-recently-used.
    pub fn resolve(&mut self, hash: &Validated<ContentHash>, pixels: P) -> bool {
        let was_loading = matches!(
            self.entries.get(hash).map(|e| e.state),
            Some(MediaState::Loading)
        );
        match self.entries.get_mut(hash) {
            Some(entry) => {
                entry.state = MediaState::Ready;
                entry.pixels = Some(pixels);
                self.touch(hash);
            }
            None => {
                self.insert(
                    hash.clone(),
                    Entry {
                        state: MediaState::Ready,
                        pixels: Some(pixels),
                    },
                );
            }
        }
        was_loading
    }

    /// Mark a blob's fetch/decode as failed. Idempotent; creates the slot
    /// if the failure races ahead of the request record.
    pub fn fail(&mut self, hash: &Validated<ContentHash>) {
        match self.entries.get_mut(hash) {
            Some(entry) => {
                entry.state = MediaState::Failed;
                entry.pixels = None;
                self.touch(hash);
            }
            None => {
                self.insert(
                    hash.clone(),
                    Entry {
                        state: MediaState::Failed,
                        pixels: None,
                    },
                );
            }
        }
    }

    /// The current lifecycle state of `hash`, or `None` if never requested.
    pub fn state(&self, hash: &Validated<ContentHash>) -> Option<MediaState> {
        self.entries.get(hash).map(|e| e.state)
    }

    /// The decoded pixels of a `Ready` blob, or `None` otherwise. A cache hit here
    /// is the "0 refetch" path.
    pub fn pixels(&self, hash: &Validated<ContentHash>) -> Option<&P> {
        self.entries.get(hash).and_then(|e| e.pixels.as_ref())
    }

    // --- internal LRU bookkeeping -------------------------------------------

    /// Move `hash` to the most-recently-used position. Assumes it is resident.
    fn touch(&mut self, hash: &Validated<ContentHash>) {
        if let Some(pos) = self.order.iter().position(|h| h == hash) {
            let h = self.order.remove(pos);
            self.order.push(h);
        }
    }

    /// Insert a fresh entry as most-recently-used, evicting the LRU non-`Loading`
    /// entry if over capacity.
    fn insert(&mut self, hash: Validated<ContentHash>, entry: Entry<P>) {
        self.entries.insert(hash.clone(), entry);
        self.order.push(hash);
        self.evict_if_needed();
    }

    /// Drop least-recently-used entries until within capacity, skipping any
    /// `Loading` slot so an in-flight download never resolves into a hole.
    fn evict_if_needed(&mut self) {
        while self.capacity.is_exceeded_by(self.len()) {
            let victim = self.order.iter().position(|h| {
                self.entries
                    .get(h)
                    .map(|e| e.state != MediaState::Loading)
                    .unwrap_or(false)
            });
            match victim {
                Some(pos) => {
                    let h = self.order.remove(pos);
                    self.entries.remove(&h);
                }
                // Every resident entry is in-flight: nothing is safe to evict, so
                // we exceed capacity transiently rather than drop a pending load.
                None => break,
            }
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "media_tests.rs"]
mod tests;
