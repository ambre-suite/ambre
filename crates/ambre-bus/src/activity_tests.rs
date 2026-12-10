use super::*;

/// A summary past the seal's bounds names the channel and drops its
/// anchor, and one within them crosses whole both ways.
#[test]
fn a_summary_past_the_seals_bounds_names_the_channel() {
    let within = ActivitySummary {
        kind: ActivityKind::Edit,
        mentions: vec![Id::<User>::from_bytes([1; 16])],
        mentions_all: crate::MentionScope::Named,
        anchor: ActivityAnchor::new(vec![9; 8]),
        call: None,
    };
    assert_eq!(ActivitySummary::from(within.to_sealed()), within);
    let past = ActivitySummary {
        mentions: vec![Id::<User>::from_bytes([1; 16]); sealed::MAX_MENTIONS + 1],
        anchor: Some(long_anchor()),
        ..within
    };
    let sealed = past.to_sealed();
    assert!(sealed.mentions.is_empty());
    assert_eq!(sealed.mentions_all, MentionScope::All);
    assert_eq!(sealed.anchor, None);
    assert!(sealed.encode().is_ok());
}

/// An anchor past the seal's bound, as the postcard hop carries it.
fn long_anchor() -> ActivityAnchor {
    let bytes = postcard::to_allocvec(&vec![9_u8; sealed::MAX_ANCHOR_LEN + 1]).unwrap();
    postcard::from_bytes(&bytes).unwrap()
}

/// The postcard hop writes an anchor as its bare bytes, and reads one past
/// the seal's bound with no refusal.
#[test]
fn an_anchor_crosses_the_hop_as_its_bare_bytes_whatever_its_length() {
    let anchor = ActivityAnchor::new(vec![1, 2]).unwrap();
    // A length byte, then the bytes: the layout the bus copy wrote.
    assert_eq!(postcard::to_allocvec(&anchor).unwrap(), [2, 1, 2]);
    assert_eq!(long_anchor().as_bytes().len(), sealed::MAX_ANCHOR_LEN + 1);
}
