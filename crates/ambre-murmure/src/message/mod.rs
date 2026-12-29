//! Murmure data plane: the command a view sends to a channel, the event the
//! engine answers with, and the value types both carry
//! (`features/ambre-spec-murmure-engine.md section 3`). It lives in the
//! application's crate, and the Sync worker never builds against it
//! (`BUS-032`, `ARCH-070`). The channel types of the service plane stay in
//! `ambre-bus`, where the worker reads them.
//!
//! Pure data: no Loro type crosses the bus (`SYNC-011`).

/// The command a view sends to a channel.
mod command;
/// The content of a message, and the drafts a view sends.
mod content;
/// The event the engine answers with, and the interop vocabulary.
mod event;
/// The users a Murmure event lists, which the page reads for their avatars.
pub mod faces;
/// The channel plane, and the envelopes of a Murmure page.
mod plane;
/// The commands and events of a space, and its catalogue.
mod space;
/// The unit tests of the data plane.
#[cfg(test)]
mod tests;
/// A message as the view draws it, and the matches of a search.
mod view;

pub use ambre_core::{Authored, Instant};

// A file's media type is shown and used to open the file, and never sent to
// the relay (`SYNC-053`). The three types live in `ambre-core`, which the
// relay's media routes share. A message names its file by the address the
// Sync worker gave it, read back through `Validated::<ContentHash>::parse`.
pub use ambre_core::{ContentHash, MediaType, Octets};

/// Who registered the segment a close moves to. The Sync worker answers it,
/// so it lives on the event plane, and the worker names no app message.
pub use ambre_bus::Successor;

pub use command::MurmureCommand;
pub use content::{
    Attachment, Confirmation, HeldReply, HeldSend, Mention, MentionTarget, MessageAt, MessageDraft,
    Picture, PictureFrame, ReplyEcho, StyleMark, TextStyle,
};
pub use event::{
    MurmureConstruct, MurmureEvent, MurmureExport, MurmureImport, MurmureInterop, PinAnswer,
    Unreadable,
};
pub use plane::{LogicCommand, Murmure, UiEvent};
pub use space::{
    CHANNEL_KEYWORD, CatalogPosition, CatalogueEntry, CategoryView, ChannelPlacing,
    DirectMessageDraft, DirectMessageEvent, MemberView, Presence, PrivateChannelDraft,
    PublicChannelDraft, SpaceCommand, SpaceEvent, is_keyword, name_in, same_name, shown_name_in,
};
pub use view::{
    CallEnd, CallView, ChannelMatches, Deletion, MessageView, Notice, Pin, PinShown, PinView, Pins,
    Reaction, Replies, Revision, SearchMatch, Segments, ThreadHead,
};
