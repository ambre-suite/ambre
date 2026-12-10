//! The channel plane of Murmure, and the two envelopes a Murmure page reads
//! and sends through it.
//!
//! A channel is a set of documents, never one document (`MURMURE-021`). So the
//! command is addressed to an `Id<Channel>`, carried by `LogicCommand::Channel`
//! through the [`Murmure`] plane, and never by `LogicCommand::App`, whose
//! address is a document (`BUS-027`).

use super::{
    ChannelMatches, DirectMessageDraft, DirectMessageEvent, MurmureCommand, MurmureEvent,
    SpaceCommand, SpaceEvent,
};

/// Murmure's channel plane: the second type parameter of the envelopes its
/// page, the Logic runtime and the launcher send and receive (`BUS-027`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Murmure {}

impl ambre_bus::ChannelPlane for Murmure {
    type Command = MurmureCommand;
    type SpaceCommand = SpaceCommand;
    type DirectDraft = DirectMessageDraft;
    type Event = MurmureEvent;
    type SpaceEvent = SpaceEvent;
    type DirectEvent = DirectMessageEvent;
    type Matches = ChannelMatches;
}

// A view of another application carries no channel: its plane embeds into
// Murmure's through the uninhabited parts.
ambre_bus::embed_nothing!(
    MurmureCommand,
    SpaceCommand,
    DirectMessageDraft,
    MurmureEvent,
    SpaceEvent,
    DirectMessageEvent,
    ChannelMatches,
);

/// The UI to Logic envelope as a Murmure page sends it: no document command,
/// and Murmure's channel plane.
pub type LogicCommand = ambre_bus::LogicCommand<std::convert::Infallible, Murmure>;

/// The Logic to UI envelope as a Murmure page reads it.
pub type UiEvent = ambre_bus::UiEvent<std::convert::Infallible, Murmure>;
