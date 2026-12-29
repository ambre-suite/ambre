//! What the page knows of the pins of a channel, and who pins
//! (`features/ambre-spec-murmure-pins.md`).

use crate::message::{MessageAt, PinShown, PinView, Pins};
use crate::ui::commands::MessageTarget;
use ambre_bus::{ChannelPlace, Role};
use ambre_core::Count;
use ambre_core::id::{Channel, Id};
use std::collections::HashMap;

/// What the menu of a message offers of its pin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pinning {
    /// The user cannot pin here, or the message takes no pin.
    Closed,
    /// The message has no pin yet.
    Pin,
    /// The message is pinned.
    Unpin,
}

/// The pins of each channel, as its last event listed them.
#[derive(Debug, Default)]
pub struct PinBoard {
    channels: HashMap<Id<Channel>, Vec<PinView>>,
}

impl PinBoard {
    /// Take the list of `channel`, newest first.
    pub fn set(&mut self, channel: Id<Channel>, pins: Vec<PinView>) {
        if pins.is_empty() {
            self.channels.remove(&channel);
        } else {
            self.channels.insert(channel, pins);
        }
    }

    /// Drop the lists of `channels`, which the user lost.
    pub fn forget(&mut self, channels: &[Id<Channel>]) {
        self.channels
            .retain(|channel, _| !channels.contains(channel));
    }

    /// The pins of `channel`, newest first.
    #[must_use]
    pub fn of(&self, channel: Id<Channel>) -> &[PinView] {
        self.channels.get(&channel).map_or(&[], Vec::as_slice)
    }

    /// How many pins `channel` holds.
    #[must_use]
    pub fn count(&self, channel: Id<Channel>) -> Count<Pins> {
        Count::<Pins>::of(self.of(channel).len())
    }

    /// What the menu of `target` offers a user who may pin or not. A reply, a
    /// notice and a deleted message take no pin.
    #[must_use]
    pub fn offered(&self, target: &MessageTarget, right: PinRight) -> Pinning {
        let live = target.writer == crate::ui::commands::Writer::Member
            && target.deleted == crate::message::Deletion::Live;
        if right == PinRight::Denied || !live || matches!(target.at, MessageAt::Thread(_)) {
            return Pinning::Closed;
        }
        let mut pins = self.of(target.channel).iter();
        if pins.any(|pin| pin.pin.message == target.message) {
            Pinning::Unpin
        } else {
            Pinning::Pin
        }
    }
}

ambre_core::define_flag! {
    /// Whether the user pins and unpins in a channel.
    pub enum PinRight {
        /// A viewer, or a user whose role is not known yet.
        Denied,
        /// An owner or an editor.
        Granted,
    }
}

impl PinRight {
    /// The right on a channel at `place`. `space` is the role of the user on
    /// its space, and `own` their role on the channel. Every member of a
    /// direct message writes in it.
    #[must_use]
    pub fn at(place: ChannelPlace, space: Option<Role>, own: Option<Role>) -> Self {
        let role = match place {
            ChannelPlace::Direct => return Self::Granted,
            ChannelPlace::Public(_) => space.or(own),
            ChannelPlace::Private(_) => own,
        };
        if role.is_some_and(Role::can_write_document) {
            Self::Granted
        } else {
            Self::Denied
        }
    }
}

/// The words of a pinned message: its text, or the names of its files.
#[must_use]
pub fn words_of(shown: &PinShown) -> String {
    match shown {
        PinShown::Loading => ambre_commands::tr!("Loading...").to_owned(),
        PinShown::Unreadable => {
            ambre_commands::tr!("This message cannot be read for now.").to_owned()
        }
        PinShown::Message(message) if message.text.trim().is_empty() => {
            let names = message.attachments.iter().map(|file| file.name.as_str());
            names.collect::<Vec<_>>().join(", ")
        }
        PinShown::Message(message) => message.text.clone(),
    }
}

/// The unit tests of the pins of the page.
#[cfg(test)]
#[path = "pins_tests.rs"]
mod tests;
