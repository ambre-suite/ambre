use super::*;

/// A depth never goes below zero: a pop with no push has no depth.
#[test]
fn a_pop_with_no_push_has_no_depth() {
    assert_eq!(popped(Count::ZERO), None);
    let one = Count::<OpenPushes>::ZERO.incremented();
    assert!(!one.is_zero());
    assert_eq!(popped(one).map(Count::<OpenPushes>::is_zero), Some(true));
}

/// The double stops the test at a pop that no push opened.
#[test]
#[should_panic(expected = "pop_clip without a matching push_clip")]
fn an_unbalanced_pop_stops_the_test() {
    RecordingSurface::new().pop_clip();
}
