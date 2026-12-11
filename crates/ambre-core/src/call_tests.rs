use super::{KeyGeneration, Seq, Track};
use crate::count::Count;

/// A ratchet stays in its epoch, and a fresh key never meets a ratchet of the epoch
/// before.
#[test]
fn a_ratchet_and_a_fresh_epoch_never_share_a_generation() {
    let first = Seq::<KeyGeneration>::ZERO;
    let ratcheted = first.ratcheted();
    let fresh = first.next_epoch();
    assert_eq!(ratcheted.map(Seq::get), Some(1));
    assert_eq!(fresh.map(Seq::get), Some(1 << 32));
    assert_eq!(fresh.and_then(|f| f.ratchets_since(first)), None);
    assert_eq!(
        ratcheted
            .and_then(|r| r.ratchets_since(first))
            .map(Count::get),
        Some(1)
    );
    let last_step = Seq::<KeyGeneration>::new((1 << 32) - 1);
    assert_eq!(last_step.ratcheted(), None);
    let last_epoch = Seq::<KeyGeneration>::new(((1 << 16) - 1) << 32);
    assert_eq!(last_epoch.next_epoch(), None);
}

/// A key identifier reads back from its 8 bytes, and a field past its width has none.
#[test]
fn a_key_identifier_reads_back_from_its_bytes() {
    let kid = super::KeyIdentifier {
        track: Track::Screen,
        sender: Seq::new(0x3FFF),
        generation: Seq::new((1 << 48) - 1),
    };
    let bytes = kid.to_bytes();
    assert_eq!(
        bytes.as_ref().and_then(super::KeyIdentifier::from_bytes),
        Some(kid)
    );
    let wide = super::KeyIdentifier {
        sender: super::SENDER_INDEX_LIMIT,
        ..kid
    };
    assert_eq!(wide.to_bytes(), None);
}

/// `CALL-084`: the note of a new sender reads back from the bytes that cross to the page.
#[test]
fn a_slot_sender_reads_back_from_its_bytes() {
    for slot in [
        super::MediaSlot::Audio(crate::index::Pos::new(2)),
        super::MediaSlot::Video(crate::index::Pos::new(7)),
    ] {
        let note = super::SlotSender {
            slot,
            sender: Seq::new(0x3FFF),
        };
        assert_eq!(super::SlotSender::from_bytes(&note.to_bytes()), Some(note));
    }
    // A first byte that names no kind of slot reads as no note.
    let mut bytes = *super::SlotSender {
        slot: super::MediaSlot::Audio(crate::index::Pos::new(0)),
        sender: Seq::new(1),
    }
    .to_bytes()
    .as_array();
    bytes[0] = 2;
    assert_eq!(
        super::SlotSender::from_bytes(&crate::FixedBytes::from_array(bytes)),
        None
    );
}

/// Each track reads back from its two bits, and the fourth value names none.
#[test]
fn each_track_reads_back_from_its_bits() {
    for track in [Track::Audio, Track::Camera, Track::Screen] {
        assert_eq!(Track::from_bits(track.bits()), Some(track));
    }
    assert_eq!(Track::from_bits(3), None);
}
