use super::*;

/// `n` mebibytes.
const fn mb(n: u64) -> Count<Octets> {
    Count::<Octets>::new(n << 20)
}

/// Three documents of 10 MB each, held in the order 1, 2, 3.
fn three() -> Residency<u8> {
    let mut tier = Residency::new();
    for key in 1..=3 {
        tier.hold(key, mb(10));
    }
    tier
}

/// Hold every document the evictions name gone, as the caller does.
fn evict(tier: &mut Residency<u8>, budget: Count<Octets>) -> Vec<u8> {
    let gone = tier.evictions(budget);
    for key in &gone {
        tier.release(*key);
    }
    gone
}

#[test]
fn a_tier_past_its_budget_comes_back_within_it() {
    let mut tier = three();
    tier.hold(4, mb(25));
    evict(&mut tier, mb(32));
    assert!(tier.bytes() <= mb(32));
    assert!(
        tier.holds(4),
        "the last held stays while the rest makes room"
    );
}

#[test]
fn a_tier_within_its_budget_evicts_nothing() {
    assert!(three().evictions(mb(30)).is_empty());
}

#[test]
fn a_pinned_document_never_leaves() {
    let mut tier = three();
    tier.pin(1);
    assert_eq!(evict(&mut tier, Count::<Octets>::new(0)), vec![2, 3]);
    assert!(tier.holds(1));
}

/// Holds `RESID-019`: a copy with a change the relay has not acknowledged
/// is never named, and leaves once the change is acknowledged.
#[test]
fn an_unsent_change_keeps_its_document() {
    let mut tier = three();
    tier.set_unsent(1, Delivery::Unsent);
    assert_eq!(evict(&mut tier, Count::<Octets>::new(0)), vec![2, 3]);
    tier.set_unsent(1, Delivery::Sent);
    assert_eq!(evict(&mut tier, Count::<Octets>::new(0)), vec![1]);
}

/// Holds `RESID-007`: an immutable document leaves first, whatever its
/// last view.
#[test]
fn an_immutable_document_leaves_before_any_other() {
    let mut tier = three();
    tier.set_immutable(3, Mutability::Immutable);
    assert_eq!(tier.evictions(mb(20)), vec![3]);
}

/// Holds `RESID-008`: within a rank, the least recently viewed leaves
/// first, and a reload keeps the order.
#[test]
fn the_least_recently_viewed_leaves_first() {
    let mut tier = three();
    tier.pin(1);
    tier.unpin(1);
    assert_eq!(tier.evictions(mb(10)), vec![2, 3]);
    tier.pin(2);
    tier.unpin(2);
    assert_eq!(tier.evictions(mb(20)), vec![3]);
    let mut reloaded = Residency::new();
    for key in [3, 1, 2] {
        if let Some(held) = tier.get(key) {
            reloaded.restore(key, *held, held.viewed());
        }
    }
    reloaded.hold(4, mb(10));
    assert_eq!(reloaded.evictions(mb(20)), vec![3, 1]);
}

#[test]
fn what_cannot_leave_may_exceed_the_budget_alone() {
    let mut tier = three();
    tier.pin(1);
    tier.set_unsent(2, Delivery::Unsent);
    assert_eq!(evict(&mut tier, mb(1)), vec![3]);
    assert_eq!(tier.bytes(), mb(20));
}
