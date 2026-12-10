//! The members and watchers of an open channel, and the samples that show
//! them.

use super::*;
use crate::Sample;
use crate::message::MurmureEvent;
use ambre_bus::{MemberInfo, SyncCommand};
use ambre_core::id::{Channel, Document, Id, User};

impl<D> Runtime<D> {
    // --- Who watches a channel, and who types in it ---

    /// Send a sample of this user on the `meta` document of a channel, and on
    /// no other. Only its members hold that key (the Murmure typing and
    /// presence spec), and an ephemeral reaches no history.
    pub(super) fn send_sample(&self, meta: Id<Document>, sample: Sample) {
        self.ask(SyncCommand::SendEphemeral {
            document_id: meta,
            payload: sample.bytes(),
        });
    }

    /// Hand the view who watches a channel and who types in it.
    pub(super) fn show_watchers(&self, channel_id: Id<Channel>) {
        let Some(watchers) = self.channel_watchers.get(&channel_id) else {
            return;
        };
        let (watching, typing) = watchers.view();
        let in_threads = watchers.in_threads();
        self.emit(UiEvent::Channel {
            channel_id,
            event: MurmureEvent::Watchers {
                watching,
                typing,
                in_threads,
            },
        });
    }

    /// Sync listed the members of a document again. Returns the rows back
    /// when no channel, open or opening, has it as its `meta`. An open
    /// channel hands them to the view, and an opening one at its open.
    pub fn channel_members_changed(
        &mut self,
        document_id: Id<Document>,
        members: Vec<MemberInfo>,
    ) -> Option<Vec<MemberInfo>> {
        let opening = self.opening.iter().find_map(|(&channel_id, opening)| {
            opening
                .as_ref()
                .filter(|o| o.meta_id().document_id() == document_id)
                .map(|_| channel_id)
        });
        let Some(channel_id) = self.channel_of_meta(document_id).or(opening) else {
            return Some(members);
        };
        self.channel_members.insert(channel_id, members);
        if self.channels.contains_key(&channel_id) {
            self.show_channel_members(channel_id);
        }
        None
    }

    /// Hand the view the members of a channel, once Sync listed them.
    pub(super) fn show_channel_members(&self, channel_id: Id<Channel>) {
        if let Some(members) = self.channel_members.get(&channel_id) {
            self.emit(UiEvent::Channel {
                channel_id,
                event: MurmureEvent::Members {
                    members: members.clone(),
                },
            });
        }
    }

    /// The open channel whose `meta` is `document_id`.
    pub(crate) fn channel_of_meta(&self, document_id: Id<Document>) -> Option<Id<Channel>> {
        self.channels
            .iter()
            .find(|(_, channel)| channel.meta_id().document_id() == document_id)
            .map(|(&channel_id, _)| channel_id)
    }

    /// An ephemeral on a document. Returns `false` when it is no `meta` of an
    /// open channel. A payload that is no sample is dropped without an error
    /// (`PRESENCE-013`), and so is a sample of this user's.
    ///
    /// A member heard for the first time gets this user's watching sample at
    /// once, so a newcomer sees who watches without waiting a refresh period.
    pub fn channel_sample_heard(
        &mut self,
        document_id: Id<Document>,
        from: Id<User>,
        payload: &ambre_core::Payload<ambre_core::EphemeralBytes>,
    ) -> bool {
        let Some(channel_id) = self.channel_of_meta(document_id) else {
            return false;
        };
        let Some(sample) = Sample::read(payload) else {
            return true;
        };
        if Some(from) == self.my_user_id {
            return true;
        }
        let watchers = self.channel_watchers.entry(channel_id).or_default();
        let newcomer = watchers.is_new(from);
        if watchers.heard(from, sample) {
            self.show_watchers(channel_id);
        }
        if newcomer {
            self.send_sample(document_id, Sample::Watching);
        }
        true
    }

    /// The relay says a peer stopped watching a document. Returns `false`
    /// when it is no `meta` of an open channel.
    ///
    /// Another connection of this user leaving turns no one away: this one
    /// answers with its sample, so the other members still see it.
    pub fn channel_peer_left(&mut self, document_id: Id<Document>, user: Id<User>) -> bool {
        let Some(channel_id) = self.channel_of_meta(document_id) else {
            return false;
        };
        if Some(user) == self.my_user_id {
            self.send_sample(document_id, Sample::Watching);
        } else if self
            .channel_watchers
            .get_mut(&channel_id)
            .is_some_and(|watchers| watchers.left(user))
        {
            self.show_watchers(channel_id);
        }
        true
    }
}
