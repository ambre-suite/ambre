use super::*;

/// The hash that repeats the hex digit `s` sixty-four times.
fn h(s: &str) -> Validated<ContentHash> {
    Validated::<ContentHash>::parse(s.repeat(64)).expect("a hex digit")
}

#[test]
fn first_request_fetches_then_dedups() {
    let mut cache =
        MediaCache::<Vec<u8>>::new(MediaCacheCapacity::new(Count::<CachedBlobs>::new(8)));
    assert_eq!(cache.request(&h("a")), RequestOutcome::Fetch);
    // Second request for the same content does not re-fetch (dedup,).
    assert_eq!(
        cache.request(&h("a")),
        RequestOutcome::CacheHit(MediaState::Loading)
    );
    assert_eq!(
        cache.len(),
        Count::<CachedBlobs>::new(1),
        "identical hashes collapse to one entry"
    );
}

#[test]
fn loading_to_ready_carries_pixels() {
    let mut cache =
        MediaCache::<Vec<u8>>::new(MediaCacheCapacity::new(Count::<CachedBlobs>::new(8)));
    cache.request(&h("a"));
    assert!(
        cache.resolve(&h("a"), vec![1, 2, 3]),
        "a Loading slot was filled"
    );
    assert_eq!(cache.state(&h("a")), Some(MediaState::Ready));
    assert_eq!(cache.pixels(&h("a")), Some(&vec![1, 2, 3]));
    // Cache hit on a Ready blob is the 0-refetch path.
    assert_eq!(
        cache.request(&h("a")),
        RequestOutcome::CacheHit(MediaState::Ready)
    );
}

#[test]
fn loading_to_failed() {
    let mut cache =
        MediaCache::<Vec<u8>>::new(MediaCacheCapacity::new(Count::<CachedBlobs>::new(8)));
    cache.request(&h("a"));
    cache.fail(&h("a"));
    assert_eq!(cache.state(&h("a")), Some(MediaState::Failed));
    assert_eq!(cache.pixels(&h("a")), None);
    assert_eq!(
        cache.request(&h("a")),
        RequestOutcome::CacheHit(MediaState::Failed)
    );
}

#[test]
fn lru_evicts_least_recently_used_ready_entry() {
    let mut cache =
        MediaCache::<Vec<u8>>::new(MediaCacheCapacity::new(Count::<CachedBlobs>::new(2)));
    cache.resolve(&h("a"), vec![0]);
    cache.resolve(&h("b"), vec![0]);
    // Touch "a" so "b" becomes least-recently-used.
    assert!(cache.pixels(&h("a")).is_some());
    cache.request(&h("a"));
    cache.resolve(&h("c"), vec![0]); // over capacity -> evict LRU ("b")
    assert_eq!(cache.len(), Count::<CachedBlobs>::new(2));
    assert_eq!(cache.state(&h("b")), None, "b was evicted as LRU");
    assert_eq!(cache.state(&h("a")), Some(MediaState::Ready));
    assert_eq!(cache.state(&h("c")), Some(MediaState::Ready));
}

#[test]
fn loading_entries_are_never_evicted() {
    let mut cache =
        MediaCache::<Vec<u8>>::new(MediaCacheCapacity::new(Count::<CachedBlobs>::new(2)));
    cache.request(&h("a")); // in-flight
    cache.resolve(&h("b"), vec![0]);
    cache.resolve(&h("c"), vec![0]); // over capacity: "b" goes, never "a"
    assert_eq!(cache.state(&h("a")), Some(MediaState::Loading));
    assert_eq!(cache.state(&h("b")), None);
    assert!(cache.len() <= Count::<CachedBlobs>::new(2));
}

/// `TOILE-324`, audit `W471`: the loads in flight stop at the capacity. A
/// request past it fetches nothing, and the next one after a load resolved
/// fetches.
#[test]
fn the_loads_in_flight_stop_at_the_capacity() {
    let mut cache =
        MediaCache::<Vec<u8>>::new(MediaCacheCapacity::new(Count::<CachedBlobs>::new(1)));
    assert_eq!(cache.request(&h("a")), RequestOutcome::Fetch);
    assert_eq!(cache.request(&h("b")), RequestOutcome::Busy);
    assert_eq!(cache.len(), Count::<CachedBlobs>::new(1));
    cache.resolve(&h("a"), vec![0]);
    assert_eq!(cache.request(&h("b")), RequestOutcome::Fetch);
}

#[test]
fn capacity_zero_coerced_to_one() {
    let mut cache = MediaCache::<Vec<u8>>::new(MediaCacheCapacity::new(Count::<CachedBlobs>::ZERO));
    cache.resolve(&h("a"), vec![0]);
    assert_eq!(cache.len(), Count::<CachedBlobs>::new(1));
}
