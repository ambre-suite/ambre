use super::*;

/// Two sources pinned to one peer mint one sequence, and no id repeats
/// inside it.
#[test]
fn a_seeded_source_repeats_its_sequence_and_never_an_id() {
    let first = IdSource::seeded(ambre_core::PeerId::new(0x5EED));
    let second = IdSource::seeded(ambre_core::PeerId::new(0x5EED));
    let a: Vec<Uuid> = (0..4).map(|_| first.mint()).collect();
    let b: Vec<Uuid> = (0..4).map(|_| second.mint()).collect();
    assert_eq!(a, b);
    for (i, id) in a.iter().enumerate() {
        assert!(!a.iter().skip(i + 1).any(|other| other == id));
    }
}

/// The last place of a sequence mints an id of its own. A wrapping `u64`
/// counter came back to zero there. Its two top bits also fell under the
/// variant mask, so place 2^62 packed to the id of place zero.
#[test]
fn a_seeded_source_never_reissues_an_id_at_the_end_of_its_sequence() {
    let peer = ambre_core::PeerId::new(0x5EED);
    let start: Uuid = IdSource::seeded(peer).mint();
    let end = IdSource::Seeded {
        peer,
        next: Cell::new(Some(IdSequence::LAST)),
    };
    let last: Uuid = end.mint();
    assert_ne!(last, start);
    assert_eq!(IdSequence::LAST.next(), None);
}

/// Past its last place, a pinned source panics. It neither wraps to an id
/// it minted, nor saturates on the last one, nor mints a random one.
#[test]
#[should_panic(expected = "a pinned peer mints at most 2^62 ids")]
fn a_seeded_source_panics_past_the_end_of_its_sequence() {
    let end = IdSource::Seeded {
        peer: ambre_core::PeerId::new(0x5EED),
        next: Cell::new(Some(IdSequence::LAST)),
    };
    let _last: Uuid = end.mint();
    let _past: Uuid = end.mint();
}

/// The packed id reads as a version 8 id of the RFC variant.
#[test]
fn a_seeded_id_carries_version_8() {
    let bytes = pack(ambre_core::PeerId::new(u64::MAX), IdSequence::LAST);
    let bytes = bytes.as_bytes();
    assert_eq!(bytes[6] >> 4, 0x8);
    assert_eq!(bytes[8] >> 6, 0b10);
}
