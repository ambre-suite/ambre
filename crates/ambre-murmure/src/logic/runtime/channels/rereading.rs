//! The read of a whole channel again from the relay, after a revoke capped one
//! of its writers (the Murmure engine spec).

use super::*;
use crate::message::MurmureCommand;
use crate::{ChannelState, OpeningChannel};
use ambre_core::id::{Channel, Document, Id};
use std::collections::HashSet;

impl<D> Runtime<D> {
    /// A revoke capped a writer below a delta `document_id` applied, so the
    /// state of its channel holds a write the log refuses (`SYNC-300`). A
    /// merge cannot take that write out. The whole channel ends, and each
    /// local copy of its documents leaves the store. The channel opens again
    /// from the relay, which replays each document under the cap. Returns
    /// `false` when no channel holds the document.
    pub fn channel_reread(&mut self, document_id: Id<Document>) -> bool {
        let Some(channel_id) = self.channel_anywhere(document_id) else {
            return false;
        };
        let copies = self.documents_anywhere(channel_id);
        let lists_pins = self.lists_pins(channel_id);
        self.end_channel(channel_id);
        for document_id in copies {
            self.store(document_id, StoreWrite::Erase);
        }
        self.open_channel(channel_id);
        if lists_pins {
            self.handle_channel_command(channel_id, MurmureCommand::ListPins);
        }
        true
    }

    /// Every document of `channel_id` this thread knows, whether the channel
    /// is open, opening or closed.
    pub(super) fn documents_anywhere(&self, channel_id: Id<Channel>) -> HashSet<Id<Document>> {
        let open = self
            .channels
            .get(&channel_id)
            .map(ChannelState::document_ids);
        let opening = self
            .opening
            .get(&channel_id)
            .and_then(Option::as_ref)
            .map(OpeningChannel::document_ids);
        let closed = self
            .closed_channels
            .get(&channel_id)
            .map(|closed| closed.documents.clone());
        [open, opening, closed]
            .into_iter()
            .flatten()
            .flatten()
            .collect()
    }
}
