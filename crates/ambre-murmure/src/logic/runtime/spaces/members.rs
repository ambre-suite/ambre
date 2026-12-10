//! The members of a space, their presence, and the hand-off of the owner's
//! role before a leave.

use super::*;
use crate::message::SpaceEvent;
use crate::{is_presence_sample, presence_sample};
use ambre_bus::MemberInfo;
use ambre_bus::{Request, RestCommand, RestEvent, Role, Seq, SyncCommand};
use ambre_core::id::{Document, Id, Space, User};

impl<D> Runtime<D> {
    /// Send this user's presence sample on the space document, and on no
    /// other: only the members of the space hold its key.
    pub(super) fn send_presence(&self, space_id: Id<Space>) {
        self.ask(SyncCommand::SendEphemeral {
            document_id: space_id.document_id(),
            payload: presence_sample(),
        });
    }

    /// Sync read the members of a document again and hands their rows on.
    /// Returns `false` when no space, open or opening, holds it. An open space
    /// takes the rows and asks for nothing (`SYNC-151`). An opening one keeps
    /// the last rows until it is open (the Murmure members spec).
    pub fn space_members_changed(
        &mut self,
        document_id: Id<Document>,
        members: Vec<MemberInfo>,
    ) -> bool {
        let space_id = Id::<Space>::from_document(document_id);
        if let Some(opening) = self.space_opening.get_mut(&space_id) {
            opening.members = Some(members);
            return true;
        }
        if !self.spaces.contains_key(&space_id) {
            return false;
        }
        // Sync hands on only a reading newer than the last it held. The
        // channel keeps their order, so the last rows to arrive are newest.
        self.set_space_rows(space_id, members);
        true
    }

    /// These rows become the member list of a space.
    pub(super) fn set_space_rows(&mut self, space_id: Id<Space>, members: Vec<MemberInfo>) {
        let Some(space) = self.spaces.get_mut(&space_id) else {
            return;
        };
        space.roles = members.iter().map(|m| (m.user_id, m.role)).collect();
        space.roster.set_members(
            members
                .into_iter()
                .map(|member| (member.user_id, member.display_name)),
        );
        self.show_members(space_id);
    }

    /// The view asks to leave the document `document_id`. Say it is an open
    /// space, this user is its last owner, and others stay. The owner role
    /// then first passes to one of them, and the leave waits (the Murmure
    /// spaces spec). Returns whether it waits.
    ///
    /// The successor is the first editor by identifier, else the first
    /// viewer: the same member on every client that reads the same rows.
    pub fn hand_off_before_leave(
        &mut self,
        leave: Seq<Request>,
        document_id: Id<Document>,
    ) -> bool {
        let (Some(space), Some(me)) = (
            self.spaces.get(&Id::<Space>::from_document(document_id)),
            self.my_user_id,
        ) else {
            return false;
        };
        let owners = space.roles.iter().filter(|(_, role)| *role == Role::Owner);
        if !owners.map(|(user, _)| *user).eq([me]) {
            return false;
        }
        let first = |wanted: Role| {
            space
                .roles
                .iter()
                .filter(|(_, role)| *role == wanted)
                .map(|(user, _)| *user)
                .min_by_key(|user| *user.as_bytes())
        };
        let Some(successor) = first(Role::Editor).or_else(|| first(Role::Viewer)) else {
            return false;
        };
        let change = ambre_bus::next_request();
        self.handing_off.insert(change, (leave, document_id));
        self.ask(SyncCommand::Rest {
            id: change,
            cmd: RestCommand::UpdateDocumentMemberRole {
                document_id,
                user_id: successor,
                role: Role::Owner,
            },
        });
        true
    }

    /// The answer to a role change this thread asked for before a leave.
    /// The leave it held goes now, under the id the view gave it. Returns
    /// `false` for any other answer.
    pub fn handed_off(&mut self, id: Seq<Request>, evt: &RestEvent) -> bool {
        let Some((leave, document_id)) = self.handing_off.remove(&id) else {
            return false;
        };
        if let RestEvent::MemberRoleUpdated { .. } = evt {
            self.ask(SyncCommand::Rest {
                id: leave,
                cmd: RestCommand::LeaveDocument { document_id },
            });
        } else {
            tracing::warn!("Logic: the hand-off before leaving {document_id} answered {evt:?}");
        }
        true
    }

    /// Hand the view the member list of a space.
    pub(super) fn show_members(&self, space_id: Id<Space>) {
        let Some(space) = self.spaces.get(&space_id) else {
            return;
        };
        self.emit(UiEvent::Space {
            space_id,
            event: SpaceEvent::Members {
                members: space.roster.view(),
            },
        });
    }

    /// An ephemeral on a document. Returns `false` when no space, open or
    /// opening, holds it. An ephemeral that is no presence sample is dropped
    /// without an error (`PRESENCE-013`).
    ///
    /// A member heard for the first time gets this user's sample at once, so
    /// a newcomer sees who is online without waiting a refresh period.
    pub fn space_presence_heard(
        &mut self,
        document_id: Id<Document>,
        from: Id<User>,
        payload: &ambre_core::Payload<ambre_core::EphemeralBytes>,
    ) -> bool {
        let space_id = Id::<Space>::from_document(document_id);
        if self.space_opening.contains_key(&space_id) {
            return true;
        }
        let Some(space) = self.spaces.get_mut(&space_id) else {
            return false;
        };
        if !is_presence_sample(payload) || Some(from) == self.my_user_id {
            return true;
        }
        if space.roster.heard(from) {
            self.send_presence(space_id);
            self.show_members(space_id);
        }
        true
    }

    /// The relay says a peer stopped watching a document. Returns `false`
    /// when no space, open or opening, holds it.
    ///
    /// The departure of another connection of this user turns no one
    /// offline. This connection answers with its sample, so the other
    /// members see this user online again.
    pub fn space_peer_left(&mut self, document_id: Id<Document>, user: Id<User>) -> bool {
        let space_id = Id::<Space>::from_document(document_id);
        if self.space_opening.contains_key(&space_id) {
            return true;
        }
        let Some(space) = self.spaces.get_mut(&space_id) else {
            return false;
        };
        if Some(user) == self.my_user_id {
            self.send_presence(space_id);
        } else if space.roster.left(user) {
            self.show_members(space_id);
        }
        true
    }

    /// The session names this user: every open space shows them online.
    pub(crate) fn spaces_know_me(&mut self, me: Id<User>) {
        for space in self.spaces.values_mut() {
            space.roster.set_me(me);
        }
    }
}
