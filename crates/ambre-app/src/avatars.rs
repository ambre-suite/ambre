//! The avatar pictures the page asks for and drops, decided from the events
//! it receives (`ambre-spec-profile.md section 3`).
//!
//! One ledger serves the whole page, so a user reads the same in every
//! application and every space (`PROFILE-001`). It learns the id of each
//! picture from the member lists. It asks the Sync worker for a picture it
//! does not hold, and drops one the relay no longer serves. The page applies
//! each step to the [`ambre_chrome::AvatarBook`] every view reads.

use std::collections::HashMap;

use ambre_bus::{FetchedAvatar, MemberInfo, RestEvent};
use ambre_core::id::{Avatar, Id, User};
use ambre_logic::app::UiEvent;
use ambre_murmure::message::faces::{ListedFaces, listed_faces};

/// One thing the page does to its book of pictures.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum AvatarStep<'e> {
    /// Ask the Sync worker for the picture of this user.
    Fetch(Id<User>),
    /// Hold this picture for this user, in place of the one before.
    Hold(Id<User>, &'e FetchedAvatar),
    /// Drop the picture of this user: the initials show again.
    Drop(Id<User>),
}

/// What the ledger knows of the avatar of one user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Seen {
    /// A fetch left and has not answered.
    Asked,
    /// The book holds the picture of this id.
    Held(Id<Avatar>),
    /// The user shows their initials.
    Initials,
}

/// The avatar state of every user the page has seen.
#[derive(Debug, Default)]
pub(crate) struct AvatarLedger {
    seen: HashMap<Id<User>, Seen>,
    /// The user of this session, once a session announced them.
    own: Option<Id<User>>,
}

impl AvatarLedger {
    /// The steps `event` calls for.
    pub(crate) fn absorb<'e>(&mut self, event: &'e UiEvent) -> Vec<AvatarStep<'e>> {
        match event {
            UiEvent::Rest { evt, .. } => self.rest(evt),
            _ => match listed_faces(event) {
                Some(ListedFaces::Members(members)) => self.listed(members),
                // A space lists its members with no id of their picture: the
                // page asks once for each it has not seen.
                Some(ListedFaces::Users(users)) => users
                    .into_iter()
                    .filter_map(|user| self.unseen(user))
                    .collect(),
                None => Vec::new(),
            },
        }
    }

    /// Whether `event` may reach the view. The face of a picture is current
    /// while the ledger holds that picture for its user. One that lands after
    /// its picture was dropped or replaced is stale, and no canvas shows it
    /// (`PROFILE-006`).
    pub(crate) fn current(&self, event: &UiEvent) -> bool {
        match event {
            UiEvent::Face {
                user_id,
                face: Some(face),
            } => self.seen.get(user_id) == Some(&Seen::Held(face.avatar)),
            _ => true,
        }
    }

    /// The steps a service answer calls for.
    fn rest<'e>(&mut self, evt: &'e RestEvent) -> Vec<AvatarStep<'e>> {
        match evt {
            // The user's own picture, once the session holds.
            RestEvent::SessionReady { user_id, .. } => {
                self.own = Some(*user_id);
                vec![self.ask(*user_id)]
            }
            RestEvent::DocumentMembers { members, .. } => self.listed(members),
            // The relay serves the new picture of the user under a new id,
            // which a fetch reads with its bytes (`PROFILE-003`).
            RestEvent::AvatarSet { avatar: Some(_) } => {
                self.own.map(|own| self.ask(own)).into_iter().collect()
            }
            // A removed picture shows the initials at once (`PROFILE-006`).
            RestEvent::AvatarSet { avatar: None } => self
                .own
                .and_then(|own| self.initials(own))
                .into_iter()
                .collect(),
            RestEvent::AvatarFetched {
                user_id,
                picture: Some(picture),
            } => {
                self.seen.insert(*user_id, Seen::Held(picture.avatar));
                vec![AvatarStep::Hold(*user_id, picture)]
            }
            RestEvent::AvatarFetched {
                user_id,
                picture: None,
            } => self.initials(*user_id).into_iter().collect(),
            RestEvent::LoggedOut => {
                self.own = None;
                self.drop_all()
            }
            _ => Vec::new(),
        }
    }

    /// Every held picture dropped, and nothing seen any more.
    fn drop_all<'e>(&mut self) -> Vec<AvatarStep<'e>> {
        std::mem::take(&mut self.seen)
            .into_iter()
            .filter(|(_, seen)| matches!(seen, Seen::Held(_)))
            .map(|(user, _)| AvatarStep::Drop(user))
            .collect()
    }

    /// The steps a member list calls for. Each id the book does not hold is
    /// fetched, and each member who removed their picture is dropped
    /// (`PROFILE-006`).
    fn listed<'e>(&mut self, members: &[MemberInfo]) -> Vec<AvatarStep<'e>> {
        members
            .iter()
            .filter_map(
                |member| match (member.avatar, self.seen.get(&member.user_id)) {
                    (Some(listed), Some(Seen::Held(held))) if listed == *held => None,
                    (_, Some(Seen::Asked)) => None,
                    (Some(_), _) => Some(self.ask(member.user_id)),
                    (None, _) => self.initials(member.user_id),
                },
            )
            .collect()
    }

    /// A fetch of the picture of `user`.
    fn ask<'e>(&mut self, user: Id<User>) -> AvatarStep<'e> {
        self.seen.insert(user, Seen::Asked);
        AvatarStep::Fetch(user)
    }

    /// A fetch of the picture of `user`, when the ledger has never seen them.
    fn unseen<'e>(&mut self, user: Id<User>) -> Option<AvatarStep<'e>> {
        (!self.seen.contains_key(&user)).then(|| self.ask(user))
    }

    /// `user` shows their initials; a held picture is dropped.
    fn initials<'e>(&mut self, user: Id<User>) -> Option<AvatarStep<'e>> {
        match self.seen.insert(user, Seen::Initials) {
            Some(Seen::Held(_)) => Some(AvatarStep::Drop(user)),
            _ => None,
        }
    }
}

/// The wasm side: the book the steps apply to, and the picture the user picks.
#[cfg(target_arch = "wasm32")]
#[path = "avatars_web.rs"]
mod web;
#[cfg(target_arch = "wasm32")]
pub(crate) use web::{AvatarPainter, CanvasFaces, pick_picture};

/// The unit tests of this module.
#[cfg(test)]
#[path = "avatars_tests.rs"]
mod tests;
