//! The topic and the category of a channel (the Murmure channels spec). A public
//! channel holds both in the catalogue of its space. A private one holds them
//! in its `meta`, so only its members read them.

use super::*;

use ambre_bus::{Role, SyncCommand};
use ambre_core::id::{Channel, Id, Space};

use crate::ChannelType;
use crate::message::{ChannelPlacing, MurmureEvent};

impl<D> Runtime<D> {
    /// Give the listed channel `channel_id` its topic and its category, in the
    /// catalogue (`MURMURE-968`). A viewer of the space changes neither.
    pub(super) fn place_public(
        &mut self,
        space_id: Id<Space>,
        channel_id: Id<Channel>,
        placing: &ChannelPlacing,
    ) {
        let Some(space) = self.spaces.get_mut(&space_id) else {
            return;
        };
        let written = if space.role == Role::Viewer {
            Err("a viewer places no channel".to_owned())
        } else {
            match space.state.place_channel(channel_id, placing) {
                Ok(Some(delta)) => Ok(delta),
                Ok(None) => Err("the catalogue lists no such channel".to_owned()),
                Err(error) => Err(error.to_string()),
            }
        };
        match written {
            Ok(delta) => {
                self.ask(SyncCommand::SendUpdate {
                    document_id: space_id.document_id(),
                    payload: delta,
                    summary: None,
                });
                self.show_catalogue(space_id);
            }
            Err(cause) => self.placing_refused(channel_id, &cause),
        }
    }

    /// Give the open private channel `channel_id` its topic and its category,
    /// in its `meta` (`MURMURE-967`). The category is sealed beside the name
    /// too, so the sidebar places the channel before it opens.
    pub(super) fn place_private(&mut self, channel_id: Id<Channel>, placing: &ChannelPlacing) {
        let Some(channel) = self.channels.get_mut(&channel_id) else {
            return;
        };
        let delta = match channel.place_private(placing) {
            Ok(delta) => delta,
            Err(error) => return self.placing_refused(channel_id, &error),
        };
        let (meta, name) = (channel.meta_id(), channel.name());
        let placing = channel.placing();
        self.ask(SyncCommand::SendUpdate {
            document_id: meta.document_id(),
            payload: delta,
            summary: None,
        });
        self.note_sealed(channel_id, &name, placing.category);
        self.ask(SyncCommand::NameChannel {
            meta,
            name,
            category: placing.category,
        });
        self.emit(UiEvent::Channel {
            channel_id,
            event: MurmureEvent::Placed { placing },
        });
    }

    fn placing_refused(&mut self, channel_id: Id<Channel>, cause: &dyn std::fmt::Display) {
        tracing::warn!("Logic: topic and category of {channel_id} refused: {cause}");
        self.emit(UiEvent::ApiError {
            id: None,
            request: ambre_bus::ApiRequest::PlaceChannel,
            failure: ambre_bus::ApiFailure::Local(ambre_core::LocalFailure::PlacingRefused),
        });
    }

    /// Tell the view the topic and the category of an open private channel.
    pub(super) fn show_placing(&mut self, channel_id: Id<Channel>, state: &crate::ChannelState) {
        if state.channel_type() == Some(ChannelType::Private) {
            self.emit(UiEvent::Channel {
                channel_id,
                event: MurmureEvent::Placed {
                    placing: state.placing(),
                },
            });
        }
    }
}
