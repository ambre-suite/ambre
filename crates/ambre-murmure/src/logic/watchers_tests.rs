use super::*;

const T0: Instant<Authored> = Instant::<Authored>::new(1_700_000_000_000);

fn at(offset: u64) -> Instant<Authored> {
    Instant::<Authored>::new(T0.get() + offset)
}

fn ticked() -> Watchers {
    let mut watchers = Watchers::default();
    watchers.tick(T0);
    watchers
}

// --- MURMURE-124 ---

/// A keystroke owes a typing sample once per refresh period, and a member
/// heard typing stops once no sample refreshes them within the expiry.
#[test]
fn typing_refreshes_while_it_lasts_and_expires_once_it_stops() {
    let mut watchers = ticked();
    assert!(watchers.owes_typing(T0, None), "the first keystroke sends");
    assert!(!watchers.owes_typing(at(TYPING_REFRESH.get() - 1), None));
    assert!(watchers.owes_typing(at(TYPING_REFRESH.get()), None));

    let bob = Id::<User>::mint();
    assert!(watchers.heard(bob, Sample::Typing));
    assert_eq!(watchers.view(), (vec![bob], vec![bob]));
    assert!(!watchers.tick(at(TYPING_EXPIRY.get())), "within the expiry");
    assert!(watchers.tick(at(TYPING_EXPIRY.get() + 1)));
    assert_eq!(
        watchers.view(),
        (vec![bob], Vec::new()),
        "Bob still watches"
    );
}

// --- MURMURE-126 ---

/// A member watches while their samples keep coming, and stops at the
/// expiry or when the relay says they left. This client owes its own
/// sample once per refresh period.
#[test]
fn a_member_watches_while_their_samples_come_and_stops_when_they_leave() {
    let mut watchers = ticked();
    let (bob, carol) = (Id::<User>::mint(), Id::<User>::mint());
    assert!(watchers.is_new(bob));
    assert!(watchers.heard(bob, Sample::Watching));
    assert!(!watchers.is_new(bob));
    assert!(!watchers.heard(bob, Sample::Watching), "no change");
    assert!(watchers.heard(carol, Sample::Watching));

    assert!(watchers.left(carol));
    assert!(!watchers.left(carol));
    assert!(!watchers.tick(at(PRESENCE_EXPIRY.get())));
    assert!(watchers.tick(at(PRESENCE_EXPIRY.get() + 1)));
    assert_eq!(watchers.view(), (Vec::new(), Vec::new()));

    assert!(watchers.owes_watching(T0));
    assert!(!watchers.owes_watching(at(REFRESH_PERIOD.get() - 1)));
    assert!(watchers.owes_watching(at(REFRESH_PERIOD.get())));
}

// --- MURMURE-127 ---

/// A sample is its tag, its state, and a root or zeros: it names no
/// channel, and every one has the same length. A payload of any other
/// shape reads as no sample.
#[test]
fn a_sample_names_no_channel_and_nothing_else_reads_as_one() {
    let root = Id::<Message>::mint();
    for sample in [Sample::Watching, Sample::Typing, Sample::TypingIn(root)] {
        assert_eq!(sample.bytes().len(), SAMPLE_LEN);
        assert_eq!(Sample::read(&sample.bytes()), Some(sample));
    }
    assert_ne!(Sample::Watching.bytes(), crate::presence_sample());
    let mut zero_root = Sample::Typing.bytes().into_bytes();
    zero_root[0] = SampleTag::TypingIn.byte();
    let mut rooted_watch = Sample::TypingIn(root).bytes().into_bytes();
    rooted_watch[0] = SampleTag::Watching.byte();
    let short = &Sample::Typing.bytes().into_bytes()[..SAMPLE_LEN.saturating_len().to_usize() - 1];
    let mut unknown_tag = Sample::Typing.bytes().into_bytes();
    unknown_tag[0] = 0x55;
    let mut off = Sample::Typing.bytes().into_bytes();
    off[1] = 0;
    for payload in [
        &[][..],
        &[SampleTag::Watching.byte(), SampleState::On.byte()],
        short,
        &zero_root,
        &rooted_watch,
        &unknown_tag,
        &off,
    ] {
        let payload = ambre_core::Payload::<ambre_core::EphemeralBytes>::new(payload.to_vec());
        assert_eq!(Sample::read(&payload), None);
    }
}

/// Each sample keeps the bytes every earlier build sent: its tag, the
/// state `1`, then the root or sixteen zeros. A peer on another build
/// reads them so.
#[test]
fn a_sample_keeps_its_bytes() {
    let root = Id::<Message>::from_bytes([0x42; 16]);
    let with = |tag: u8, rest: [u8; 16]| {
        let mut bytes = vec![tag, 1];
        bytes.extend(rest);
        bytes
    };
    assert_eq!(Sample::Watching.bytes(), with(0x57, [0; 16]));
    assert_eq!(Sample::Typing.bytes(), with(0x54, [0; 16]));
    assert_eq!(Sample::TypingIn(root).bytes(), with(0x74, [0x42; 16]));
    for sample in [Sample::Watching, Sample::Typing, Sample::TypingIn(root)] {
        let earlier =
            ambre_core::Payload::<ambre_core::EphemeralBytes>::new(sample.bytes().into_bytes());
        assert_eq!(Sample::read(&earlier), Some(sample));
    }
}

// --- MURMURE-536 ---

/// A member typing in a thread types there alone: the channel's list
/// leaves them out, and their move back to the channel changes both.
/// This client owes a sample at once on a new place.
#[test]
fn typing_in_a_thread_is_told_apart_from_the_channel() {
    let mut watchers = ticked();
    let (bob, carol, root) = (
        Id::<User>::mint(),
        Id::<User>::mint(),
        Id::<Message>::mint(),
    );
    assert!(watchers.heard(bob, Sample::TypingIn(root)));
    assert!(!watchers.heard(bob, Sample::TypingIn(root)), "no change");
    assert!(watchers.heard(carol, Sample::Typing));
    assert_eq!(watchers.view().1, [carol]);
    assert_eq!(watchers.in_threads(), [(root, vec![bob])]);
    assert!(watchers.heard(bob, Sample::Typing), "Bob moved");
    assert!(watchers.in_threads().is_empty());

    assert!(watchers.owes_typing(T0, None));
    assert!(watchers.owes_typing(at(1), Some(root)), "a new place");
    assert!(!watchers.owes_typing(at(2), Some(root)));
    assert!(watchers.owes_typing(at(TYPING_REFRESH.get() + 1), Some(root)));
    assert_eq!(Sample::typing(Some(root)), Sample::TypingIn(root));
    assert_eq!(Sample::typing(None), Sample::Typing);
}
