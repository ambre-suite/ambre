//! The channels of a space that wait in the trash (`MURMURE-247`).
//!
//! The entry of a deleted channel carries the date of its delete, and the
//! relay says which channels it holds. Neither word hides a channel alone. A
//! space with no delete in its catalogue asks the relay nothing.

use super::*;
use crate::message::CatalogueEntry;
use ambre_bus::{Authored, Instant, Role, SyncCommand};
use ambre_core::id::{Channel, Document, Id, Meta, Space};
use ambre_core::{Ms, TimeSpan};
use std::collections::HashSet;

/// How long the delete of a live channel is left alone in its catalogue. It
/// may belong to a request on its way (`ambre-spec-budgets.md` section 8).
const HEAL_DELAY: TimeSpan<Ms> = TimeSpan::<Ms>::new(24 * 3_600_000);

/// How long an entry outlives its delete. The relay erases no channel sooner,
/// unless an owner asks for it.
const UNLIST_DELAY: TimeSpan<Ms> = ambre_core::trash::TRASH_DELAY.to_floor::<Ms>();

/// A delete the catalogue holds: the channel, and its date.
type Deleted = (Id<Channel>, Instant<Authored>);

/// The deletes of one catalogue, and what the relay last said of them.
#[derive(Default)]
pub(crate) struct TrashWatch {
    /// The deletes the catalogue held when this client last asked the relay.
    asked: Vec<Deleted>,
    /// The channels the relay holds as public, then those in the trash, as it
    /// last answered.
    live: HashSet<Id<Channel>>,
    trashed: HashSet<Id<Channel>>,
    /// Whether the next presence of the view asks once more. The first answer
    /// may precede the delete itself, or the clock of the view.
    again: bool,
    /// The clock of the view, as its last presence gave it.
    now: Option<Instant<Authored>>,
}

/// What an admin's client writes for a deleted channel.
#[derive(Debug, PartialEq, Eq)]
enum Settling {
    /// The channel is live: its entry drops the delete.
    Heal,
    /// The relay holds the channel no more: the entry goes.
    Unlist,
}

impl TrashWatch {
    /// Whether the view shows `entry`.
    fn shows(&self, entry: &CatalogueEntry) -> bool {
        entry.deleted_at.is_none() || self.live.contains(&entry.channel_id)
    }

    /// What to write for each delete asked about, once it is old enough.
    fn settling(&self) -> Vec<(Id<Channel>, Settling)> {
        let Some(now) = self.now else {
            return Vec::new();
        };
        let settle = |&(channel, at): &Deleted| {
            let age = now.since(at);
            if self.live.contains(&channel) {
                (age > HEAL_DELAY).then_some((channel, Settling::Heal))
            } else {
                (!self.trashed.contains(&channel) && age > UNLIST_DELAY)
                    .then_some((channel, Settling::Unlist))
            }
        };
        self.asked.iter().filter_map(settle).collect()
    }
}

/// The deletes `space` holds in its catalogue.
fn deletes_of(space: &OpenSpace) -> Vec<Deleted> {
    let entries = space.state.catalogue();
    entries
        .iter()
        .filter_map(|entry| Some((entry.channel_id, entry.deleted_at?)))
        .collect()
}

impl OpenSpace {
    /// The catalogue as the view shows it, without the channels in the trash
    /// (`MURMURE-247`).
    pub(super) fn shown(&self) -> Vec<CatalogueEntry> {
        let mut entries = self.state.catalogue();
        entries.retain(|entry| self.trash.shows(entry));
        entries
    }
}

impl<D> Runtime<D> {
    /// Asks the relay about the deletes of a catalogue, when they are not
    /// those it answered for. A catalogue with none asks nothing.
    pub(super) fn watch_deletes(&mut self, space_id: Id<Space>) {
        let Some(space) = self.spaces.get_mut(&space_id) else {
            return;
        };
        let deletes = deletes_of(space);
        if deletes == space.trash.asked {
            return;
        }
        space.trash.again = !deletes.is_empty();
        let ask = space.trash.again;
        space.trash.asked = deletes;
        if ask {
            self.ask(SyncCommand::ListSpaceChannels { space_id });
        }
    }

    /// Asks the relay again about each delete of a catalogue, whatever it
    /// said before.
    pub(super) fn review_deletes(&mut self, space_id: Id<Space>) {
        if let Some(space) = self.spaces.get_mut(&space_id) {
            space.trash.asked.clear();
        }
        self.watch_deletes(space_id);
    }

    /// The view told the time: it dates the deletes, and one more ask follows
    /// the first.
    pub(super) fn date_deletes(&mut self, space_id: Id<Space>, now: Instant<Authored>) {
        let Some(space) = self.spaces.get_mut(&space_id) else {
            return;
        };
        space.trash.now = Some(now);
        if std::mem::take(&mut space.trash.again) {
            self.ask(SyncCommand::ListSpaceChannels { space_id });
        }
    }

    /// The channels of the space the relay holds as public, live then in the
    /// trash. The view shows the catalogue again. An admin's client also
    /// settles each old delete (`MURMURE-963`, `MURMURE-964`). An entry with no
    /// delete stays, whatever the relay says of it (`MURMURE-892`).
    pub fn space_channels(
        &mut self,
        space_id: Id<Space>,
        channels: &[Id<Channel>],
        trashed: &[Id<Channel>],
    ) {
        let Some(space) = self.spaces.get_mut(&space_id) else {
            return;
        };
        if space.trash.asked.is_empty() {
            return;
        }
        space.trash.live = channels.iter().copied().collect();
        space.trash.trashed = trashed.iter().copied().collect();
        let mut written = Vec::new();
        if space.role != Role::Viewer {
            for (channel_id, settling) in space.trash.settling() {
                let delta = match settling {
                    Settling::Heal => space.state.clear_deleted(channel_id),
                    Settling::Unlist => space.state.unlist_channel(channel_id),
                };
                written.push((channel_id, delta));
            }
        }
        for (channel_id, delta) in written {
            self.send_catalogue(space_id, channel_id, delta);
        }
        self.show_catalogue(space_id);
    }

    /// Sends what a write of the entry of `channel_id` gave.
    fn send_catalogue(
        &mut self,
        space_id: Id<Space>,
        channel_id: Id<Channel>,
        delta: Result<Option<ambre_core::Payload<ambre_core::DeltaBytes>>, crate::MurmureError>,
    ) {
        match delta {
            Ok(Some(payload)) => self.ask(SyncCommand::SendUpdate {
                document_id: space_id.document_id(),
                payload,
                summary: None,
            }),
            Ok(None) => {}
            Err(error) => tracing::warn!("Logic: the entry of {channel_id} stays: {error}"),
        }
    }

    /// Writes the delete of a channel at `now` in its entry, before the relay
    /// is asked and again once it answered. Another owner can have cleared it
    /// meanwhile (`MURMURE-965`).
    pub(super) fn mark_channel_deleted(
        &mut self,
        space_id: Id<Space>,
        channel_id: Id<Channel>,
        now: Instant<Authored>,
    ) {
        let Some(space) = self.spaces.get_mut(&space_id) else {
            return;
        };
        let delta = space.state.mark_deleted(channel_id, now);
        // This client learns the answer of its own delete: it asks for no
        // listing.
        space.trash.asked = deletes_of(space);
        self.send_catalogue(space_id, channel_id, delta);
    }

    /// The relay put a channel of the space in the trash for this client.
    pub(super) fn note_trashed(&mut self, space_id: Id<Space>, channel_id: Id<Channel>) {
        if let Some(space) = self.spaces.get_mut(&space_id) {
            space.trash.live.remove(&channel_id);
            space.trash.trashed.insert(channel_id);
        }
    }

    /// The relay refused a delete: the entry drops the date written before
    /// the request.
    pub(super) fn unmark_channel_deleted(&mut self, space_id: Id<Space>, channel_id: Id<Channel>) {
        let Some(space) = self.spaces.get_mut(&space_id) else {
            return;
        };
        let delta = space.state.clear_deleted(channel_id);
        space.trash.asked = deletes_of(space);
        self.send_catalogue(space_id, channel_id, delta);
    }

    /// The relay put `document_id` in the trash (`SYNC-387`). A channel or a
    /// space held here closes, as after a removal (`MURMURE-966`). Its other members keep their
    /// place, so a leave asked meanwhile ends with nothing done.
    pub fn document_trashed(&mut self, document_id: Id<Document>) {
        let meta = Id::<Meta>::from_document(document_id);
        if let Some(channel_id) = self.channel_held_by(meta) {
            self.leaving.remove(&channel_id);
            self.channel_revoked(document_id);
        }
        self.space_revoked(document_id);
    }

    /// An owner restored a document. When it is a channel or a space, only a
    /// listing says so, for this client dropped it. Each catalogue with a
    /// delete asks about it again.
    pub fn document_restored(&mut self) {
        self.ask(SyncCommand::ListMemberChannels);
        let spaces: Vec<Id<Space>> = self.spaces.keys().copied().collect();
        for space_id in spaces {
            self.review_deletes(space_id);
        }
    }
}
