//! The volumes of a call (the Murmure calls spec, section 3, the volumes, and
//! `ambre-spec-call-media.md section 3`, the volumes and the gain).
//!
//! The page holds the audio elements, the graph of the gain and the storage. This module decides:
//! * which volume each audio slot plays at, from the sender it carries and the member of that
//!   sender;
//! * what the storage of the browser keeps of the volumes and of the gain;
//! * what the meter shows of a window of samples;
//! * whether the panel offers a volume for a participant at all.
//!
//! It runs on the host, so its tests need no browser. Nothing here reaches a worker: a volume
//! and a gain stay on the page and in the storage of this browser (`ZK-027`).

use ambre_core::id::{Id, User};
use ambre_core::index::Pos;
use ambre_core::{
    AudioSlots, Bounded, MediaSlot, MeterLevel, MicrophoneGain, ParticipantVolume, SenderIndex,
    Seq, SlotSender, StaticKey, StorageKeys, VideoSlots,
};

/// The local storage key of the volume of each member.
const VOLUMES_KEY: StaticKey<StorageKeys> = StaticKey::new("ambre.call.volumes");

/// The local storage key of the gain of the microphone, absent for the automatic gain.
const GAIN_KEY: StaticKey<StorageKeys> = StaticKey::new("ambre.call.gain");

/// Whether an audio element of this browser takes the volume the page sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolumeSupport {
    /// The volume of an element is read-only, as on iOS: the panel offers no volume for a
    /// participant (`MURMURE-615`).
    ReadOnly,
    /// The element plays at the volume the page sets.
    Writable,
}

impl VolumeSupport {
    /// What the page read when it set a probe element to `asked`: the volume read back.
    #[must_use]
    pub fn read(asked: Bounded<ParticipantVolume>, read_back: Bounded<ParticipantVolume>) -> Self {
        if asked == read_back {
            Self::Writable
        } else {
            Self::ReadOnly
        }
    }

    /// Whether the panel offers a volume for each participant (`MURMURE-614`, `MURMURE-615`).
    #[must_use]
    pub fn offers_volumes(self) -> bool {
        self == Self::Writable
    }
}

/// The volume of each member this browser set, by member. A member with no entry plays at the
/// full level of its element.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Volumes {
    /// Each member set below the full level, once. A call holds a few dozen at most, so a
    /// vector serves where a map would add its code to the page.
    by_member: Vec<(Id<User>, Bounded<ParticipantVolume>)>,
}

impl Volumes {
    /// The key of the local storage that holds the volumes. They stay on the device, and no
    /// document holds them (`MURMURE-618`, `MURMURE-619`).
    #[must_use]
    pub const fn storage_key() -> StaticKey<StorageKeys> {
        VOLUMES_KEY
    }

    /// The volumes the local storage holds as `stored`: one `member=volume` per entry, the
    /// entries split by commas. No entry, or an entry that does not parse, is no volume set.
    #[must_use]
    pub fn from_stored(stored: Option<&str>) -> Self {
        let mut volumes = Self::default();
        for entry in stored.unwrap_or_default().split(',') {
            let parsed = entry.split_once('=').and_then(|(member, volume)| {
                let member = Id::<User>::parse_str(member).ok()?;
                let volume = volume.parse::<f32>().ok().and_then(Bounded::new)?;
                Some((member, volume))
            });
            if let Some((member, volume)) = parsed {
                volumes.set(member, volume);
            }
        }
        volumes
    }

    /// The text the local storage keeps. The page alone writes it and reads it back. So a short
    /// text of its own serves, where a JSON codec would add its code to the page.
    #[must_use]
    pub fn to_stored(&self) -> String {
        self.by_member
            .iter()
            .map(|(member, volume)| format!("{member}={}", volume.get()))
            .collect::<Vec<_>>()
            .join(",")
    }

    /// The volume of `member`.
    #[must_use]
    pub fn of(&self, member: Id<User>) -> Bounded<ParticipantVolume> {
        self.by_member
            .iter()
            .find(|(m, _)| *m == member)
            .map(|(_, volume)| *volume)
            .unwrap_or_default()
    }

    /// Sets the volume of `member`. The full level removes its entry.
    pub fn set(&mut self, member: Id<User>, volume: Bounded<ParticipantVolume>) {
        self.by_member.retain(|(m, _)| *m != member);
        if volume != Bounded::<ParticipantVolume>::FULL {
            self.by_member.push((member, volume));
        }
    }
}

/// The gain of the microphone.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Gain {
    /// The automatic gain of the browser sets the level.
    #[default]
    Automatic,
    /// A gain set by hand, with the automatic gain off (`CALL-089`).
    ByHand(Bounded<MicrophoneGain>),
}

impl Gain {
    /// The key of the local storage that holds the gain (`MURMURE-618`).
    #[must_use]
    pub const fn storage_key() -> StaticKey<StorageKeys> {
        GAIN_KEY
    }

    /// The gain the local storage holds as `stored`: no entry, or one out of bounds, is the
    /// automatic gain.
    #[must_use]
    pub fn from_stored(stored: Option<&str>) -> Self {
        stored
            .and_then(|text| text.parse::<f32>().ok())
            .and_then(Bounded::new)
            .map_or(Self::Automatic, Self::ByHand)
    }

    /// The text the local storage keeps, `None` for the automatic gain, whose entry goes.
    #[must_use]
    pub fn to_stored(self) -> Option<String> {
        match self {
            Self::Automatic => None,
            Self::ByHand(gain) => Some(gain.get().to_string()),
        }
    }

    /// The factor the graph of the send side applies: the captured level for the automatic
    /// gain, which sends the capture track with no graph.
    #[must_use]
    pub fn factor(self) -> Bounded<MicrophoneGain> {
        match self {
            Self::Automatic => Bounded::<MicrophoneGain>::UNCHANGED,
            Self::ByHand(gain) => gain,
        }
    }
}

/// What the page knows of the slots of its call. It holds the sender each audio slot and each
/// video slot carries, and the member of each sender index the Sync worker admitted.
#[derive(Debug, Default)]
pub struct Playout {
    /// The sender of each audio slot, once per slot. A receiver holds a few slots.
    slots: Vec<(Pos<AudioSlots>, Seq<SenderIndex>)>,
    /// The sender of each video slot, once per slot (`MURMURE-651`).
    videos: Vec<(Pos<VideoSlots>, Seq<SenderIndex>)>,
    /// The member of each sender index in the call, once per index.
    members: Vec<(Seq<SenderIndex>, Id<User>)>,
}

impl Playout {
    /// Reads a note of the call worker: the slot carries a new sender (`CALL-084`). For an audio
    /// slot, it answers the volume the slot plays at from now on, the volume of the member of the
    /// new sender (`CALL-088`). A sender the Sync worker has not named yet plays at the full
    /// level, until [`Playout::admitted`] names it. A video slot plays no sound, so it answers
    /// `None`: its picture moves to the tile of the new member (`MURMURE-651`).
    pub fn carries(
        &mut self,
        note: SlotSender,
        volumes: &Volumes,
    ) -> Option<Bounded<ParticipantVolume>> {
        match note.slot {
            MediaSlot::Audio(slot) => {
                self.slots.retain(|(held, _)| *held != slot);
                self.slots.push((slot, note.sender));
                Some(self.volume_of(slot, volumes))
            }
            MediaSlot::Video(slot) => {
                self.videos.retain(|(held, _)| *held != slot);
                self.videos.push((slot, note.sender));
                None
            }
        }
    }

    /// The member the audio slot `slot` carries now, once the Sync worker named its sender.
    #[must_use]
    pub fn member_in(&self, slot: Pos<AudioSlots>) -> Option<Id<User>> {
        self.slots
            .iter()
            .find(|(s, _)| *s == slot)
            .and_then(|(_, sender)| self.member_of(*sender))
    }

    /// The video slots that carry a sender of `member`, lowest first (`MURMURE-651`).
    #[must_use]
    pub fn videos_of(&self, member: Id<User>) -> Vec<Pos<VideoSlots>> {
        let mut slots: Vec<Pos<VideoSlots>> = self
            .videos
            .iter()
            .filter(|(_, sender)| self.member_of(*sender) == Some(member))
            .map(|(slot, _)| *slot)
            .collect();
        slots.sort_unstable();
        slots
    }

    /// The Sync worker admitted `sender`, whose join names `member`. Answers each slot that
    /// carries it, which takes the volume of that member (`CALL-087`).
    pub fn admitted(&mut self, sender: Seq<SenderIndex>, member: Id<User>) -> Vec<Pos<AudioSlots>> {
        self.members.retain(|(index, _)| *index != sender);
        self.members.push((sender, member));
        self.slots_of(member)
    }

    /// The session of `sender` left the call.
    pub fn departed(&mut self, sender: Seq<SenderIndex>) {
        self.members.retain(|(index, _)| *index != sender);
    }

    /// The volume the slot `slot` plays at.
    #[must_use]
    pub fn volume_of(
        &self,
        slot: Pos<AudioSlots>,
        volumes: &Volumes,
    ) -> Bounded<ParticipantVolume> {
        self.slots
            .iter()
            .find(|(s, _)| *s == slot)
            .and_then(|(_, sender)| self.member_of(*sender))
            .map_or(Bounded::<ParticipantVolume>::FULL, |member| {
                volumes.of(member)
            })
    }

    /// Each slot that carries a sender of `member`. A member who left and joined again holds
    /// two sender indexes, and its volume follows both (`CALL-087`).
    #[must_use]
    pub fn slots_of(&self, member: Id<User>) -> Vec<Pos<AudioSlots>> {
        self.slots
            .iter()
            .filter(|(_, sender)| self.member_of(*sender) == Some(member))
            .map(|(slot, _)| *slot)
            .collect()
    }

    /// The members in the call, each once, whose volume the panel offers (`MURMURE-614`).
    #[must_use]
    pub fn participants(&self) -> Vec<Id<User>> {
        let mut members: Vec<Id<User>> = Vec::new();
        for (_, member) in &self.members {
            if !members.contains(member) {
                members.push(*member);
            }
        }
        members
    }

    /// The sender index that names `member` in a choice of videos: the one the call admitted
    /// last. So a member who joined again names its live session (`MURMURE-667`).
    #[must_use]
    pub fn sender_of(&self, member: Id<User>) -> Option<Seq<SenderIndex>> {
        self.members
            .iter()
            .rev()
            .find(|(_, m)| *m == member)
            .map(|(index, _)| *index)
    }

    /// The member of the sender index `sender`, once the Sync worker named it.
    fn member_of(&self, sender: Seq<SenderIndex>) -> Option<Id<User>> {
        self.members
            .iter()
            .find(|(index, _)| *index == sender)
            .map(|(_, member)| *member)
    }
}

/// The volume a slider of the panel spells as `percent`, from 0 to 100, or `None` for a text
/// that names none.
#[must_use]
pub fn volume_from_slider(percent: &str) -> Option<Bounded<ParticipantVolume>> {
    percent
        .parse::<u16>()
        .ok()
        .and_then(|percent| Bounded::new(f32::from(percent) / 100.0))
}

/// The gain a slider of the panel spells as `percent`, from 0 to the cap, or `None` for a text
/// that names none.
#[must_use]
pub fn gain_from_slider(percent: &str) -> Option<Bounded<MicrophoneGain>> {
    percent
        .parse::<u16>()
        .ok()
        .and_then(|percent| Bounded::new(f32::from(percent) / 100.0))
}

/// The percent a slider of the panel shows for `volume`, which [`volume_from_slider`] reads
/// back.
#[must_use]
pub fn slider_of_volume(volume: Bounded<ParticipantVolume>) -> String {
    format!("{:.0}", volume.get() * 100.0)
}

/// The percent a slider of the panel shows for `gain`, which [`gain_from_slider`] reads back.
#[must_use]
pub fn slider_of_gain(gain: Bounded<MicrophoneGain>) -> String {
    format!("{:.0}", gain.get() * 100.0)
}

/// The level a meter shows for a window of `samples`, each in -1 to 1: their root mean square.
/// A sample past full scale reads as full scale, and an empty window as silence.
#[must_use]
pub fn level(samples: &[f32]) -> Bounded<MeterLevel> {
    if samples.is_empty() {
        return Bounded::<MeterLevel>::MIN;
    }
    let squares: f64 = samples
        .iter()
        .map(|sample| f64::from(sample.clamp(-1.0, 1.0)).powi(2))
        .sum();
    #[expect(
        clippy::cast_precision_loss,
        reason = "a window holds a few thousand samples, far below the 2^52 a float holds whole"
    )]
    let mean = squares / samples.len() as f64;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the root mean square of samples in -1..=1 lies in 0..=1, which an f32 holds"
    )]
    let rms = mean.sqrt() as f32;
    Bounded::new(rms.clamp(0.0, 1.0)).unwrap_or(Bounded::<MeterLevel>::MIN)
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "call_volumes_tests.rs"]
mod tests;
