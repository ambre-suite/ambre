//! The users a Murmure event lists, which the page reads to fetch their
//! avatar pictures (`ambre-spec-profile.md section 3`).

use super::{Murmure, MurmureEvent, SpaceEvent};
use ambre_bus::MemberInfo;
use ambre_core::id::{Id, User};

/// The users one Murmure event lists.
#[derive(Debug, PartialEq, Eq)]
pub enum ListedFaces<'e> {
    /// The members of a channel, each with the id of their picture.
    Members(&'e [MemberInfo]),
    /// The members of a space, listed with no id of their picture.
    Users(Vec<Id<User>>),
}

/// The users `ev` lists, if it lists any: the members of a channel or of a
/// space. The launcher reads them without naming a Murmure event (`ARCH-018`).
pub fn listed_faces<S>(ev: &ambre_bus::UiEvent<S, Murmure>) -> Option<ListedFaces<'_>> {
    use ambre_bus::UiEvent;
    match ev {
        UiEvent::Channel {
            event: MurmureEvent::Members { members },
            ..
        } => Some(ListedFaces::Members(members)),
        UiEvent::Space {
            event: SpaceEvent::Members { members },
            ..
        } => Some(ListedFaces::Users(
            members.iter().map(|member| member.user_id).collect(),
        )),
        _ => None,
    }
}
