//! What the menu of a channel offers. The page asks the shell when the user
//! leaves or deletes a channel or a space (the Murmure channels spec). The shell
//! holds the question, since a document asks it too.

use crate::message::{LogicCommand, MurmureCommand, MurmureEvent, SpaceCommand, SpaceEvent};
use ambre_bus::{ChannelPlace, Request, Role};
use ambre_core::id::{Channel, Id, Meta, Space, User};
use ambre_core::{Authored, Instant, Seq, Visibility};

/// One row of the menu of a channel, in the order it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelAct {
    /// Shows who reads the channel.
    Members,
    /// Shows the pinned messages of the channel.
    Pins,
    /// Names a direct message.
    Name,
    /// Gives a channel its topic and its category.
    Place,
    /// Says which messages of the channel notify.
    Notify,
    /// Hides the channel from the sidebar, or shows it again.
    Hide,
    Leave,
    /// Puts the channel in the trash.
    Delete,
}

impl ChannelAct {
    /// The rows of a channel at `place`. `space` is the role of the user on
    /// its space, and `own` their role on the channel, `None` while unknown.
    ///
    /// An owner of the space deletes its public channels. A private one takes
    /// an owner of its own: the space does not even know it exists. The same
    /// split says who sets the topic and the category (`MURMURE-995`).
    #[must_use]
    pub fn offered(place: ChannelPlace, space: Option<Role>, own: Option<Role>) -> Vec<Self> {
        let role = match place {
            ChannelPlace::Direct => {
                return vec![
                    Self::Members,
                    Self::Name,
                    Self::Notify,
                    Self::Hide,
                    Self::Leave,
                ];
            }
            ChannelPlace::Public(_) => space,
            ChannelPlace::Private(_) => own,
        };
        let mut acts = vec![Self::Members, Self::Pins];
        if matches!(role, Some(Role::Owner | Role::Editor)) {
            acts.push(Self::Place);
        }
        acts.extend([Self::Notify, Self::Hide, Self::Leave]);
        if role == Some(Role::Owner) {
            acts.push(Self::Delete);
        }
        acts
    }
}

/// What the user asked to leave or to delete, with its name for the words of
/// the question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Parting {
    LeaveSpace {
        space: Id<Space>,
        name: String,
    },
    DeleteSpace {
        space: Id<Space>,
        name: String,
    },
    LeaveChannel {
        channel: Id<Channel>,
        space: Id<Space>,
        visibility: Visibility,
        name: String,
    },
    /// A direct message, named by its people.
    LeaveDirect {
        channel: Id<Channel>,
        name: String,
    },
    DeleteChannel {
        channel: Id<Channel>,
        space: Id<Space>,
        name: String,
    },
}

/// What the engine tells of a channel the user leaves or deletes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parted {
    /// The user is in the channel no more, whoever ended it.
    Gone(Id<Channel>),
    /// The channel is in the trash.
    Deleted {
        channel: Id<Channel>,
        /// The document a restore names. `None` when this client never read
        /// it.
        meta: Option<Id<Meta>>,
    },
    /// The relay refused what was asked of the channel, or never answered.
    Failed(Id<Channel>),
}

impl Parted {
    /// What `ev` tells, if anything. A notice of the relay may come before the
    /// answer, or in its place.
    #[must_use]
    pub fn of<S>(ev: &ambre_bus::UiEvent<S, crate::message::Murmure>) -> Option<Self> {
        Some(match ev {
            ambre_bus::UiEvent::Channel {
                channel_id,
                event: MurmureEvent::Left | MurmureEvent::Trashed,
            } => Self::Gone(*channel_id),
            // A departure opens its channel first, so an open that fails is one
            // that never left.
            ambre_bus::UiEvent::Channel {
                channel_id,
                event: MurmureEvent::LeaveFailed | MurmureEvent::OpenFailed,
            } => Self::Failed(*channel_id),
            ambre_bus::UiEvent::Space { event, .. } => match event {
                SpaceEvent::ChannelLeft { channel_id } => Self::Gone(*channel_id),
                SpaceEvent::ChannelDeleted { channel_id, meta } => Self::Deleted {
                    channel: *channel_id,
                    meta: *meta,
                },
                SpaceEvent::ChannelFailed { channel_id } => Self::Failed(*channel_id),
                _ => return None,
            },
            _ => return None,
        })
    }
}

/// Lists the members of `channel`, answered under `id`.
#[must_use]
pub fn list_members(channel: Id<Channel>, id: Seq<Request>) -> LogicCommand {
    LogicCommand::Channel {
        channel_id: channel,
        command: MurmureCommand::ListMembers { id },
    }
}

/// Takes the user out of `channel`, of the space `space`.
#[must_use]
pub fn leave_channel(space: Id<Space>, channel: Id<Channel>) -> LogicCommand {
    LogicCommand::Space {
        space_id: space,
        command: SpaceCommand::LeaveChannel {
            channel_id: channel,
        },
    }
}

/// Takes the user out of the direct message `channel` at `now`.
#[must_use]
pub fn leave_direct(channel: Id<Channel>, now: Instant<Authored>) -> LogicCommand {
    LogicCommand::Channel {
        channel_id: channel,
        command: MurmureCommand::Leave { now },
    }
}

/// Puts `channel` in the trash at `now`.
#[must_use]
pub fn delete_channel(
    space: Id<Space>,
    channel: Id<Channel>,
    now: Instant<Authored>,
) -> LogicCommand {
    LogicCommand::Space {
        space_id: space,
        command: SpaceCommand::DeleteChannel {
            channel_id: channel,
            now,
        },
    }
}

/// What went while the page showed it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Gone {
    /// A direct message the user left (`MURMURE-991`).
    Direct {
        name: String,
        /// Whom a press writes to, when there was one other member.
        only: Option<Id<User>>,
    },
    Space {
        name: String,
    },
    Channel {
        name: String,
        /// The name of its space, whose owners can restore it.
        space: String,
        visibility: Visibility,
    },
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "channel_menu_tests.rs"]
mod tests;
