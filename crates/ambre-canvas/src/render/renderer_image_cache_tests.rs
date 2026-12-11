use super::*;
use crate::render::media::{CacheEntry, ImageCache, ImageFrames};
use ambre_core::{Count, Octets, Seq};
use ambre_draw::ImageKey;

fn entry(bytes: u64, w: u32, h: u32, last_used: u64) -> CacheEntry<u32> {
    CacheEntry {
        payload: w,
        bytes: Count::<Octets>::new(bytes),
        size: Size::new(Px::new(w), Px::new(h)),
        last_used: frame(last_used),
    }
}

/// The frame `n` frames after the first.
fn frame(n: u64) -> Seq<ImageFrames> {
    (0..n).fold(Seq::ZERO, |at, _| at.next())
}

/// A resident picture is a hit, and the hit stamps the frame clock
/// (`CANVAS-066`). Without the stamp every entry looks equally old, and
/// eviction picks at random rather than least-recently-drawn.
#[test]
fn a_hit_stamps_the_entry_with_the_current_frame() {
    let mut c: ImageCache<u32> = ImageCache::new(Count::<Octets>::new(1024));
    c.insert(ImageKey::new(1), entry(16, 2, 2, 0));
    c.clock = frame(7);
    assert_eq!(
        c.get(ImageKey::new(1), Size::new(Px::new(2), Px::new(2))),
        Some(&2)
    );
    assert_eq!(c.map[&ImageKey::new(1)].last_used, frame(7));
}

/// A key that comes back at a different size is a miss. The caller
/// therefore re-uploads instead of stretching the old texture over new
/// content (`ImageSource::key`).
#[test]
fn a_key_at_another_size_is_a_miss() {
    let mut c: ImageCache<u32> = ImageCache::new(Count::<Octets>::new(1024));
    c.insert(ImageKey::new(1), entry(16, 2, 2, 0));
    assert_eq!(
        c.get(ImageKey::new(1), Size::new(Px::new(4), Px::new(4))),
        None
    );
    assert!(
        c.get(ImageKey::new(1), Size::new(Px::new(2), Px::new(2)))
            .is_some()
    );
}

/// Over budget, the entry drawn longest ago goes first and the recent ones
/// stay (`CANVAS-066`). A cache that evicted by insertion order would drop
/// the picture the user is looking at to keep one they scrolled past.
#[test]
fn the_least_recently_drawn_entry_is_evicted_first() {
    let mut c: ImageCache<u32> = ImageCache::new(Count::<Octets>::new(100));
    c.insert(ImageKey::new(1), entry(40, 1, 1, 5)); // drawn recently
    c.insert(ImageKey::new(2), entry(40, 2, 2, 1)); // drawn long ago
    assert_eq!(c.bytes, Count::<Octets>::new(80));
    c.insert(ImageKey::new(3), entry(40, 3, 3, 9));
    assert!(
        c.bound(ImageKey::new(2)).is_none(),
        "the stalest entry stays"
    );
    assert!(c.bound(ImageKey::new(1)).is_some());
    assert!(c.bound(ImageKey::new(3)).is_some());
    assert_eq!(c.bytes, Count::<Octets>::new(80));
}

/// Re-inserting a key replaces it rather than counting its bytes twice. An
/// image re-uploaded at a new size must not leak the budget of the old one.
#[test]
fn reinserting_a_key_replaces_its_cost() {
    let mut c: ImageCache<u32> = ImageCache::new(Count::<Octets>::new(1024));
    c.insert(ImageKey::new(1), entry(40, 1, 1, 0));
    c.insert(ImageKey::new(1), entry(64, 1, 1, 0));
    assert_eq!(c.map.len(), 1);
    assert_eq!(c.bytes, Count::<Octets>::new(64));
}

/// The cache keeps one picture larger than the whole budget. Evicting down
/// to nothing would paint a placeholder where the user put a photograph,
/// and the next insert reclaims it anyway.
#[test]
fn a_lone_oversized_entry_survives() {
    let mut c: ImageCache<u32> = ImageCache::new(Count::<Octets>::new(100));
    c.insert(ImageKey::new(1), entry(4096, 1, 1, 0));
    assert!(c.bound(ImageKey::new(1)).is_some());
    assert_eq!(c.map.len(), 1);
}
