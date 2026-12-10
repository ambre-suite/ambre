use super::{Gain, Playout, VolumeSupport, Volumes, level};
use ambre_core::id::{Id, User};
use ambre_core::index::Pos;
use ambre_core::{
    Bounded, MediaSlot, MeterLevel, MicrophoneGain, ParticipantVolume, Seq, SlotSender,
};

fn volume(value: f32) -> Bounded<ParticipantVolume> {
    Bounded::new(value).unwrap_or_else(|| panic!("a volume of {value}"))
}

fn note(slot: u32, sender: u64) -> SlotSender {
    SlotSender {
        slot: MediaSlot::Audio(Pos::new(slot)),
        sender: Seq::new(sender),
    }
}

fn video(slot: u32, sender: u64) -> SlotSender {
    SlotSender {
        slot: MediaSlot::Video(Pos::new(slot)),
        sender: Seq::new(sender),
    }
}

/// The volume the audio slot of `note` plays at once it carries the sender of `note`.
fn carried(
    playout: &mut Playout,
    note: SlotSender,
    volumes: &Volumes,
) -> Bounded<ParticipantVolume> {
    playout
        .carries(note, volumes)
        .unwrap_or_else(|| panic!("an audio slot answers its volume"))
}

/// `MURMURE-651`: a video slot follows the member of its sender, from sender to sender, and
/// plays no sound. A sender the Sync worker has not named is no one's video yet.
#[test]
fn a_video_slot_follows_the_member_of_its_sender() {
    let (bob, carol) = (Id::<User>::mint(), Id::<User>::mint());
    let volumes = Volumes::default();
    let mut playout = Playout::default();
    assert_eq!(playout.carries(video(3, 2), &volumes), None);
    assert!(playout.videos_of(bob).is_empty(), "no member named yet");
    playout.admitted(Seq::new(2), bob);
    playout.admitted(Seq::new(4), carol);
    assert_eq!(playout.videos_of(bob), vec![Pos::new(3)]);
    playout.carries(video(3, 4), &volumes);
    playout.carries(video(1, 2), &volumes);
    assert_eq!(playout.videos_of(bob), vec![Pos::new(1)]);
    assert_eq!(playout.videos_of(carol), vec![Pos::new(3)]);
    playout.carries(note(0, 4), &volumes);
    assert_eq!(playout.member_in(Pos::new(0)), Some(carol));
    assert_eq!(playout.member_in(Pos::new(2)), None);
}

/// `MURMURE-667`: the page names a member to the SFU by the sender the call admitted last, and
/// a member who left names none. The members keep the order of their first admission.
#[test]
fn a_member_is_chosen_by_the_sender_it_was_admitted_with_last() {
    let (bob, carol) = (Id::<User>::mint(), Id::<User>::mint());
    let mut playout = Playout::default();
    assert_eq!(playout.sender_of(bob), None, "no member named yet");
    playout.admitted(Seq::new(2), bob);
    playout.admitted(Seq::new(4), carol);
    playout.admitted(Seq::new(7), bob);
    assert_eq!(playout.sender_of(bob), Some(Seq::new(7)));
    assert_eq!(playout.sender_of(carol), Some(Seq::new(4)));
    assert_eq!(playout.participants(), vec![bob, carol]);
    playout.departed(Seq::new(7));
    assert_eq!(playout.sender_of(bob), Some(Seq::new(2)));
    playout.departed(Seq::new(2));
    assert_eq!(
        playout.sender_of(bob),
        None,
        "a member who left names no sender"
    );
}

/// `CALL-085`, `CALL-086`, `CALL-087`: a member turned down to nothing plays silence in the
/// slot that carries it, and in the slot it moves to. The other member keeps its own volume,
/// in the slot it moves to as well.
#[test]
fn a_volume_follows_its_member_from_slot_to_slot() {
    let (bob, carol) = (Id::<User>::mint(), Id::<User>::mint());
    let mut volumes = Volumes::default();
    volumes.set(bob, Bounded::<ParticipantVolume>::SILENT);
    volumes.set(carol, volume(0.5));
    let mut playout = Playout::default();
    assert_eq!(playout.admitted(Seq::new(2), bob), Vec::new());
    playout.admitted(Seq::new(3), carol);
    assert_eq!(
        carried(&mut playout, note(0, 2), &volumes),
        Bounded::<ParticipantVolume>::SILENT
    );
    assert_eq!(carried(&mut playout, note(1, 3), &volumes), volume(0.5));
    // The slots swap their senders.
    assert_eq!(carried(&mut playout, note(0, 3), &volumes), volume(0.5));
    assert_eq!(
        carried(&mut playout, note(1, 2), &volumes),
        Bounded::<ParticipantVolume>::SILENT
    );
    assert_eq!(playout.slots_of(bob), vec![Pos::new(1)]);
    assert_eq!(playout.slots_of(carol), vec![Pos::new(0)]);
}

/// `CALL-087`: a member who joins again under a new sender index keeps its volume. A note
/// that comes before the name of its sender plays at the full level. The name then hands the
/// slot to the volume of its member.
#[test]
fn a_new_sender_index_of_one_member_keeps_its_volume() {
    let bob = Id::<User>::mint();
    let mut volumes = Volumes::default();
    volumes.set(bob, Bounded::<ParticipantVolume>::SILENT);
    let mut playout = Playout::default();
    playout.admitted(Seq::new(2), bob);
    carried(&mut playout, note(0, 2), &volumes);
    playout.departed(Seq::new(2));
    assert_eq!(
        carried(&mut playout, note(2, 7), &volumes),
        Bounded::<ParticipantVolume>::FULL
    );
    assert_eq!(playout.admitted(Seq::new(7), bob), vec![Pos::new(2)]);
    assert_eq!(
        playout.volume_of(Pos::new(2), &volumes),
        Bounded::<ParticipantVolume>::SILENT
    );
    assert_eq!(playout.participants(), vec![bob]);
}

/// `CALL-088`: a slot takes the volume of its new sender at the note itself, whatever the
/// former sender played at.
#[test]
fn a_slot_takes_the_volume_of_its_new_sender_at_the_note() {
    let (bob, carol) = (Id::<User>::mint(), Id::<User>::mint());
    let mut volumes = Volumes::default();
    volumes.set(bob, Bounded::<ParticipantVolume>::SILENT);
    let mut playout = Playout::default();
    playout.admitted(Seq::new(2), bob);
    playout.admitted(Seq::new(3), carol);
    carried(&mut playout, note(0, 2), &volumes);
    assert_eq!(
        carried(&mut playout, note(0, 3), &volumes),
        Bounded::<ParticipantVolume>::FULL
    );
    assert_eq!(
        carried(&mut playout, note(0, 2), &volumes),
        Bounded::<ParticipantVolume>::SILENT
    );
}

/// `MURMURE-618`: the volumes and the gain read back from the local storage. A stored text
/// that does not parse, or a value out of bounds, is no choice.
#[test]
fn the_volumes_and_the_gain_read_back_from_the_local_storage() {
    let bob = Id::<User>::mint();
    let mut volumes = Volumes::default();
    volumes.set(bob, volume(0.25));
    let stored = volumes.to_stored();
    assert_eq!(Volumes::from_stored(Some(&stored)), volumes);
    assert_eq!(Volumes::from_stored(Some("{not json")), Volumes::default());
    assert_eq!(
        Volumes::from_stored(Some(&stored.replace("0.25", "3"))),
        Volumes::default(),
        "a volume past full scale"
    );
    assert_eq!(stored, format!("{bob}=0.25"));
    volumes.set(bob, Bounded::<ParticipantVolume>::FULL);
    assert_eq!(volumes, Volumes::default(), "the full level keeps no entry");

    let gain = Gain::ByHand(Bounded::new(1.5).unwrap_or_else(|| panic!("a gain")));
    let stored = gain.to_stored();
    assert_eq!(Gain::from_stored(stored.as_deref()), gain);
    assert_eq!(Gain::Automatic.to_stored(), None);
    assert_eq!(Gain::from_stored(None), Gain::Automatic);
    assert_eq!(Gain::from_stored(Some("9")), Gain::Automatic);
}

/// The bounds of the call microphone gain row of `ambre-spec-budgets.md section 1`.
#[test]
fn a_gain_past_its_cap_is_refused() {
    assert!(Bounded::<MicrophoneGain>::new(2.0).is_some());
    assert!(Bounded::<MicrophoneGain>::new(2.01).is_none());
    assert!(Bounded::<MicrophoneGain>::new(-0.01).is_none());
    assert_eq!(
        Gain::Automatic.factor(),
        Bounded::<MicrophoneGain>::UNCHANGED
    );
}

/// `MURMURE-616`: the meter shows the root mean square of a window, silence for none.
#[test]
fn the_meter_shows_the_root_mean_square_of_a_window() {
    assert_eq!(level(&[]), Bounded::<MeterLevel>::MIN);
    assert_eq!(level(&[0.0; 64]), Bounded::<MeterLevel>::MIN);
    let full: Vec<f32> = (0..64)
        .map(|i| if i % 2 == 0 { 1.0 } else { -1.0 })
        .collect();
    assert_eq!(level(&full), Bounded::<MeterLevel>::MAX);
    assert_eq!(level(&[3.0, -3.0]), Bounded::<MeterLevel>::MAX);
    let half = level(&[0.5, -0.5, 0.5, -0.5]).get();
    assert!((half - 0.5).abs() < 1e-6, "{half}");
}

/// `MURMURE-617`: a slider spells a volume and a gain in percent, and reads them back.
#[test]
fn a_slider_spells_a_volume_and_a_gain_in_percent() {
    assert_eq!(
        super::volume_from_slider("0"),
        Some(Bounded::<ParticipantVolume>::SILENT)
    );
    assert_eq!(
        super::volume_from_slider("100"),
        Some(Bounded::<ParticipantVolume>::FULL)
    );
    assert_eq!(super::volume_from_slider("101"), None);
    assert_eq!(super::volume_from_slider("half"), None);
    assert_eq!(
        super::gain_from_slider("200"),
        Bounded::<MicrophoneGain>::new(2.0)
    );
    assert_eq!(super::gain_from_slider("201"), None);
    assert_eq!(super::slider_of_volume(volume(0.25)), "25");
    assert_eq!(super::slider_of_gain(Bounded::<MicrophoneGain>::MAX), "200");
}

/// `MURMURE-614`, `MURMURE-615`: a volume read back unchanged offers the volumes, and a
/// volume the element kept does not.
#[test]
fn a_read_only_volume_offers_no_volume_for_a_participant() {
    let asked = volume(0.5);
    assert!(VolumeSupport::read(asked, asked).offers_volumes());
    assert!(!VolumeSupport::read(asked, Bounded::<ParticipantVolume>::FULL).offers_volumes());
}
