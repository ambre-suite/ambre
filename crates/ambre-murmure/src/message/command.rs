//! The command a view sends to a channel, and how the bus reads it.

use super::{Attachment, Confirmation, MessageAt, MessageDraft, MurmureInterop, ReplyEcho};
use ambre_bus::Emoji;
use ambre_core::ContentHash;
use ambre_core::Validated;
use ambre_core::id::{Document, Id, Message, Segment};
use ambre_core::{Authored, Instant};

/// A command for an open channel, UI thread -> Logic thread.
///
/// Carried by [`LogicCommand::Channel`](crate::message::LogicCommand::Channel). The
/// variants are the ones the engine builds today. The spec lists the others,
/// each with the Story that brings it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MurmureCommand {
    /// Post the call message of `call` in the active segment, once the relay seated its
    /// starter (`MURMURE-408`). The Logic thread posts it on the answer of the Sync worker.
    PostCall {
        call: Id<ambre_core::id::Call>,
        now: Instant<Authored>,
    },
    /// Write this member's end into the call message of `call`, once the relay counted its
    /// leave as the last (`MURMURE-591`).
    EndCall {
        call: Id<ambre_core::id::Call>,
        now: Instant<Authored>,
    },
    /// Write this member's end into the call message of `call` as a decline of its ring (the
    /// Murmure calls spec, the ring). The Logic thread opens the channel first when it is not
    /// open, and writes the end once it is.
    DeclineCall {
        call: Id<ambre_core::id::Call>,
        now: Instant<Authored>,
    },
    /// Append a message to the active segment, under this session's user
    /// (`MURMURE-080`).
    SendMessage {
        draft: MessageDraft,
        /// The files it carries. The view names only files the Sync worker
        /// answered uploaded, under the channel's `meta` (`MURMURE-132`).
        attachments: Vec<Attachment>,
        /// The instant the author sent it, stamped by the view.
        now: Instant<Authored>,
        /// Whether the author confirmed the `@channel` the Logic thread asked
        /// about (`MURMURE-231`). [`Confirmation::Unconfirmed`] on a first send.
        confirmed: Confirmation,
    },
    /// List the members of the channel afresh, checked against its signed log
    /// (`SYNC-103`). The answer is the `DocumentMembers` of request `id`.
    ListMembers {
        id: ambre_core::Seq<ambre_bus::Request>,
    },
    /// Load the final segment listed before `segment`, because the view
    /// scrolled past the oldest message it holds (`MURMURE-023`).
    LoadOlder { segment: Id<Segment> },
    /// The view shows the latest message of the channel: move the read
    /// cursor to it (`MURMURE-115`). A relay record, never a document write.
    MarkRead,
    /// Show the channel unread from `message` on: move the cursor of its
    /// segment to just before it (`MURMURE-117`). A relay record, never a
    /// document write.
    MarkUnread {
        segment: Id<Segment>,
        message: Id<Message>,
    },
    /// The view shows the last reply of `thread`: move its read cursor to
    /// it (`MURMURE-293`). A relay record, never a document write.
    MarkThreadRead { thread: Id<Document> },
    /// Name a direct message, or clear its name with `None` (`MURMURE-054`,
    /// `MURMURE-055`). A name of blanks alone clears it too. Any member may,
    /// and every member reads it.
    Name {
        name: Option<ambre_core::Validated<ambre_core::Name>>,
    },
    /// Give an open private channel its topic and its category, in its `meta`
    /// (`MURMURE-967`). What `placing` leaves out is cleared. The answer is
    /// [`MurmureEvent::Placed`](super::MurmureEvent::Placed).
    Place { placing: super::ChannelPlacing },
    /// Leave a direct message. It writes a line for the members who stay, then
    /// asks the relay (`MURMURE-989`). The answer is [`MurmureEvent::Left`], or
    /// [`MurmureEvent::LeaveFailed`]. A channel of a space is left through
    /// [`SpaceCommand::LeaveChannel`](crate::message::SpaceCommand::LeaveChannel).
    ///
    /// [`MurmureEvent::Left`]: crate::message::MurmureEvent::Left
    /// [`MurmureEvent::LeaveFailed`]: crate::message::MurmureEvent::LeaveFailed
    Leave {
        /// When the user asked, stamped by the view.
        now: Instant<Authored>,
    },
    /// React to `message` with `emoji`, under this session's user
    /// (`MURMURE-092`). A reaction already there writes nothing. A reply
    /// takes it in its thread (`MURMURE-485`).
    React {
        at: MessageAt,
        message: Id<Message>,
        emoji: Emoji,
        /// The instant the member reacted, stamped by the view.
        now: Instant<Authored>,
    },
    /// Remove this session's own reaction `emoji` from `message`
    /// (`MURMURE-096`). The entry of another member stays (`MURMURE-097`).
    Unreact {
        at: MessageAt,
        message: Id<Message>,
        emoji: Emoji,
    },
    /// Replace the body of this session's own `message` with `draft`, and
    /// mark it edited (`MURMURE-084`). Its author, identity and reactions
    /// stay (`MURMURE-086`). A reply takes it in its thread (`MURMURE-485`).
    EditMessage {
        at: MessageAt,
        message: Id<Message>,
        draft: MessageDraft,
        /// The instant the author edited, stamped by the view. A locked
        /// segment takes the edit in an amendments document created then.
        now: Instant<Authored>,
    },
    /// Delete this session's own `message`: it reads deleted, with an empty
    /// body (`MURMURE-087`). Its thread stays (`MURMURE-090`). A reply
    /// takes it in its thread (`MURMURE-485`).
    DeleteMessage {
        at: MessageAt,
        message: Id<Message>,
        /// The instant the author deleted, stamped by the view.
        now: Instant<Authored>,
    },
    /// Reply to `root` in its thread, under this session's user
    /// (`MURMURE-105`). The first reply opens the thread (`MURMURE-107`).
    /// The engine finds the segment that holds `root`.
    Reply {
        root: Id<Message>,
        draft: MessageDraft,
        /// The files it carries, as [`MurmureCommand::SendMessage`] names
        /// them: uploaded under the channel's `meta` (`MURMURE-857`). A copy
        /// to the channel carries them too (`MURMURE-858`).
        attachments: Vec<Attachment>,
        /// The reply also goes to the channel, as a copy that names its
        /// thread (`MURMURE-109`).
        also_in_channel: ReplyEcho,
        /// The instant the author replied, stamped by the view.
        now: Instant<Authored>,
        /// Whether the author confirmed the `@channel` the Logic thread asked
        /// about (`MURMURE-231`). [`Confirmation::Unconfirmed`] on a first
        /// reply.
        confirmed: Confirmation,
    },
    /// The view's tick of the open channel, once a second while it shows
    /// it. It expires the indicators and refreshes this user's presence in
    /// the channel (the Murmure typing and presence spec).
    Tick { now: Instant<Authored> },
    /// A keystroke in the composer of the channel (`MURMURE-124`), or of the
    /// thread under `thread`, its root (`MURMURE-536`). An ephemeral, never
    /// a document write (`MURMURE-125`).
    Typing {
        now: Instant<Authored>,
        thread: Option<Id<Message>>,
    },
    /// Ask again for a segment the list shows as a band. Its key chain and
    /// its bytes are fetched again from the relay (`MURMURE-514`).
    Retry { segment: Id<Segment> },
    /// Find the root of `thread`, which a copy names, down the older
    /// segments, and answer [`MurmureEvent::RootFound`] once it is loaded.
    ///
    /// [`MurmureEvent::RootFound`]: crate::message::MurmureEvent::RootFound
    SeekRoot { thread: Id<Document> },
    /// Load the older segments down to `segment`, for the `message` a link
    /// names (`MURMURE-351`). The answer is [`MurmureEvent::MessageReached`]
    /// or [`MurmureEvent::MessageMissed`].
    ///
    /// [`MurmureEvent::MessageReached`]: crate::message::MurmureEvent::MessageReached
    /// [`MurmureEvent::MessageMissed`]: crate::message::MurmureEvent::MessageMissed
    SeekMessage {
        segment: Id<Segment>,
        message: Id<Message>,
    },
    /// Pin `message` of `segment` for every member of the channel
    /// (`MURMURE-340`). The answer is [`MurmureEvent::PinAnswered`].
    ///
    /// [`MurmureEvent::PinAnswered`]: crate::message::MurmureEvent::PinAnswered
    Pin {
        segment: Id<Segment>,
        message: Id<Message>,
        /// The instant the member pinned, stamped by the view.
        now: Instant<Authored>,
    },
    /// Take the pin of `message` away, whoever pinned it (`MURMURE-343`).
    Unpin { message: Id<Message> },
    /// The user opened the list of pins. The segments the channel does not
    /// hold are read, each alone (`MURMURE-345`). The answer is
    /// [`MurmureEvent::Pins`].
    ///
    /// [`MurmureEvent::Pins`]: crate::message::MurmureEvent::Pins
    ListPins,
    /// Upload a file for the composer, under the channel's `meta`, through
    /// the shared media flow (`MURMURE-132`). The answer is the
    /// `MediaUploaded` of request `id`, or an `ApiError` naming it. The view
    /// holds no document of the channel, so the Logic thread names it.
    UploadFile {
        id: ambre_core::Seq<ambre_bus::Request>,
        data: ambre_core::Payload<ambre_core::MediaBytes>,
    },
    /// Fetch the file `media_ref` of a message, stored under the channel's
    /// `meta`. The answer is the `MediaDownloaded` of request `id`.
    FetchFile {
        id: ambre_core::Seq<ambre_bus::Request>,
        media_ref: Validated<ContentHash>,
    },
    /// Fetch the image `media_ref` of a message and decode it for its
    /// preview. The answer is [`MurmureEvent::Picture`](crate::message::MurmureEvent::Picture).
    ShowPicture { media_ref: Validated<ContentHash> },
    /// The owner confirmed the erasure of `threads`, which a removal from the
    /// channel set apart (`MURMURE-738`). The Logic thread runs that removal
    /// again, and erases those of the threads it set apart alone.
    EraseUnproven { threads: Vec<Id<Document>> },
    /// The shared import and export shape (`INTEROP-001`). Murmure reads and
    /// writes no format yet, so neither half can be built. The `Chat import`
    /// Story (`ambre-roadmap.md` E5) and the `Murmure export` Story
    /// (`ambre-roadmap.md` E5) each add the format they bring.
    Interop(MurmureInterop),
}

impl MurmureCommand {
    /// Whether the command can change a document of the channel.
    ///
    /// The same question [`Mutation::is_mutating`](ambre_bus::Mutation::is_mutating)
    /// answers for a document. A load reads, and a cursor is no document.
    pub fn is_mutating(&self) -> bool {
        match self {
            Self::SendMessage { .. }
            | Self::PostCall { .. }
            | Self::EndCall { .. }
            | Self::DeclineCall { .. }
            | Self::Name { .. }
            | Self::Place { .. }
            // It writes its line, then the log of the `meta`.
            | Self::Leave { .. }
            | Self::React { .. }
            | Self::Unreact { .. }
            | Self::EditMessage { .. }
            | Self::DeleteMessage { .. }
            | Self::Reply { .. }
            | Self::Pin { .. }
            | Self::Unpin { .. }
            // A file uploads only for a message to carry it.
            | Self::UploadFile { .. }
            // The removal it runs again writes the log of the `meta`.
            | Self::EraseUnproven { .. } => true,
            Self::LoadOlder { .. }
            | Self::ListMembers { .. }
            | Self::FetchFile { .. }
            | Self::ShowPicture { .. }
            | Self::MarkRead
            | Self::MarkUnread { .. }
            | Self::MarkThreadRead { .. }
            | Self::Tick { .. }
            | Self::Typing { .. }
            | Self::Retry { .. }
            | Self::SeekRoot { .. }
            | Self::SeekMessage { .. }
            | Self::ListPins => false,
            // An import writes and an export reads (`INTEROP-005`,
            // `INTEROP-006`).
            Self::Interop(command) => command.is_mutating(),
        }
    }
}

impl ambre_bus::Mutation for MurmureCommand {
    fn is_mutating(&self) -> bool {
        MurmureCommand::is_mutating(self)
    }

    /// Two commands are lossy, and the view offers each again: the tick
    /// each tick period, and the typing indicator on the next key. Every
    /// other command carries intent the user gave once, or the view records
    /// it as asked before it leaves. A picture, a load of older messages, a
    /// list, a read mark, a retry and a fetch are such requests. The match is
    /// exhaustive, so a new command does not build until it is classed.
    fn traffic(&self) -> ambre_bus::Traffic {
        match self {
            Self::Tick { .. } | Self::Typing { .. } => ambre_bus::Traffic::Lossy,
            Self::SendMessage { .. }
            | Self::PostCall { .. }
            | Self::EndCall { .. }
            | Self::DeclineCall { .. }
            | Self::LoadOlder { .. }
            | Self::MarkRead
            | Self::MarkUnread { .. }
            | Self::MarkThreadRead { .. }
            | Self::Name { .. }
            | Self::Place { .. }
            | Self::Leave { .. }
            | Self::React { .. }
            | Self::Unreact { .. }
            | Self::EditMessage { .. }
            | Self::DeleteMessage { .. }
            | Self::Reply { .. }
            | Self::Retry { .. }
            | Self::SeekRoot { .. }
            | Self::SeekMessage { .. }
            | Self::Pin { .. }
            | Self::Unpin { .. }
            | Self::ListPins
            | Self::ListMembers { .. }
            | Self::UploadFile { .. }
            | Self::FetchFile { .. }
            | Self::ShowPicture { .. }
            | Self::EraseUnproven { .. }
            | Self::Interop(_) => ambre_bus::Traffic::Lossless,
        }
    }
}
