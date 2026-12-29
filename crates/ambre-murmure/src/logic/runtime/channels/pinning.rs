//! The pins of a channel: a pin, an unpin, and the read of each pinned message
//! (`features/ambre-spec-murmure-pins.md`).

use super::*;
use crate::message::{MurmureEvent, PinAnswer};
use crate::{ChannelState, MurmureError, PinStep};
use ambre_bus::{Authored, Instant, SyncCommand};
use ambre_core::id::{Channel, Document, Id, Message, Segment};
use ambre_core::{DeltaBytes, Payload};

impl<D> Runtime<D> {
    /// Pin `message` for the channel, and tell the view what came of it.
    pub(super) fn pin_message(
        &mut self,
        channel_id: Id<Channel>,
        segment: Id<Segment>,
        message: Id<Message>,
        now: Instant<Authored>,
    ) {
        let Some(channel) = self.channels.get_mut(&channel_id) else {
            return;
        };
        let answer = match channel.pin(segment, message, now) {
            Ok(delta) => {
                self.send_pins(channel_id, delta);
                PinAnswer::Pinned
            }
            Err(MurmureError::PinsFull(_)) => PinAnswer::Full,
            Err(error) => {
                tracing::warn!("Logic: a pin was refused: {error}");
                PinAnswer::Refused
            }
        };
        self.emit(UiEvent::Channel {
            channel_id,
            event: MurmureEvent::PinAnswered { message, answer },
        });
    }

    /// Take the pin of `message` away.
    pub(super) fn unpin_message(&mut self, channel_id: Id<Channel>, message: Id<Message>) {
        let Some(channel) = self.channels.get_mut(&channel_id) else {
            return;
        };
        match channel.unpin(message) {
            Ok(delta) => self.send_pins(channel_id, delta),
            Err(error) => tracing::warn!("Logic: an unpin was refused: {error}"),
        }
    }

    /// Send what a pin or an unpin wrote on `meta`, and show the pins.
    fn send_pins(&mut self, channel_id: Id<Channel>, delta: Option<Payload<DeltaBytes>>) {
        let Some(meta) = self.channels.get(&channel_id).map(ChannelState::meta_id) else {
            return;
        };
        if let Some(payload) = delta {
            self.ask(SyncCommand::SendUpdate {
                document_id: meta.document_id(),
                payload,
                summary: None,
            });
        }
        self.tell_pins(channel_id);
    }

    /// The user opened the list of pins of the channel.
    pub(super) fn list_pins(&mut self, channel_id: Id<Channel>) {
        if let Some(channel) = self.channels.get_mut(&channel_id) {
            channel.list_pins();
        }
        self.tell_pins(channel_id);
    }

    /// Hand the view the pins when they changed. Then open the next segment
    /// the list waits on, if any (`MURMURE-345`).
    pub(super) fn tell_pins(&mut self, channel_id: Id<Channel>) {
        let Some(channel) = self.channels.get_mut(&channel_id) else {
            return;
        };
        let news = channel.pins_news();
        let meta = channel.meta_id();
        let step = channel.pin_step();
        if let Some(pins) = news {
            self.emit(UiEvent::Channel {
                channel_id,
                event: MurmureEvent::Pins { pins },
            });
        }
        if let PinStep::Open(document_id) = step {
            self.ask(open_in_channel(meta, document_id));
        }
    }

    /// The channel leaves memory, and the view its pins with it. A pin may go
    /// before the next opening, which tells the pins again.
    pub(super) fn forget_pins(&self, channel: &ChannelState) {
        if channel.told_pins() {
            self.emit(UiEvent::Channel {
                channel_id: channel.channel_id(),
                event: MurmureEvent::Pins { pins: Vec::new() },
            });
        }
    }

    /// Whether the user has the list of pins of `channel_id` open.
    pub(super) fn lists_pins(&self, channel_id: Id<Channel>) -> bool {
        let channel = self.channels.get(&channel_id);
        channel.is_some_and(ChannelState::lists_pins)
    }

    /// A document the list of pins opened has all its bytes: read it, close it
    /// and go on.
    pub(super) fn pin_read_ready(&mut self, channel_id: Id<Channel>, document_id: Id<Document>) {
        let Some(channel) = self.channels.get_mut(&channel_id) else {
            return;
        };
        let next = channel.pin_ready(document_id).unwrap_or_else(|error| {
            tracing::warn!("Logic: {document_id} shows no pin: {error}");
            None
        });
        self.end_pin_read(channel_id, document_id, next);
    }

    /// A document the list of pins opened could not open. Its pins say so, and
    /// the next opening of the list asks for it again.
    pub(super) fn pin_read_failed(&mut self, channel_id: Id<Channel>, document_id: Id<Document>) {
        if let Some(channel) = self.channels.get_mut(&channel_id) {
            channel.pin_failed(document_id);
        }
        self.end_pin_read(channel_id, document_id, None);
    }

    /// Close `document_id`, then open what waited on its end: the document the
    /// view asked for meanwhile, and `next` or the next segment of a pin.
    fn end_pin_read(
        &mut self,
        channel_id: Id<Channel>,
        document_id: Id<Document>,
        next: Option<Id<Document>>,
    ) {
        self.forget_murmure_session(document_id);
        self.ask(SyncCommand::CloseDocument { document_id });
        let Some(channel) = self.channels.get(&channel_id) else {
            return;
        };
        let meta = channel.meta_id();
        if channel.is_pending(document_id) {
            self.ask(open_in_channel(meta, document_id));
        }
        match next {
            Some(next) => self.ask(open_in_channel(meta, next)),
            None => self.tell_pins(channel_id),
        }
        // A removal may have waited on the read.
        self.advance_sweep(channel_id);
    }

    /// Open `document_id` for the view. The list of pins may read it at the
    /// same moment: the view then waits for the end of that read, which opens
    /// it again.
    pub(crate) fn open_shown(&self, channel_id: Id<Channel>, document_id: Id<Document>) {
        let Some(channel) = self.channels.get(&channel_id) else {
            return;
        };
        if !channel.is_pin_read(document_id) {
            self.ask(open_in_channel(channel.meta_id(), document_id));
        }
    }
}
