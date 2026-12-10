use super::*;

#[test]
fn only_the_first_frame_of_an_episode_reports_a_change() {
    let busy = BusyPublisher::new();
    assert!(!busy.is_busy());
    assert!(busy.publish(BusyLevel::Busy));
    assert!(!busy.publish(BusyLevel::Busy));
    assert!(busy.is_busy());
    assert!(busy.publish(BusyLevel::Free));
    assert!(!busy.publish(BusyLevel::Free));
}

#[test]
fn a_busy_outbox_reads_as_a_busy_level() {
    let outbox_busy = [false, true];
    let levels = outbox_busy.map(BusyLevel::from_busy);
    assert_eq!(levels, [BusyLevel::Free, BusyLevel::Busy]);
}
