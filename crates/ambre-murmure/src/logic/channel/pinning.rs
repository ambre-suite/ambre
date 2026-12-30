//! The pins of a channel: the `pinned` map of its `meta`, one entry per
//! message (`features/ambre-spec-murmure-pins.md section 3`).

use super::amending;
use super::records::{identity_of, read_message, segment_entries};
use crate::ChannelState;
use crate::logic::document::schema::{self, Fields, PinKey, Root};
use crate::logic::error::MurmureError;
use crate::message::{Deletion, MessageView, Pin, Pins};
use ambre_bus::{Authored, Instant, Messages};
use ambre_core::Count;
use ambre_core::crdt::CrdtName as _;
use ambre_core::id::{Id, Message, Segment};
use ambre_core::{DeltaBytes, Payload};
use loro::{Container, ContainerID, LoroMapValue, LoroValue, ValueOrContainer};
use std::collections::{HashMap, HashSet};

/// The pins a channel lists: the pin row of `ambre-spec-budgets.md section 6`.
pub(crate) const PIN_CAP: Count<Pins> = Count::<Pins>::new(50);

/// A message and the segment its pin names.
type Place = (Id<Segment>, Id<Message>);

/// Where the pinned messages lie in their segments, so a list of pins reads
/// its messages alone and never a whole segment.
///
/// It needs no upkeep. An identifier derives from the operation that creates
/// its map (`MURMURE-002`), and every client refuses another one
/// (`MURMURE-678`). So the map of a message never changes.
#[derive(Debug, Default)]
pub(super) struct PinPlaces {
    /// The map of each message a walk found.
    maps: HashMap<Place, ContainerID>,
    /// The size of the segment at the last walk that missed a message.
    missed: HashMap<Place, Count<Messages>>,
}

impl PinPlaces {
    /// Drop each place no pin of `pinned` names.
    fn forget_past(&mut self, pinned: &HashSet<Place>) {
        self.maps.retain(|place, _| pinned.contains(place));
        self.missed.retain(|place, _| pinned.contains(place));
    }
}

/// The value of one entry. It is one plain value, written whole, so two
/// members who pin one message at once race for the entry and mix no field.
fn entry_value(segment: Id<Segment>, now: Instant<Authored>) -> LoroValue {
    let fields = [
        (PinKey::Segment, LoroValue::from(segment.to_string())),
        (PinKey::PinnedAt, LoroValue::from(schema::ts_value(now))),
    ];
    let fields = fields.map(|(key, value)| (key.as_str().to_owned(), value));
    LoroValue::Map(LoroMapValue::from(HashMap::from(fields)))
}

/// The pin the entry `key` with `value` spells. `None` for any other
/// spelling, a field missing or one field too many. The check of a delta
/// refuses what this does not read (`MURMURE-876`).
pub(crate) fn read_pin(key: &str, value: &LoroValue) -> Option<Pin> {
    let message = Id::<Message>::parse_str(key).ok()?;
    let LoroValue::Map(fields) = value else {
        return None;
    };
    let field = |key: PinKey| fields.get(key.as_str());
    let (Some(LoroValue::String(segment)), Some(LoroValue::I64(at))) =
        (field(PinKey::Segment), field(PinKey::PinnedAt))
    else {
        return None;
    };
    // A reader looks an entry up by the identifier as written, so a second
    // spelling of one message would be a second pin.
    (message.to_string() == key && fields.len() == PinKey::ALL.len()).then_some(Pin {
        segment: Id::<Segment>::parse_str(segment).ok()?,
        message,
        pinned_at: Instant::<Authored>::new(u64::try_from(*at).ok()?),
    })
}

impl ChannelState {
    /// Pin `message` of `segment` for every member (`MURMURE-340`). `None`
    /// when it is pinned already, so nothing travels.
    ///
    /// The write is one entry of `meta`, so the message stays as it was
    /// (`MURMURE-342`).
    ///
    /// # Errors
    /// [`MurmureError::NotHeld`] for a segment the channel does not hold.
    /// [`MurmureError::NoMessage`] and [`MurmureError::Deleted`] for a message
    /// with nothing to show. [`MurmureError::PinsFull`] at the cap
    /// (`MURMURE-341`). [`MurmureError::NoSession`] before the PeerID of
    /// `meta` landed, and [`MurmureError::Crdt`] when Loro refuses the write.
    pub fn pin(
        &mut self,
        segment: Id<Segment>,
        message: Id<Message>,
        now: Instant<Authored>,
    ) -> Result<Option<Payload<DeltaBytes>>, MurmureError> {
        if !self.holds(segment.document_id()) {
            return Err(MurmureError::NotHeld(segment.document_id()));
        }
        self.locate(&HashSet::from([(segment, message)]));
        match self.read_place(segment, message) {
            Some(Deletion::Live) => {}
            Some(Deletion::Deleted) => return Err(MurmureError::Deleted(message)),
            None => return Err(MurmureError::NoMessage(message)),
        }
        let live = self.live_pins();
        if live.iter().any(|pin| pin.message == message) {
            return Ok(None);
        }
        if Count::<Pins>::of(live.len()) >= PIN_CAP {
            return Err(MurmureError::PinsFull(self.channel_id));
        }
        let (doc, session) = self.meta.session()?;
        schema::root_map(doc, Root::Pinned)
            .insert(&message.to_string(), entry_value(segment, now))?;
        session.export(doc).map(Some)
    }

    /// Take the pin of `message` away, and no other (`MURMURE-343`,
    /// `MURMURE-344`). `None` when it has none. Any member who writes may, so
    /// the message needs no segment held here.
    ///
    /// # Errors
    /// [`MurmureError::NoSession`] before the PeerID of `meta` landed, and
    /// [`MurmureError::Crdt`] when Loro refuses the write.
    pub fn unpin(
        &mut self,
        message: Id<Message>,
    ) -> Result<Option<Payload<DeltaBytes>>, MurmureError> {
        let (doc, session) = self.meta.session()?;
        let pinned = schema::root_map(doc, Root::Pinned);
        let key = message.to_string();
        if pinned.get(&key).is_none() {
            return Ok(None);
        }
        pinned.delete(&key)?;
        session.export(doc).map(Some)
    }

    /// The pins of the channel, newest first, at most `PIN_CAP`
    /// (`MURMURE-339`). Two concurrent pins at the cap leave one entry too
    /// many, and every member then reads the same newest ones.
    pub fn pins(&mut self) -> Vec<Pin> {
        let mut pins = self.live_pins();
        pins.truncate(usize::try_from(PIN_CAP.get()).unwrap_or(usize::MAX));
        pins
    }

    /// Every pin that still shows a message, newest first. It leaves out a pin
    /// whose segment `meta` lists no more, and one whose message is deleted or
    /// absent from its segment (`MURMURE-346`). A segment not loaded says
    /// nothing of its messages, so its pins stay.
    fn live_pins(&mut self) -> Vec<Pin> {
        let listed: HashSet<Id<Segment>> = segment_entries(&self.meta.doc)
            .into_iter()
            .map(|(segment, _)| segment)
            .collect();
        let mut pins = Vec::new();
        schema::root_map(&self.meta.doc, Root::Pinned).for_each(|key, value| {
            if let ValueOrContainer::Value(value) = value
                && let Some(pin) = read_pin(key, &value)
                && listed.contains(&pin.segment)
            {
                pins.push(pin);
            }
        });
        let wanted: HashSet<Place> = pins.iter().map(|pin| (pin.segment, pin.message)).collect();
        self.pin_places.forget_past(&wanted);
        self.locate(&wanted);
        pins.retain(|pin| {
            if self.doc(pin.segment.document_id()).is_some() {
                self.read_place(pin.segment, pin.message) == Some(Deletion::Live)
            } else {
                !self.pin_reads.is_gone(pin.segment, pin.message)
            }
        });
        // The identifier orders two pins of one instant alike on every client.
        pins.sort_by_key(|pin| std::cmp::Reverse((pin.pinned_at, *pin.message.as_bytes())));
        pins
    }

    /// Find the map of each message of `wanted` whose place is not known, in
    /// one walk of each held segment. A segment that did not grow since the
    /// last walk holds no message that walk missed.
    fn locate(&mut self, wanted: &HashSet<Place>) {
        let mut asked: HashMap<Id<Segment>, HashSet<Id<Message>>> = HashMap::new();
        for (segment, message) in wanted {
            if !self.pin_places.maps.contains_key(&(*segment, *message)) {
                asked.entry(*segment).or_default().insert(*message);
            }
        }
        for (segment, mut sought) in asked {
            let Some(doc) = self.doc(segment.document_id()) else {
                continue;
            };
            let list = schema::root_list(doc, Root::Messages);
            let held = Count::<Messages>::of(list.len());
            sought
                .retain(|message| self.pin_places.missed.get(&(segment, *message)) != Some(&held));
            if sought.is_empty() {
                continue;
            }
            let mut found = Vec::new();
            list.for_each(|item| {
                if let ValueOrContainer::Container(Container::Map(map)) = item
                    && let place = loro::ContainerTrait::id(&map)
                    && let Some((message, _)) = identity_of(&Fields::new(map))
                    && sought.remove(&message)
                {
                    found.push(((segment, message), place));
                }
            });
            self.pin_places.maps.extend(found);
            let missed = sought.into_iter().map(|message| ((segment, message), held));
            self.pin_places.missed.extend(missed);
        }
    }

    /// The message at a located place as its list shows it, an amendment
    /// included. `None` for a segment the channel does not hold.
    pub(super) fn pin_message(
        &self,
        segment: Id<Segment>,
        message: Id<Message>,
    ) -> Option<MessageView> {
        let map = self.pin_places.maps.get(&(segment, message))?;
        let item = self
            .doc(segment.document_id())?
            .get_container(map.clone())?;
        let mut view = [read_message(
            ValueOrContainer::Container(item),
            self.channel_id,
        )?];
        if let Some(held) = self.amendments.get(&segment) {
            amending::overlay(&held.doc, &mut view, self.channel_id);
        }
        let [view] = view;
        Some(view)
    }

    /// Whether the message at a located place still shows, as the messages of
    /// its segment read it, an amendment included. `None` for a place no walk
    /// found, or a message the view cannot read.
    fn read_place(&self, segment: Id<Segment>, message: Id<Message>) -> Option<Deletion> {
        let map = self.pin_places.maps.get(&(segment, message))?;
        let item = self
            .doc(segment.document_id())?
            .get_container(map.clone())?;
        let view = read_message(ValueOrContainer::Container(item), self.channel_id)?;
        Some(match self.amendments.get(&segment) {
            Some(held) if view.deleted == Deletion::Live => {
                amending::deletion_of(&held.doc, message)
            }
            _ => view.deleted,
        })
    }
}

/// The unit tests of the places of the pins.
#[cfg(test)]
#[path = "pinning_tests.rs"]
mod tests;
