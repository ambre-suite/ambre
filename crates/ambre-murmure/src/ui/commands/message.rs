//! The actions of a message (`MURMURE-419`): what they target, the menu that
//! lists them, and the edit, delete, reaction or question each leaves pending.

use super::{COPY_LINK, COPY_TEXT, DELETE, EDIT, JOIN_CALL, MARK_UNREAD, REACT, REPLY};
use crate::message::LogicCommand;
use crate::message::{HeldReply, HeldSend, Mention, MessageAt, MurmureCommand, StyleMark};
use crate::{MessageRef, MurmurePane, Region};
use ambre_bus::{Authored, Emoji, Instant};
use ambre_core::Byte;
use ambre_core::id::{Channel, Document, Id, Message, User};
use ambre_core::index::Len;
use ambre_core::{Commands, StaticKey};

ambre_core::define_flag! {
    /// Who wrote a message the actions are open on.
    pub enum Writer {
        /// A member wrote it.
        Member,
        /// The channel wrote it: a notice, which takes no reply and no
        /// reaction.
        Channel,
    }
}

/// The message the actions are open on, as the view found it under the
/// pointer (the Murmure message list spec).
///
/// `Debug` prints the length of the text alone: it is plaintext a member
/// wrote.
#[derive(Clone, PartialEq)]
pub struct MessageTarget {
    /// The channel the message lies in.
    pub channel: Id<Channel>,
    /// Where it lies: a segment of the channel, or the thread of a root.
    pub at: MessageAt,
    /// The message.
    pub message: Id<Message>,
    /// The member who wrote it.
    pub author: Id<User>,
    /// Its text, empty for a deleted message or a notice.
    pub text: String,
    /// Who its text names, as the list holds them.
    pub mentions: Vec<Mention>,
    /// How its runs read, as the list holds them.
    pub styles: Vec<StyleMark>,
    /// Who wrote the message: a member, or the channel as a notice.
    pub writer: Writer,
    /// Whether the message reads deleted already.
    pub deleted: crate::message::Deletion,
    /// Where a long press held, in the pixels of the region's canvas. `None`
    /// for a right-click, whose event places the menu itself.
    pub pressed: Option<ambre_core::Point<ambre_core::Px<ambre_core::View>>>,
    /// The id of the canvas the region paints.
    pub canvas: ambre_core::StaticKey<ambre_core::Canvases>,
    /// The thread a reply also sent to the channel came from, `None` on any
    /// other message (`MURMURE-533`).
    pub from_thread: Option<FromThread>,
    /// The call of a call message, `None` on any other message (`MURMURE-411`).
    pub call: Option<crate::message::CallView>,
}

impl std::fmt::Debug for MessageTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MessageTarget")
            .field("channel", &self.channel)
            .field("at", &self.at)
            .field("message", &self.message)
            .field("author", &self.author)
            .field("text", &Len::<Byte>::of(self.text.len()))
            .field("mentions", &self.mentions.len())
            .field("styles", &self.styles.len())
            .field("writer", &self.writer)
            .field("deleted", &self.deleted)
            .field("call", &self.call)
            .field("pressed", &self.pressed)
            .field("canvas", &self.canvas)
            .field("from_thread", &self.from_thread)
            .finish()
    }
}

/// Where the root of the thread a copy came from lies, as the list holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FromThread {
    /// In a segment the list holds.
    Root(MessageRef),
    /// In a segment the list has not loaded. The copy names its thread
    /// document, whose header names the segment to load down to.
    Unloaded(Id<Document>),
}

/// What an action of a message asks the page to do.
///
/// `Debug` prints the length of the text a copy carries alone.
#[derive(Clone)]
pub enum MessageAction {
    /// Show this pane.
    Open(MurmurePane),
    /// Send this command to the Logic thread.
    Send(LogicCommand),
    /// Put this text on the clipboard.
    Copy(String),
    /// Put the link of this message on the clipboard (`MURMURE-349`).
    CopyLink {
        channel: Id<Channel>,
        at: MessageAt,
        message: Id<Message>,
    },
    /// Ask the member to confirm this deletion before it is sent.
    ConfirmDelete(PendingDelete),
    /// Load this message into the composer of its channel or its thread.
    Edit(PendingEdit),
    /// Open the emoji picker, whose pick reacts to this message.
    React(PendingReaction),
    /// Join this call of this channel, from its call message (`MURMURE-411`). The page joins
    /// it, and the Logic thread hears nothing of the join, so no read cursor moves
    /// (`MURMURE-413`).
    JoinCall {
        call: Id<ambre_core::id::Call>,
        channel: Id<Channel>,
    },
}

impl std::fmt::Debug for MessageAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Open(pane) => f.debug_tuple("Open").field(pane).finish(),
            Self::Send(command) => f.debug_tuple("Send").field(command).finish(),
            Self::Copy(text) => f
                .debug_tuple("Copy")
                .field(&Len::<Byte>::of(text.len()))
                .finish(),
            Self::CopyLink {
                channel,
                at,
                message,
            } => f
                .debug_struct("CopyLink")
                .field("channel", channel)
                .field("at", at)
                .field("message", message)
                .finish(),
            Self::ConfirmDelete(delete) => f.debug_tuple("ConfirmDelete").field(delete).finish(),
            Self::Edit(edit) => f.debug_tuple("Edit").field(edit).finish(),
            Self::React(reaction) => f.debug_tuple("React").field(reaction).finish(),
            Self::JoinCall { call, channel } => f
                .debug_struct("JoinCall")
                .field("call", call)
                .field("channel", channel)
                .finish(),
        }
    }
}

/// A message the emoji picker reacts to, once an emoji is picked
/// (`MURMURE-140`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingReaction {
    /// The channel the message lies in.
    pub channel: Id<Channel>,
    /// Where it lies: a segment of the channel, or the thread of a root.
    pub at: MessageAt,
    /// The message.
    pub message: Id<Message>,
}

impl PendingReaction {
    /// The command that reacts with `emoji`, stamped `now` by the view
    /// (`MURMURE-092`).
    pub fn command(self, emoji: Emoji, now: Instant<Authored>) -> LogicCommand {
        LogicCommand::Channel {
            channel_id: self.channel,
            command: MurmureCommand::React {
                at: self.at,
                message: self.message,
                emoji,
                now,
            },
        }
    }
}

/// What the emoji picker is open for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picking {
    /// The composer of a region, which inserts the pick at its caret
    /// (`MURMURE-139`).
    Composer { region: Region },
    /// A message, which the pick reacts to (`MURMURE-140`).
    Reaction(PendingReaction),
}

/// A message the member asked to edit, which the composer of its channel
/// loads (`MURMURE-203`).
///
/// `Debug` prints the length of the text alone.
#[derive(Clone, PartialEq, Eq)]
pub struct PendingEdit {
    /// The channel the message lies in.
    pub channel: Id<Channel>,
    /// Where it lies. A reply loads into the composer of its thread.
    pub at: MessageAt,
    /// The message.
    pub message: Id<Message>,
    /// Its text as the list holds it.
    pub text: String,
    /// Who that text names.
    pub mentions: Vec<Mention>,
    /// How its runs read.
    pub styles: Vec<StyleMark>,
}

impl std::fmt::Debug for PendingEdit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PendingEdit")
            .field("channel", &self.channel)
            .field("at", &self.at)
            .field("message", &self.message)
            .field("text", &Len::<Byte>::of(self.text.len()))
            .field("mentions", &self.mentions.len())
            .field("styles", &self.styles.len())
            .finish()
    }
}

/// A deletion the member asked for and has not confirmed yet
/// (`MURMURE-512`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingDelete {
    /// The channel the message lies in.
    pub channel: Id<Channel>,
    /// Where it lies: a segment of the channel, or the thread of a root.
    pub at: MessageAt,
    /// The message.
    pub message: Id<Message>,
}

impl PendingDelete {
    /// The command that deletes the message, stamped `now` by the view
    /// (`MURMURE-087`).
    pub fn command(self, now: Instant<Authored>) -> LogicCommand {
        LogicCommand::Channel {
            channel_id: self.channel,
            command: MurmureCommand::DeleteMessage {
                at: self.at,
                message: self.message,
                now,
            },
        }
    }
}

/// An `@channel` the Logic thread holds until its author answers the
/// question (`MURMURE-557`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AskedAll {
    /// The channel the send writes in.
    pub channel: Id<Channel>,
    /// How many members the channel holds, as the question says.
    pub members: ambre_core::Count<ambre_core::Members>,
    /// The draft, and the thread it answers for a reply.
    pub held: HeldSend,
}

impl AskedAll {
    /// The send again, confirmed and stamped `now` by the view
    /// (`MURMURE-557`).
    pub fn command(self, now: Instant<Authored>) -> LogicCommand {
        let HeldSend {
            draft,
            attachments,
            reply,
        } = self.held;
        let command = match reply {
            None => MurmureCommand::SendMessage {
                draft,
                attachments,
                now,
                confirmed: crate::message::Confirmation::Confirmed,
            },
            Some(HeldReply {
                root,
                also_in_channel,
            }) => MurmureCommand::Reply {
                root,
                draft,
                attachments,
                also_in_channel,
                now,
                confirmed: crate::message::Confirmation::Confirmed,
            },
        };
        LogicCommand::Channel {
            channel_id: self.channel,
            command,
        }
    }

    /// The region that takes the send back: the thread's for a reply.
    pub fn region(&self) -> Region {
        if self.held.reply.is_some() {
            Region::Thread
        } else {
            Region::Channel
        }
    }
}

/// The question an `@channel` past the member threshold asks.
pub fn asked_all_title(members: ambre_core::Count<ambre_core::Members>) -> String {
    ambre_commands::trf!("Notify all {} members of this channel?", members.get())
}

/// The actions offered on `target` to the member `me`, in menu order. A
/// notice takes no reply, a reply takes no thread of its own, and a message
/// with no text no copy. Every live message gives its link, to a viewer too
/// (`MURMURE-349`). Only the author deletes or edits a message. A reply
/// is edited in the composer of its thread (`MURMURE-526`).
pub fn message_actions(target: &MessageTarget, me: Option<Id<User>>) -> Vec<StaticKey<Commands>> {
    let in_channel = matches!(target.at, MessageAt::Segment(_));
    let by_member = target.writer == Writer::Member;
    let mut ids = Vec::with_capacity(8);
    // A call that ended offers no join (`MURMURE-412`).
    if in_channel
        && target.deleted == crate::message::Deletion::Live
        && target.call.as_ref().is_some_and(|view| !view.has_ended())
    {
        ids.push(JOIN_CALL);
    }
    if in_channel && by_member {
        ids.push(REPLY);
    }
    if by_member && target.deleted == crate::message::Deletion::Live {
        ids.push(REACT);
    }
    if in_channel {
        ids.push(MARK_UNREAD);
    }
    if !target.text.is_empty() {
        ids.push(COPY_TEXT);
    }
    if by_member && target.deleted == crate::message::Deletion::Live {
        ids.push(COPY_LINK);
    }
    let own =
        me == Some(target.author) && by_member && target.deleted == crate::message::Deletion::Live;
    if own {
        ids.extend([EDIT, DELETE]);
    }
    ids
}

/// The main actions, in the order of the bar over a message.
const BAR_ACTIONS: [StaticKey<Commands>; 3] = [REACT, REPLY, EDIT];

/// The actions of `target` that its bar shows to the member `me`: the main
/// ones the menu offers there too.
pub fn bar_actions(
    target: &MessageTarget,
    me: Option<Id<User>>,
) -> impl Iterator<Item = StaticKey<Commands>> + use<> {
    let offered = message_actions(target, me);
    BAR_ACTIONS
        .into_iter()
        .filter(move |id| offered.contains(id))
}

/// What the action `id` does on `target` for the member `me`. `None` for an
/// id it does not offer there.
pub fn message_action(
    id: StaticKey<Commands>,
    target: &MessageTarget,
    me: Option<Id<User>>,
) -> Option<MessageAction> {
    if !message_actions(target, me).contains(&id) {
        return None;
    }
    let segment = match target.at {
        MessageAt::Segment(segment) => Some(segment),
        MessageAt::Thread(_) => None,
    };
    match id {
        // A copy opens the thread it came from (`MURMURE-533`). Its root
        // unloaded, Logic loads the segments down to it first, then answers
        // with the root (`MURMURE-545`).
        REPLY => match target.from_thread {
            Some(FromThread::Unloaded(thread)) => {
                Some(MessageAction::Send(LogicCommand::Channel {
                    channel_id: target.channel,
                    command: MurmureCommand::SeekRoot { thread },
                }))
            }
            Some(FromThread::Root(root)) => Some(MessageAction::Open(MurmurePane::Thread {
                channel: target.channel,
                root,
            })),
            None => Some(MessageAction::Open(MurmurePane::Thread {
                channel: target.channel,
                root: MessageRef {
                    segment: segment?,
                    message: target.message,
                },
            })),
        },
        MARK_UNREAD => Some(MessageAction::Send(LogicCommand::Channel {
            channel_id: target.channel,
            command: MurmureCommand::MarkUnread {
                segment: segment?,
                message: target.message,
            },
        })),
        REACT => Some(MessageAction::React(PendingReaction {
            channel: target.channel,
            at: target.at,
            message: target.message,
        })),
        COPY_TEXT => Some(MessageAction::Copy(target.text.clone())),
        COPY_LINK => Some(MessageAction::CopyLink {
            channel: target.channel,
            at: target.at,
            message: target.message,
        }),
        JOIN_CALL => target.call.as_ref().map(|view| MessageAction::JoinCall {
            call: view.call,
            channel: target.channel,
        }),
        DELETE => Some(MessageAction::ConfirmDelete(PendingDelete {
            channel: target.channel,
            at: target.at,
            message: target.message,
        })),
        EDIT => Some(MessageAction::Edit(PendingEdit {
            channel: target.channel,
            at: target.at,
            message: target.message,
            text: target.text.clone(),
            mentions: target.mentions.clone(),
            styles: target.styles.clone(),
        })),
        _ => None,
    }
}
