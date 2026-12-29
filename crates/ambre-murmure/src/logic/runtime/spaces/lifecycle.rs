//! The open, the close and the remote apply of a space, and its channel creation.

use super::super::*;
use crate::MurmureError;
use crate::logic::delta::{Kept, Signer};
use crate::message::{PublicChannelDraft, SpaceEvent};
use crate::{ChannelState, Roster, SpaceState};
use ambre_bus::{Authored, Instant, MemberInfo, SealedChannelKey, SignedDelta};
use ambre_bus::{DocType, Relay, Role, Seq, SyncCommand};
use ambre_core::id::{Channel, Document, Id, Space, User};
use ambre_core::{Name, Validated};

/// An open space, the role the relay gave this user on its document, and
/// its members with their presence.
pub(crate) struct OpenSpace {
    pub(in crate::logic::runtime) state: SpaceState,
    pub(in crate::logic::runtime) role: Role,
    pub(super) roster: Roster,
    /// The deleted channels of its catalogue, as the relay sees them.
    pub(super) trash: super::trash::TrashWatch,
    /// The role of each member, as Sync's last listing gave them: the last
    /// owner hands the role on before leaving (the Murmure spaces spec).
    pub(super) roles: Vec<(Id<User>, Role)>,
}

/// A space on its way to open, with what arrived before its document was
/// ready.
#[derive(Default)]
pub(crate) struct Opening {
    /// The payloads, in arrival order. A signed delta keeps its signer, so
    /// the open checks its PeerID (`AUTHOR-037`).
    pub(in crate::logic::runtime) payloads: Vec<Kept>,
    /// The last member rows Sync handed on, applied once the space is open.
    pub(super) members: Option<Vec<MemberInfo>>,
    /// What the view asked of the space meanwhile, in order. It runs once the
    /// space is open (`MURMURE-951`).
    pub(super) commands: Vec<crate::message::SpaceCommand>,
}

/// What a new channel comes with: a public one its catalogue entry, a
/// private one its name.
pub(super) enum NewChannel {
    Public(PublicChannelDraft),
    Private(Validated<Name>),
}

/// A channel the relay is creating, until it answers.
pub(crate) struct Creating {
    pub(super) space_id: Id<Space>,
    pub(super) channel: ChannelState,
    /// What the catalogue will list, for a public channel. `None` for a
    /// private one, which no catalogue lists.
    pub(super) listing: Option<PublicChannelDraft>,
}

impl<D> Runtime<D> {
    /// Create a space: one new document, whose creator the relay makes its
    /// owner on the first upload. It is written again under its PeerID once
    /// its identity lands, and its whole content leaves once the Sync worker
    /// holds the document.
    pub fn create_space(
        &mut self,
        space_id: Id<Space>,
        name: &Validated<Name>,
        mark: &ambre_bus::SpaceMark,
        now: Instant<Authored>,
    ) {
        if self.spaces.contains_key(&space_id) || self.space_opening.contains_key(&space_id) {
            return;
        }
        let state = match SpaceState::create_marked(space_id, name, Some(mark), now) {
            Ok(state) => state,
            Err(error) => return self.space_open_failed(space_id, &error),
        };
        self.spaces.insert(
            space_id,
            OpenSpace {
                state,
                role: Role::Owner,
                roster: Roster::new(self.my_user_id),
                trash: Default::default(),
                roles: Vec::new(),
            },
        );
        // Sync tells the relay it is a space, so each member lists it.
        self.ask(SyncCommand::CreateSpace { space_id });
        self.show_catalogue(space_id);
    }

    /// Open a space the relay holds. Its payloads wait until the document is
    /// ready, then open it whole.
    pub fn open_space(&mut self, space_id: Id<Space>) {
        if self.spaces.contains_key(&space_id) || self.space_opening.contains_key(&space_id) {
            return;
        }
        self.space_opening.insert(space_id, Opening::default());
        self.ask(SyncCommand::OpenDocument {
            document_id: space_id.document_id(),
            doc_type: DocType::Murmure,
            meta: None,
        });
    }

    /// Drop a space, open or opening, with the channels it was creating.
    pub fn close_space(&mut self, space_id: Id<Space>) {
        let held = self.spaces.remove(&space_id).is_some();
        let opening = self.space_opening.remove(&space_id).is_some();
        self.creating.retain(|_, c| c.space_id != space_id);
        self.joining.retain(|_, s| *s != space_id);
        self.deleting.retain(|_, (s, _)| *s != space_id);
        self.leaving
            .retain(|_, l| *l != super::super::removals::Leaving::Channel(space_id));
        self.forget_murmure_session(space_id.document_id());
        if held || opening {
            self.ask(SyncCommand::CloseDocument {
                document_id: space_id.document_id(),
            });
        }
        self.fail_unlisted();
    }

    /// Send the whole content of a document this client created, once the
    /// Sync worker holds it: the first update creates it on the relay. The
    /// commands that waited on it follow.
    pub fn flush_unsent(&mut self, document_id: Id<Document>) {
        if let Some(payload) = self.unsent.remove(&document_id) {
            self.ask(SyncCommand::SendUpdate {
                document_id,
                payload,
                summary: None,
            });
            self.release_waiting(document_id);
            self.name_root(document_id);
        }
    }

    /// Adopt a session identity on the open space whose document it names.
    /// `None` when no open space holds that document.
    pub(crate) fn adopt_space_session(
        &mut self,
        document_id: Id<Document>,
        peer: ambre_core::PeerId,
        entry: &ambre_core::PeerEntry,
    ) -> Option<Result<Option<ambre_core::Payload<ambre_core::DeltaBytes>>, crate::MurmureError>>
    {
        let space = self
            .spaces
            .get_mut(&Id::<Space>::from_document(document_id))?;
        Some(space.state.adopt_session(
            peer,
            ambre_core::Payload::<ambre_core::PeerEntryBytes>::from(entry),
        ))
    }

    /// The document of a space is ready. Returns `false` when no space asked
    /// for it.
    pub fn space_document_ready(&mut self, document_id: Id<Document>, role: Role) -> bool {
        let space_id = Id::<Space>::from_document(document_id);
        if let Some(space) = self.spaces.get_mut(&space_id) {
            space.role = role;
            self.space_live(space_id);
            return true;
        }
        let Some(opening) = self.space_opening.remove(&space_id) else {
            return false;
        };
        match SpaceState::open_kept(space_id, &opening.payloads) {
            Ok((state, left)) => {
                self.leave_out(document_id, &left);
                let roster = Roster::new(self.my_user_id);
                self.spaces.insert(
                    space_id,
                    OpenSpace {
                        state,
                        role,
                        roster,
                        trash: Default::default(),
                        roles: Vec::new(),
                    },
                );
                // The identity landed while the space was opening.
                self.settle_murmure_session(document_id);
                self.show_catalogue(space_id);
                self.mark_listed_channels(space_id);
                self.reopen_listed(space_id);
                self.fail_unlisted();
                // The catalogue shown above asked about its deletes.
                self.send_presence(space_id);
                if let Some(members) = opening.members {
                    self.set_space_rows(space_id, members);
                }
                for held in opening.commands {
                    self.handle_space_command(space_id, held);
                }
            }
            Err(error) => {
                self.forget_murmure_session(document_id);
                self.ask(SyncCommand::CloseDocument { document_id });
                self.space_open_failed(space_id, &error);
                self.fail_unlisted();
            }
        }
        true
    }

    /// The document of a space could not open. Returns `false` when no space
    /// asked for it.
    pub fn space_document_failed(
        &mut self,
        document_id: Id<Document>,
        cause: &ambre_bus::OpenFailure,
    ) -> bool {
        let space_id = Id::<Space>::from_document(document_id);
        if self.space_opening.remove(&space_id).is_none() && !self.spaces.contains_key(&space_id) {
            return false;
        }
        self.forget_murmure_session(document_id);
        if *cause == ambre_bus::OpenFailure::NeedsLink {
            tracing::warn!("Logic: a space waits for its invite link");
            self.emit(UiEvent::Space {
                space_id,
                event: SpaceEvent::NeedsLink,
            });
        } else {
            self.space_open_failed(space_id, cause);
        }
        self.fail_unlisted();
        true
    }

    fn space_open_failed(&self, space_id: Id<Space>, cause: &dyn std::fmt::Debug) {
        tracing::warn!("Logic: space {space_id} failed to open: {cause:?}");
        self.emit(UiEvent::Space {
            space_id,
            event: SpaceEvent::OpenFailed,
        });
    }

    /// Whether the open space that holds `document_id` leaves `peer` free for
    /// the session that opened with `nonce` (`AUTHOR-033`). A document no open
    /// space holds claims nothing here. A channel runs its own check. A space
    /// still opening checks its payloads once it opens (`AUTHOR-037`).
    #[must_use]
    pub fn space_peer_unclaimed(
        &self,
        document_id: Id<Document>,
        peer: ambre_core::PeerId,
        nonce: &ambre_core::FixedBytes<ambre_core::SessionNonce>,
    ) -> bool {
        self.spaces
            .get(&Id::<Space>::from_document(document_id))
            .is_none_or(|space| space.state.peer_unclaimed(peer, nonce))
    }

    /// Take signed deltas of the space that holds `document_id`, each with
    /// its signer. An opening space keeps them, and its open checks each one
    /// against what it holds then (`AUTHOR-037`). An open space checks each
    /// one now, and imports it alone when it passes (`MURMURE-877`). Returns
    /// `false` when no space, open or opening, holds it.
    pub fn space_signed(&mut self, document_id: Id<Document>, deltas: &[SignedDelta]) -> bool {
        let space_id = Id::<Space>::from_document(document_id);
        let signer = |delta: &SignedDelta| Signer {
            nonce: delta.nonce,
            peer: delta.peer,
            user: delta.user,
        };
        if let Some(opening) = self.space_opening.get_mut(&space_id) {
            opening
                .payloads
                .extend(deltas.iter().map(|delta| Kept::Signed {
                    seq: delta.seq,
                    payload: delta.payload.clone(),
                    signer: signer(delta),
                }));
            return true;
        }
        let Some(space) = self.spaces.get_mut(&space_id) else {
            return false;
        };
        let mut left = Vec::new();
        for delta in deltas {
            if let Err(error) = space.state.apply_signed(&delta.payload, signer(delta)) {
                tracing::warn!("Logic: delta for space {space_id} refused: {error}");
                if let MurmureError::Refused(refusal) = error {
                    left.push((delta.seq, refusal));
                }
            }
        }
        self.leave_out(document_id, &left);
        self.show_catalogue(space_id);
        self.mark_listed_channels(space_id);
        self.reopen_listed(space_id);
        true
    }

    /// Apply remote payloads to the space that holds `document_id`. Returns
    /// `false` when no space, open or opening, holds it.
    pub fn apply_space_remote(
        &mut self,
        document_id: Id<Document>,
        payloads: &[ambre_core::LoroPayloadRef<'_>],
    ) -> bool {
        let space_id = Id::<Space>::from_document(document_id);
        if let Some(opening) = self.space_opening.get_mut(&space_id) {
            opening
                .payloads
                .extend(payloads.iter().map(|p| Kept::Bytes(p.to_payload())));
            return true;
        }
        let Some(space) = self.spaces.get_mut(&space_id) else {
            return false;
        };
        for payload in payloads {
            if let Err(error) = space.state.apply_remote(*payload) {
                tracing::warn!("Logic: delta for space {space_id} refused: {error}");
            }
        }
        self.show_catalogue(space_id);
        self.mark_listed_channels(space_id);
        self.reopen_listed(space_id);
        true
    }

    /// Tell Sync which open or opening channels the catalogue of `space_id`
    /// lists. A channel opened before its space walked its log under the
    /// rule of a document, so Sync walks it again under the space's
    /// (`SYNC-230`). Sync ignores a mark it already holds.
    fn mark_listed_channels(&self, space_id: Id<Space>) {
        let Some(space) = self.spaces.get(&space_id) else {
            return;
        };
        space
            .state
            .catalogue()
            .iter()
            .filter(|entry| {
                self.channels.contains_key(&entry.channel_id)
                    || self.opening.contains_key(&entry.channel_id)
            })
            // An entry of a space the channel does not belong to marks
            // nothing (`MURMURE-879`).
            .filter(|entry| self.home_space(entry.channel_id) == Some(space_id))
            // The key the entry holds is the one each open of the channel
            // trusts (`SYNC-299`). An entry with no readable key marks
            // nothing.
            .filter_map(|entry| {
                let key = space.state.sealed_key(entry.channel_id).ok()?;
                Some((entry.channel_id, key))
            })
            .for_each(|(channel_id, catalogue_key)| {
                self.ask(SyncCommand::MarkChannelListed {
                    channel_id,
                    space_id,
                    catalogue_key,
                });
            });
    }

    /// The snapshot of a space document, for the relay's compaction, with the
    /// relay's number of the last delta it folds in (`SRV-083`).
    pub fn space_snapshot(
        &self,
        document_id: Id<Document>,
    ) -> Option<(ambre_core::Payload<ambre_core::SnapshotBytes>, Seq<Relay>)> {
        self.spaces.get(&Id::<Space>::from_document(document_id))?;
        self.header_snapshot(document_id)
    }

    /// Hand the view the name, the categories and the catalogue of a space.
    pub(in crate::logic::runtime) fn show_catalogue(&mut self, space_id: Id<Space>) {
        self.watch_deletes(space_id);
        let Some(space) = self.spaces.get(&space_id) else {
            return;
        };
        let channels = space.shown();
        // An admin re-keys each public channel once the space key rotates
        // (the Murmure spaces spec). Sync reads which entries an older space
        // key sealed, so it holds the catalogue as it now stands. A channel in the
        // trash takes no new key: its restore brings it back here.
        if space.role != Role::Viewer && !channels.is_empty() {
            let sealed = channels
                .iter()
                .filter_map(|entry| {
                    let key = space.state.sealed_key(entry.channel_id).ok()?;
                    Some((entry.channel_id, key))
                })
                .collect();
            self.ask(SyncCommand::RotateSpace {
                space_id,
                channels: sealed,
            });
        }
        self.emit(UiEvent::Space {
            space_id,
            event: SpaceEvent::Catalogue {
                name: space.state.name(),
                mark: space.state.mark(),
                role: space.role,
                categories: space.state.categories(),
                channels,
            },
        });
    }

    /// Sync re-keyed a public channel after a rotation of the space. Its
    /// catalogue entry takes the new sealed key, and nothing else changes
    /// (the Murmure spaces spec).
    pub(crate) fn channel_resealed(
        &mut self,
        space_id: Id<Space>,
        channel_id: Id<Channel>,
        key: &SealedChannelKey,
    ) {
        let Some(space) = self.spaces.get_mut(&space_id) else {
            return;
        };
        match space.state.reseal_channel(channel_id, key) {
            Ok(Some(payload)) => {
                self.ask(SyncCommand::SendUpdate {
                    document_id: space_id.document_id(),
                    payload,
                    summary: None,
                });
                self.show_catalogue(space_id);
            }
            Ok(None) => {}
            Err(error) => tracing::warn!("Logic: resealing {channel_id} failed: {error}"),
        }
    }

    pub(super) fn channel_failed(
        &self,
        space_id: Id<Space>,
        channel_id: Id<Channel>,
        cause: &dyn std::fmt::Debug,
    ) {
        tracing::warn!("Logic: channel {channel_id} of space {space_id}: {cause:?}");
        self.emit(UiEvent::Space {
            space_id,
            event: SpaceEvent::ChannelFailed { channel_id },
        });
    }
}
