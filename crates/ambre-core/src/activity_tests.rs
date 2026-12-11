use super::*;

/// An anchor of `len` bytes, read through serde as the postcard hop reads
/// one: no bound is checked on the way in.
fn decoded_anchor(len: usize) -> ActivityAnchor {
    let bytes = postcard::to_allocvec(&vec![7_u8; len]).unwrap();
    postcard::from_bytes(&bytes).unwrap()
}

/// An anchor at the bound passes the seal's check, and one byte past it
/// does not.
#[test]
fn an_anchor_of_the_bound_passes_and_one_past_it_does_not() {
    let at = decoded_anchor(MAX_ANCHOR_LEN);
    assert_eq!(at.clone().within_bound(), Some(at));
    assert_eq!(decoded_anchor(MAX_ANCHOR_LEN + 1).within_bound(), None);
}

/// An anchor past the bound that serde let in is refused at encode, so
/// the seal never writes bytes that decode would refuse.
#[test]
fn encoding_a_decoded_anchor_past_the_bound_is_refused() {
    let summary = ActivitySummary {
        kind: ActivityKind::Content,
        mentions: Vec::new(),
        mentions_all: MentionScope::Named,
        anchor: Some(decoded_anchor(MAX_ANCHOR_LEN + 1)),
        call: None,
    };
    assert_eq!(summary.encode(), Err(SummaryError::LongAnchor));
    let at = ActivitySummary {
        anchor: Some(decoded_anchor(MAX_ANCHOR_LEN)),
        ..summary
    };
    assert!(at.encode().is_ok());
}

fn user(byte: u8) -> Id<User> {
    Id::<User>::from_bytes([byte; 16])
}

fn summary() -> ActivitySummary {
    ActivitySummary {
        kind: ActivityKind::Content,
        mentions: vec![user(1), user(2)],
        mentions_all: MentionScope::Named,
        anchor: ActivityAnchor::new(b"root".to_vec()),
        call: None,
    }
}

#[test]
fn a_summary_reads_back_and_leaves_what_follows() {
    let mut bytes = summary().encode().expect("within bounds");
    bytes.extend_from_slice(b"delta");
    let (read, rest) = ActivitySummary::decode(&bytes).expect("a summary");
    assert_eq!(read, summary());
    assert_eq!(rest, b"delta");
}

/// A call cue of each kind reads back whole and leaves what follows. One
/// cut inside its call is refused (the Murmure calls spec, the ring).
#[test]
fn a_call_cue_of_each_kind_reads_back_and_a_cut_one_is_refused() {
    for kind in [CueKind::Ring, CueKind::Decline, CueKind::End] {
        let cued = ActivitySummary {
            call: Some(CallCue {
                call: Id::<Call>::from_bytes([7; 16]),
                kind,
                at: Instant::<Authored>::new(1_700_000_000_123),
            }),
            mentions_all: MentionScope::All,
            ..summary()
        };
        let mut bytes = cued.encode().expect("within bounds");
        bytes.extend_from_slice(b"delta");
        let (read, rest) = ActivitySummary::decode(&bytes).expect("a summary");
        assert_eq!(read, cued);
        assert_eq!(rest, b"delta");
        bytes.truncate(bytes.len() - 5 - 9);
        assert_eq!(ActivitySummary::decode(&bytes), Err(SummaryError::Short));
    }
}

#[test]
fn a_summary_past_its_bounds_is_refused() {
    let crowd = ActivitySummary {
        mentions: (0..=64).map(user).collect(),
        ..summary()
    };
    assert_eq!(crowd.encode(), Err(SummaryError::TooManyMentions));
    assert!(ActivityAnchor::new(vec![0; MAX_ANCHOR_LEN + 1]).is_none());
    let mut bytes = summary().encode().expect("within bounds");
    bytes.truncate(bytes.len() - 1);
    assert_eq!(ActivitySummary::decode(&bytes), Err(SummaryError::Short));
    assert_eq!(
        ActivitySummary::decode(&[9, 0, 0, 0]),
        Err(SummaryError::UnknownKind(9))
    );
    assert_eq!(
        ActivitySummary::decode(&[0, 0, 65]),
        Err(SummaryError::TooManyMentions)
    );
}

#[test]
fn an_update_with_a_summary_moves_its_counters() {
    let mut counters = ActivityCounters::default();
    counters.advance(Some(&summary()), Some(user(2)));
    counters.advance(
        Some(&ActivitySummary {
            kind: ActivityKind::Reaction,
            mentions: Vec::new(),
            mentions_all: MentionScope::All,
            anchor: None,
            call: None,
        }),
        None,
    );
    counters.advance(Some(&summary()), Some(user(9)));
    assert_eq!(
        counters,
        ActivityCounters {
            content: Count::<ContentUpdates>::new(2),
            reactions: Count::<ReactionUpdates>::new(1),
            mentions: Count::<MentionUpdates>::new(2),
            active: Activity::Active,
            ..ActivityCounters::default()
        }
    );
}

#[test]
fn an_update_with_no_summary_marks_activity_and_counts_nothing() {
    let mut counters = ActivityCounters::default();
    counters.advance(None, Some(user(1)));
    assert_eq!(
        counters,
        ActivityCounters {
            active: Activity::Active,
            ..ActivityCounters::default()
        }
    );
}
