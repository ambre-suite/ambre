//! The event the engine answers a channel command with, and the interop
//! vocabulary of Murmure.

use super::{HeldSend, MessageView, Picture, PinView};
use ambre_core::ContentHash;
use ambre_core::id::{Document, Id, Message, Segment, User};
use ambre_core::{Authored, Instant};
use ambre_core::{Count, Validated};

/// An event from an open channel, Logic thread -> UI thread.
///
/// Carried by [`UiEvent::Channel`](crate::message::UiEvent::Channel).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MurmureEvent {
    /// Who is in `call`, as the relay answered an ask (`MURMURE-409`). The view shows it on
    /// each call message that names the call, and keeps it for one that arrives later.
    CallMembers {
        call: Id<ambre_core::id::Call>,
        members: ambre_bus::CallMembers,
    },
    /// These messages of `segment` are new or changed. The view keys them by
    /// [`Id<Message>`], so a message it already holds is replaced, never
    /// duplicated. One it holds under another segment moves to `segment`.
    /// `messages` keeps the order of the segment.
    Messages {
        segment: Id<Segment>,
        messages: Vec<MessageView>,
    },
    /// The segments of the channel, oldest first, as `meta` lists them
    /// (`MURMURE-958`). It comes before the first event that needs it, and
    /// again when the order changed.
    SegmentOrder { segments: Vec<Id<Segment>> },
    /// These replies of the thread of `root` are new or changed, keyed as
    /// [`MurmureEvent::Messages`] keys its own. `messages` keeps the order
    /// of the thread document (`MURMURE-105`). `first_unread` is the first
    /// reply past the thread's read cursor that another member wrote, `None`
    /// when every reply is read (`MURMURE-914`).
    ThreadMessages {
        root: Id<Message>,
        thread: Id<Document>,
        messages: Vec<MessageView>,
        first_unread: Option<Id<Message>>,
    },
    /// The root of `thread`, which a copy names, lies in `segment`, now
    /// loaded (the Murmure threads spec). Its thread is to open.
    RootFound {
        thread: Id<Document>,
        segment: Id<Segment>,
        root: Id<Message>,
    },
    /// The root of `thread`, which a copy names, could not be reached (the
    /// Murmure threads spec). Nothing opens.
    RootLost { thread: Id<Document> },
    /// The message a link names is loaded (`MURMURE-351`).
    MessageReached {
        segment: Id<Segment>,
        message: Id<Message>,
    },
    /// The message a link names cannot be shown. `start` is where the history
    /// starts when the message is older than it (`MURMURE-414`). `None` says
    /// that the channel could not load the message.
    MessageMissed {
        segment: Id<Segment>,
        message: Id<Message>,
        start: Option<(Id<Segment>, Id<Message>)>,
    },
    /// The first message past the read cursors, in list order, that another
    /// member wrote. `None` when every held message is read. Sent each time
    /// the count of the channel is known anew (`MURMURE-499`).
    FirstUnread { message: Option<Id<Message>> },
    /// The channel could not open: the relay refused it, or one of its
    /// documents failed the checks. Nothing of it is held. The Logic thread
    /// logs the cause; the view tells a fixed notice (`MURMURE-581`).
    OpenFailed,
    /// The name the channel's `meta` holds, at the open and after any change
    /// to it. `None` for an unnamed channel: the view composes what it shows
    /// from the members, and stores nothing (`MURMURE-016`).
    Named {
        name: Option<ambre_core::Validated<ambre_core::Name>>,
    },
    /// The topic and the category the `meta` of a private channel holds, at
    /// the open and after any change to it (`MURMURE-967`).
    Placed { placing: super::ChannelPlacing },
    /// This user is no member of the channel any more. They left it from
    /// another client, or the relay refused its open. Nothing of it is held
    /// any more (`MURMURE-468`, `MURMURE-469`).
    Left,
    /// This user did not leave the direct message: the relay refused it, or
    /// never answered. Nothing was dropped.
    LeaveFailed,
    /// An owner put the channel in the trash. Nothing of it is held until a
    /// restore (`MURMURE-966`).
    Trashed,
    /// The other members who watch the channel, those of them who type in
    /// it, and those who type in each thread, by its root. Each list runs in
    /// the order of the identifiers. Sent whenever one changes
    /// (`MURMURE-124`, `MURMURE-126`, `MURMURE-536`).
    Watchers {
        watching: Vec<Id<User>>,
        typing: Vec<Id<User>>,
        in_threads: Vec<(Id<Message>, Vec<Id<User>>)>,
    },
    /// The members of the channel, as the relay lists them: the `@` list of
    /// the composer offers them alone. Sent at the open and on every change.
    Members { members: Vec<ambre_bus::MemberInfo> },
    /// The draft mentions the whole channel, which holds `members` members.
    /// Nothing was sent: the view asks the author, then sends `held` again
    /// confirmed (`MURMURE-231`).
    ConfirmChannelMention {
        members: Count<ambre_core::Members>,
        held: HeldSend,
    },
    /// The relay refused, on the storage cap of the owner of `document`,
    /// messages this client sent. `retracted` leave the list, and `held`
    /// returns to the composer of the channel, unsent (`MURMURE-862`,
    /// `MURMURE-868`).
    SendCapped {
        document: Id<Document>,
        retracted: Vec<Id<Message>>,
        held: HeldSend,
    },
    /// These messages left the list under their identifiers. The relay
    /// refused them for the lock of their segment. Each came back in the
    /// active segment under the identifier its new map derives
    /// (`MURMURE-002`), in a [`MurmureEvent::Messages`] of its own.
    Withdrawn { messages: Vec<Id<Message>> },
    /// A member reported the snapshot of `segment` as false, and the relay
    /// dropped it. The view names its author and the reporter; `None` for a
    /// key no member holds any more (`MURMURE-239`).
    SnapshotDropped {
        segment: Id<Segment>,
        author: Option<Id<User>>,
        reporter: Option<Id<User>>,
    },
    /// The older segment the view asked for cannot be read, for `cause`. It
    /// holds the messages from `from` until `to`; `to` is `None` when no
    /// later segment starts (`MURMURE-218`).
    Unreadable {
        segment: Id<Segment>,
        cause: Unreadable,
        from: Instant<Authored>,
        to: Option<Instant<Authored>>,
    },
    /// The pins of the channel, newest first (`MURMURE-339`). The channel says
    /// so when it opens with a pin, and each time they change.
    Pins { pins: Vec<PinView> },
    /// What came of a pin the user asked for (`MURMURE-340`).
    PinAnswered {
        message: Id<Message>,
        answer: PinAnswer,
    },
    /// The image `media_ref`, decoded for its preview, answering a
    /// `ShowPicture`. `None` when it could not be fetched or decoded: the
    /// view keeps its chip alone.
    Picture {
        media_ref: Validated<ContentHash>,
        picture: Option<Picture>,
    },
    /// The shared answer of an import or an export (`INTEROP-001`).
    Interop(ambre_bus::interop::InteropAnswer<MurmureConstruct>),
    /// A removal from the channel posted nothing: the relay hid `threads`,
    /// which no link receipt proves and no erasure covers. The view asks the
    /// owner to erase them or keep them (`MURMURE-737`).
    ThreadsUnproven { threads: Vec<Id<Document>> },
}

/// The shared import and export command, over what Murmure reads and writes
/// (`INTEROP-001`).
pub type MurmureInterop = ambre_bus::interop::InteropRequest<MurmureImport, MurmureExport>;

/// A format Murmure reads. None yet: the `Chat import` Story
/// (`ambre-roadmap.md` E5) brings the Slack and the Discord archives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MurmureImport {}

/// A format Murmure writes. None yet: the `Murmure export` Story
/// (`ambre-roadmap.md` E5) brings the channel file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MurmureExport {}

/// A construct a Murmure conversion carries or loses, as its report names it
/// (`INTEROP-003`). None yet: each joins with the reader or the writer that
/// meets it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MurmureConstruct {}

impl ambre_bus::interop::Construct for MurmureConstruct {}

impl ambre_commands::interop::ConstructWords for MurmureConstruct {
    fn words(self) -> ambre_commands::TitleWords {
        match self {}
    }
}

/// What came of a pin the user asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinAnswer {
    /// Every member of the channel sees it in the list.
    Pinned,
    /// The channel holds as many pins as it can (`MURMURE-341`).
    Full,
    /// The message shows no more, or the channel refused the write.
    Refused,
}

/// Why a segment cannot be read. The engine names the cause, and the list
/// names the remedy (the Murmure message list spec).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unreadable {
    /// The key chain did not reach the key of this segment.
    KeyNotReceived,
    /// The member was invited without this history.
    BeforeHistoryBoundary,
    /// The key it names is held, and the segment does not open.
    Damaged,
}
