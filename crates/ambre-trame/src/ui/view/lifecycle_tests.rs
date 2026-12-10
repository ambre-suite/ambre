use super::*;

#[test]
fn a_single_cell_clears_and_sends_nothing() {
    let mut sent = false;
    assert!(stats_band_clears(false, || {
        sent = true;
        true
    }));
    assert!(!sent, "a single cell must not send a request");
}

#[test]
fn a_dropped_request_clears_the_band() {
    assert!(stats_band_clears(true, || false));
}

#[test]
fn a_sent_request_keeps_the_last_answer() {
    assert!(!stats_band_clears(true, || true));
}
