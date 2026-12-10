use super::{ChannelDocumentKind, SegmentState};

/// Every kind reads back from the word it stores.
#[test]
fn each_kind_reads_back_from_its_stored_word() {
    use ChannelDocumentKind::{Amendments, Meta, Segment, Thread};
    for kind in [Meta, Segment, Amendments, Thread] {
        assert_eq!(ChannelDocumentKind::parse(kind.as_str()), Some(kind));
    }
    assert_eq!(ChannelDocumentKind::parse("space"), None);
}

/// Every state reads back from the word it stores.
#[test]
fn each_segment_state_reads_back_from_its_stored_word() {
    use SegmentState::{Active, Closing, Final};
    for state in [Active, Closing, Final] {
        assert_eq!(SegmentState::parse(state.as_str()), Some(state));
    }
    assert_eq!(SegmentState::parse("open"), None);
}
