//! The commands of a space and the channels it lists (the Murmure spaces and
//! channels specs). A channel is created, joined, deleted, left or revoked
//! here.

use super::removals::{Leaving, Removal};
use super::*;
use crate::message::{MurmureEvent, PrivateChannelDraft, SpaceCommand, SpaceEvent};
use crate::{ChannelState, ChannelType, Listing};
use ambre_bus::{ApiFailure, SealedChannelKey};
use ambre_bus::{Role, SyncCommand};
use ambre_core::id::{Channel, Document, Id, Meta, Space};

impl<D> Runtime<D> {
    /// Run one command on an open space (`BUS-027`).
    pub fn handle_space_command(&mut self, space_id: Id<Space>, command: SpaceCommand) {
        // The view shows the channels of a space before its document is here,
        // after a reload. The command waits for the open (`MURMURE-951`).
        if let Some(opening) = self.space_opening.get_mut(&space_id) {
            return opening.commands.push(command);
        }
        let Some(space) = self.spaces.get(&space_id) else {
            tracing::warn!("Logic: command for space {space_id}, which is not open; dropped");
            return;
        };
        // A write before the document may be written waits: under any other
        // PeerID it would never travel (`AUTHOR-026`, `AUTHOR-029`). Creating
        // a public channel and deleting one write the catalogue on the relay's
        // answer, so they wait too. A refused write would leave the relay
        // holding a channel no catalogue lists. A viewer's write is refused
        // at once, below, and waits on nothing.
        let document_id = space_id.document_id();
        let writes = matches!(
            command,
            SpaceCommand::AddCategory { .. }
                | SpaceCommand::CreatePublicChannel { .. }
                | SpaceCommand::PlaceChannel { .. }
                | SpaceCommand::DeleteChannel { .. }
        );
        if writes
            && space.role != Role::Viewer
            && !self.murmure_writable(document_id, space.state.identified())
        {
            return self.wait_for_session(document_id, HeldCommand::Space(space_id, command));
        }
        let Some(space) = self.spaces.get_mut(&space_id) else {
            return;
        };
        let admin = space.role != Role::Viewer;
        match command {
            SpaceCommand::AddCategory {
                category_id,
                name,
                position,
            } => {
                // A viewer changes no catalogue. The relay refuses the write
                // too: this check only spares the round trip.
                if !admin {
                    tracing::warn!("Logic: a viewer adds no category to space {space_id}");
                    return;
                }
                match space.state.put_category(category_id, &name, position) {
                    Ok(delta) => {
                        self.ask(SyncCommand::SendUpdate {
                            document_id: space_id.document_id(),
                            payload: delta,
                            summary: None,
                        });
                        self.show_catalogue(space_id);
                    }
                    Err(error) => tracing::warn!("Logic: category refused: {error}"),
                }
            }
            SpaceCommand::PlaceChannel {
                channel_id,
                placing,
            } => self.place_public(space_id, channel_id, &placing),
            SpaceCommand::CreatePublicChannel { draft, now } => {
                let channel_id = draft.channel_id;
                if !admin {
                    return self.channel_failed(
                        space_id,
                        channel_id,
                        &"a viewer of the space creates no channel",
                    );
                }
                let channel = match ChannelState::create(
                    channel_id,
                    ChannelType::Public,
                    Some(&draft.name),
                    now,
                ) {
                    Ok(channel) => channel,
                    Err(error) => {
                        return self.channel_failed(space_id, channel_id, &error);
                    }
                };
                self.create_channel(space_id, channel, NewChannel::Public(draft));
            }
            SpaceCommand::CreatePrivateChannel { draft, now } => {
                // Any member of the space may: the channel is listed nowhere.
                let PrivateChannelDraft { channel_id, name } = draft;
                match ChannelState::create(channel_id, ChannelType::Private, Some(&name), now) {
                    Ok(channel) => {
                        self.create_channel(space_id, channel, NewChannel::Private(name));
                    }
                    Err(error) => self.channel_failed(space_id, channel_id, &error),
                }
            }
            SpaceCommand::JoinChannel { channel_id } => {
                // The key the catalogue holds, sealed: the Sync worker opens
                // it. The join writes no catalogue.
                match space.state.sealed_key(channel_id) {
                    Ok(key) => {
                        self.joining.insert(channel_id, space_id);
                        self.ask(SyncCommand::JoinChannel {
                            channel_id,
                            space_id,
                            key,
                        });
                    }
                    Err(error) => self.channel_failed(space_id, channel_id, &error),
                }
            }
            SpaceCommand::DeleteChannel { channel_id, now } => {
                let listed = space.state.sealed_key(channel_id).is_ok();
                if listed && space.role != Role::Owner {
                    let cause = "only an owner of the space deletes a public channel";
                    return self.channel_failed(space_id, channel_id, &cause);
                }
                let catalogued = space.state.catalogued_name(channel_id);
                // Only the relay knows who owns a private channel. The view
                // sees no change before its answer.
                self.deleting.insert(channel_id, (space_id, now));
                self.mark_channel_deleted(space_id, channel_id, now);
                self.ask(SyncCommand::DeleteChannel {
                    channel_id,
                    catalogued,
                });
            }
            SpaceCommand::LeaveChannel { channel_id } => {
                // As with a delete, nothing changes before the relay answers.
                // The leave names the documents of the sealed `meta`, so a
                // closed channel opens first (`SYNC-320`).
                self.leaving.insert(channel_id, Leaving::Channel(space_id));
                self.remove_from_channel(channel_id, Removal::Leave);
            }
            SpaceCommand::RefreshPresence { now } => {
                let expired = space.roster.tick(now);
                self.date_deletes(space_id, now);
                self.send_presence(space_id);
                if expired {
                    self.show_members(space_id);
                }
            }
        }
    }

    // --- The members of a space, and their presence ---

    /// The document of a space is live (the Murmure members spec). Show this
    /// user online to the other members. The member rows come from Sync,
    /// which reads them once its subscription holds (`SYNC-150`).
    pub(super) fn space_live(&mut self, space_id: Id<Space>) {
        self.send_presence(space_id);
        self.review_deletes(space_id);
    }

    /// Ask the relay for a new channel, and hold it until the relay answers.
    /// A public channel comes with its catalogue entry. A private one comes
    /// with its name, sealed beside meta so it shows before the channel opens.
    fn create_channel(&mut self, space_id: Id<Space>, channel: ChannelState, kind: NewChannel) {
        let channel_id = channel.channel_id();
        let (listing, name) = match kind {
            NewChannel::Public(draft) => (Some(draft), None),
            NewChannel::Private(name) => (None, Some(name)),
        };
        self.ask(SyncCommand::CreateChannel {
            channel_id,
            space_id,
            meta: channel.meta_id(),
            segment: channel.active_id(),
            visibility: if listing.is_some() {
                ambre_core::Visibility::Public
            } else {
                ambre_core::Visibility::Private
            },
            name,
        });
        self.creating.insert(
            channel_id,
            Creating {
                space_id,
                channel,
                listing,
            },
        );
    }

    /// The open space whose catalogue lists `channel_id`, and the sealed
    /// channel key its entry holds. Each open of the channel hands the key
    /// to the Sync worker, which trusts it (`SYNC-299`). Only the home space
    /// of the channel counts (`MURMURE-879`).
    pub(crate) fn listing(&self, channel_id: Id<Channel>) -> Option<(Id<Space>, SealedChannelKey)> {
        let home = self.home_space(channel_id)?;
        let key = self.spaces.get(&home)?.state.sealed_key(channel_id).ok()?;
        Some((home, key))
    }

    /// The one space whose catalogue may list `channel_id` (`MURMURE-879`).
    ///
    /// Any editor of any space can write an entry for any channel, so an
    /// entry alone proves nothing. The home is the space the relay lists the
    /// channel as public in, or the space this session created or joined it
    /// from. A channel whose `meta` reads other than public has none, and
    /// nor has a channel no listing placed yet: its open waits for one.
    pub(crate) fn home_space(&self, channel_id: Id<Channel>) -> Option<Id<Space>> {
        let public = self
            .channels
            .get(&channel_id)
            .is_none_or(|channel| channel.channel_type() == Some(ChannelType::Public));
        if !public {
            return None;
        }
        match self.listed_channels.place(channel_id) {
            Some(ambre_bus::ChannelPlace::Public(space)) => Some(space),
            Some(ambre_bus::ChannelPlace::Private(_) | ambre_bus::ChannelPlace::Direct) => None,
            None => self.homes.get(&channel_id).copied(),
        }
    }

    /// The relay holds the new channel. List a public one in the catalogue
    /// with its sealed key, and send the first content of its two documents.
    /// A private one writes no catalogue.
    pub fn channel_created(&mut self, channel_id: Id<Channel>, key: Option<SealedChannelKey>) {
        let Some(Creating {
            space_id,
            channel,
            listing,
        }) = self.creating.remove(&channel_id)
        else {
            return;
        };
        let Some(space) = self.spaces.get_mut(&space_id) else {
            return;
        };
        if let Some(draft) = listing {
            self.homes.insert(channel_id, space_id);
            let Some(key) = key else {
                return self.channel_failed(
                    space_id,
                    channel_id,
                    &"the relay answered no sealed key",
                );
            };
            let listing = Listing {
                topic: draft.topic.as_ref(),
                category: draft.category,
                position: draft.position,
                key,
            };
            let delta = match space.state.list_channel(&channel, &listing) {
                Ok(delta) => delta,
                Err(error) => return self.channel_failed(space_id, channel_id, &error),
            };
            self.ask(SyncCommand::SendUpdate {
                document_id: space_id.document_id(),
                payload: delta,
                summary: None,
            });
        }
        // The creator knows the name. The listing asked on this answer can
        // leave before the key of `meta` is kept, and then opens no name.
        self.emit(UiEvent::Channel {
            channel_id,
            event: MurmureEvent::Named {
                name: channel.name(),
            },
        });
        // The view places no channel whose topic and category it never read.
        self.show_placing(channel_id, &channel);
        self.hold_created(channel);
        self.emit(UiEvent::Space {
            space_id,
            event: SpaceEvent::ChannelCreated { channel_id },
        });
        self.show_catalogue(space_id);
    }

    /// The relay made this user a member of the channel: open it.
    pub fn channel_joined(&mut self, channel_id: Id<Channel>) {
        let Some(space_id) = self.joining.remove(&channel_id) else {
            return;
        };
        self.homes.insert(channel_id, space_id);
        self.emit(UiEvent::Space {
            space_id,
            event: SpaceEvent::Joined { channel_id },
        });
        self.open_channel(channel_id);
    }

    /// The relay put the channel in the trash: drop it, open or opening. The
    /// session of each document ends, so the Sync worker forgets their keys. A
    /// public one leaves the catalogue the view shows.
    pub fn channel_deleted(&mut self, channel_id: Id<Channel>) {
        let Some((space_id, now)) = self.deleting.remove(&channel_id) else {
            return;
        };
        let meta = self.meta_held(channel_id);
        self.drop_channel(channel_id);
        self.mark_channel_deleted(space_id, channel_id, now);
        self.note_trashed(space_id, channel_id);
        self.emit(UiEvent::Space {
            space_id,
            event: SpaceEvent::ChannelDeleted { channel_id, meta },
        });
        self.show_catalogue(space_id);
    }

    /// The relay removed this user from the channel: drop it as a delete
    /// does. The catalogue keeps a public one, for the next member to join.
    pub fn channel_left(&mut self, channel_id: Id<Channel>) {
        let Some(leaving) = self.leaving.remove(&channel_id) else {
            return;
        };
        self.drop_channel(channel_id);
        self.emit(match leaving {
            Leaving::Channel(space_id) => UiEvent::Space {
                space_id,
                event: SpaceEvent::ChannelLeft { channel_id },
            },
            Leaving::Direct(_) => UiEvent::Channel {
                channel_id,
                event: crate::message::MurmureEvent::Left,
            },
        });
    }

    /// The relay removed this user from `document_id`. Is it a space held
    /// here? Then the user left it, or an owner removed them. The space
    /// closes, and the view learns it (the Murmure spaces spec).
    pub fn space_revoked(&mut self, document_id: Id<Document>) {
        self.lose_space(document_id, SpaceEvent::Left);
    }

    /// Close the space `document_id` holds, if any, and tell the view `why`.
    pub(super) fn lose_space(&mut self, document_id: Id<Document>, why: SpaceEvent) {
        let space_id = Id::<Space>::from_document(document_id);
        if !self.spaces.contains_key(&space_id) && !self.space_opening.contains_key(&space_id) {
            return;
        }
        self.close_space(space_id);
        self.emit(UiEvent::Space {
            space_id,
            event: why,
        });
    }

    /// The relay removed this user from `document_id` (`SRV-187`,
    /// `SRV-188`). Is it the `meta` of a channel held here? Then the user
    /// left it from another client, or its owner deleted it. A leave or a
    /// delete asked here ends on the notice, so an answer lost after it keeps
    /// nothing.
    pub fn channel_revoked(&mut self, document_id: Id<Document>) {
        self.lose_channel(document_id, crate::message::MurmureEvent::Left);
    }

    /// Drop the channel whose `meta` is `document_id`, if any, and tell the
    /// view `why`.
    pub(super) fn lose_channel(
        &mut self,
        document_id: Id<Document>,
        why: crate::message::MurmureEvent,
    ) {
        let meta = Id::<Meta>::from_document(document_id);
        let Some(channel_id) = self.channel_held_by(meta) else {
            return;
        };
        if self.leaving.contains_key(&channel_id) {
            return self.channel_left(channel_id);
        }
        if self.deleting.contains_key(&channel_id) {
            return self.channel_deleted(channel_id);
        }
        self.drop_channel(channel_id);
        self.emit(UiEvent::Channel {
            channel_id,
            event: why,
        });
    }

    /// The `meta` of a channel held here, open, opening or closed.
    fn meta_held(&self, channel_id: Id<Channel>) -> Option<Id<Meta>> {
        let open = self.channels.get(&channel_id).map(|c| c.meta_id());
        let opening = || {
            let opening = self.opening.get(&channel_id)?.as_ref()?;
            Some(opening.meta_id())
        };
        let closed = || {
            self.closed_channels
                .get(&channel_id)
                .map(|closed| closed.meta())
        };
        open.or_else(opening).or_else(closed)
    }

    /// The channel held here whose `meta` is `meta`, open, opening or closed.
    pub(super) fn channel_held_by(&self, meta: Id<Meta>) -> Option<Id<Channel>> {
        let open = self
            .channels
            .iter()
            .find(|(_, c)| c.meta_id() == meta)
            .map(|(id, _)| *id);
        let opening = || {
            self.opening
                .iter()
                .find(|(_, o)| o.as_ref().is_some_and(|o| o.meta_id() == meta))
                .map(|(id, _)| *id)
        };
        let closed = || {
            self.closed_channels
                .iter()
                .find(|(_, c)| c.holds(meta.document_id()))
                .map(|(id, _)| *id)
        };
        open.or_else(opening).or_else(closed)
    }

    /// Drop a channel, open, opening or closed, with its read cursors. The
    /// session or light subscription of each document ends, so the Sync
    /// worker forgets their keys.
    fn drop_channel(&mut self, channel_id: Id<Channel>) {
        let cursored = match (
            self.channels.get(&channel_id),
            self.closed_channels.get(&channel_id),
        ) {
            (Some(channel), _) => channels::cursored_documents(channel),
            (None, Some(closed)) => closed.cursored(),
            (None, None) => Vec::new(),
        };
        for document_id in cursored {
            self.read_cursors.remove(&document_id);
        }
        self.listed_channels.forget(channel_id);
        self.end_channel(channel_id);
    }

    /// A creation, a join, a delete or a leave failed on the relay, which
    /// changed nothing. A channel the user asked to delete or to leave stays
    /// as it was.
    pub fn channel_request_failed(&mut self, channel_id: Id<Channel>, failure: ApiFailure) {
        if self.direct.remove(&channel_id).is_some() {
            return self.direct_refused(channel_id, &failure);
        }
        // A refusal changed nothing. With no answer the relay may have deleted
        // the channel, so its entry keeps the date (`MURMURE-965`).
        if let Some((space_id, _)) = self.deleting.get(&channel_id).copied()
            && matches!(failure, ApiFailure::Relay { .. })
        {
            self.unmark_channel_deleted(space_id, channel_id);
        }
        let left = match self.leaving.remove(&channel_id) {
            Some(Leaving::Direct(line)) => return self.leave_failed(channel_id, line, &failure),
            Some(Leaving::Channel(space_id)) => Some(space_id),
            None => None,
        };
        let space_id = match (
            self.creating.remove(&channel_id),
            self.joining.remove(&channel_id),
            self.deleting.remove(&channel_id).map(|(space, _)| space),
            left,
        ) {
            (Some(creating), ..) => creating.space_id,
            (None, Some(space_id), ..)
            | (None, None, Some(space_id), _)
            | (None, None, None, Some(space_id)) => space_id,
            (None, None, None, None) => return,
        };
        self.channel_failed(space_id, channel_id, &failure);
    }
}
