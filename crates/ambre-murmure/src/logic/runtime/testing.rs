//! What the host tests of the Logic runtime read and plant in the state.

use super::Runtime;
use super::channels::{HeldCommand, ReadCursor};
use crate::Order;
use crate::message::Murmure;
use ambre_bus::{
    DocType, Relay, Request, RestCommand, RestEvent, Role, Seq, SnapshotVerdict, SyncCommand,
};
use ambre_core::id::{Call, Channel, Document, Id, Message, Meta, Segment, Snapshot, Space, User};
use ambre_crdt::ledger::SeqLedger;
use std::cell::Cell;
use std::collections::{HashMap, HashSet};

/// What the host tests of the Logic runtime read and plant in the state.
#[cfg(feature = "testing")]
impl<D> Runtime<D> {
    /// Name the signed-in user, with none of the effects of a session that
    /// begins.
    pub fn set_user(&mut self, user_id: Id<User>) {
        self.my_user_id = Some(user_id);
    }

    /// The open channels.
    #[must_use]
    pub fn channels(&self) -> &HashMap<Id<Channel>, crate::ChannelState> {
        &self.channels
    }

    /// The open channels, to plant one or to write one.
    pub fn channels_mut(&mut self) -> &mut HashMap<Id<Channel>, crate::ChannelState> {
        &mut self.channels
    }

    /// The channels on their way to open.
    #[must_use]
    pub fn opening(&self) -> &HashMap<Id<Channel>, Option<crate::OpeningChannel>> {
        &self.opening
    }

    /// This user's read cursor on each channel document.
    #[must_use]
    pub fn read_cursors(&self) -> &HashMap<Id<Document>, ReadCursor> {
        &self.read_cursors
    }

    /// The read cursors, to plant one.
    pub fn read_cursors_mut(&mut self) -> &mut HashMap<Id<Document>, ReadCursor> {
        &mut self.read_cursors
    }

    /// The channels whose view closed while their documents stay counted.
    pub fn closed_channels(&self) -> impl Iterator<Item = Id<Channel>> + '_ {
        self.closed_channels.keys().copied()
    }

    /// The threads this client counts without holding them.
    pub fn watched_threads(&self) -> impl Iterator<Item = Id<Document>> + '_ {
        self.watched_threads.keys().copied()
    }

    /// The successor each channel's close names.
    #[must_use]
    pub fn close_successors(&self) -> &HashMap<Id<Channel>, Id<Segment>> {
        &self.close_successors
    }

    /// The commands that wait on the identity of each document.
    #[must_use]
    pub fn murmure_waiting(&self) -> &HashMap<Id<Document>, Vec<HeldCommand>> {
        &self.murmure_waiting
    }

    /// The state of the open space `space_id`.
    #[must_use]
    pub fn space(&self, space_id: Id<Space>) -> Option<&crate::SpaceState> {
        self.spaces.get(&space_id).map(|space| &space.state)
    }

    /// The open spaces.
    pub fn spaces(&self) -> impl Iterator<Item = (Id<Space>, &crate::SpaceState)> + '_ {
        self.spaces.iter().map(|(id, space)| (*id, &space.state))
    }

    /// Plant a delete of `channel_id` the relay has not answered.
    pub fn plant_delete(&mut self, channel_id: Id<Channel>, space_id: Id<Space>) {
        self.deleting.insert(channel_id, space_id);
    }

    /// The members Sync listed for `channel_id`.
    #[must_use]
    pub fn channel_members(&self, channel_id: Id<Channel>) -> Option<&[ambre_bus::MemberInfo]> {
        self.channel_members.get(&channel_id).map(Vec::as_slice)
    }

    /// Plant the members Sync listed for `channel_id`.
    pub fn plant_members(&mut self, channel_id: Id<Channel>, members: Vec<ambre_bus::MemberInfo>) {
        self.channel_members.insert(channel_id, members);
    }

    /// The direct message requests the relay has not answered.
    #[must_use]
    pub fn direct_requests(&self) -> &HashMap<Id<Channel>, crate::ChannelState> {
        &self.direct
    }

    /// Forget the whole content of `document_id`, as if it left.
    pub fn forget_unsent(&mut self, document_id: Id<Document>) {
        self.unsent.remove(&document_id);
    }

    /// The whole content of each document this client created, waiting to
    /// leave as its first update.
    #[must_use]
    pub fn unsent(&self) -> &HashMap<Id<Document>, ambre_core::Payload<ambre_core::DeltaBytes>> {
        &self.unsent
    }
}
