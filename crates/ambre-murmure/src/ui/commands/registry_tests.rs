use super::super::call::PIN;
use super::super::call::START_CALL;
use super::super::call::UNPIN;
use super::super::call::call_command;
use super::super::call::call_verb;
use super::super::message::AskedAll;
use super::super::message::FromThread;
use super::super::message::MessageAction;
use super::super::message::MessageTarget;
use super::super::message::PendingDelete;
use super::super::message::PendingEdit;
use super::super::message::Writer;
use super::super::message::asked_all_title;
use super::super::message::message_action;
use super::super::message::message_actions;
use super::*;
use crate::message::LogicCommand;
use crate::message::ReplyEcho;
use crate::message::{HeldReply, HeldSend, MessageAt, MurmureCommand};
use crate::{MessageRef, MurmurePane, Region};
use ambre_bus::{Authored, Instant};
use ambre_commands::shared;
use ambre_commands::{CallVerb, Key, KeyBinding, KeyChar, Keymap, Locale, ModifierKeys};
use ambre_core::Flag as _;
use ambre_core::id::Segment;
use ambre_core::id::{Channel, Document, Id, Message, User};

/// A live call message of `call` in a segment, whose call the relay seats `members` in.
fn call_target(
    call: Id<ambre_core::id::Call>,
    members: Option<ambre_bus::CallMembers>,
) -> MessageTarget {
    let mut target = target(MessageAt::Segment(Id::<Segment>::mint()), "", false);
    target.deleted = crate::message::Deletion::Live;
    target.call = Some(crate::message::CallView {
        call,
        end: crate::message::CallEnd::Open,
        members,
    });
    target
}

/// `MURMURE-411`, `MURMURE-413`: a live call message offers Join call first. The action
/// names its call and its channel for the page to join. It carries no command of the
/// Logic thread, so no read cursor moves.
#[test]
fn a_live_call_message_offers_a_join_of_its_call() {
    let call = Id::<ambre_core::id::Call>::mint();
    let shown = call_target(call, None);
    assert_eq!(message_actions(&shown, None).first(), Some(&JOIN_CALL));
    match message_action(JOIN_CALL, &shown, None) {
        Some(MessageAction::JoinCall {
            call: joined,
            channel,
        }) => {
            assert_eq!((joined, channel), (call, shown.channel));
        }
        other => panic!("no join: {other:?}"),
    }
    let live = call_target(call, Some(ambre_bus::CallMembers::Live(Vec::new())));
    assert!(message_actions(&live, None).contains(&JOIN_CALL));
    let plain = target(MessageAt::Segment(Id::<Segment>::mint()), "hi", false);
    assert!(!message_actions(&plain, None).contains(&JOIN_CALL));
}

/// `MURMURE-412`: a call whose end is written, or that the relay holds no state of, offers
/// no join.
#[test]
fn a_call_that_ended_offers_no_join() {
    let call = Id::<ambre_core::id::Call>::mint();
    let gone = call_target(call, Some(ambre_bus::CallMembers::Gone));
    assert!(!message_actions(&gone, None).contains(&JOIN_CALL));
    assert!(message_action(JOIN_CALL, &gone, None).is_none());
    let mut written = call_target(call, None);
    if let Some(view) = written.call.as_mut() {
        view.end = crate::message::CallEnd::Written;
    }
    assert!(!message_actions(&written, None).contains(&JOIN_CALL));
}

fn target(at: MessageAt, text: &str, notice: bool) -> MessageTarget {
    MessageTarget {
        channel: Id::<Channel>::mint(),
        at,
        message: Id::<Message>::mint(),
        author: Id::<User>::mint(),
        text: text.to_owned(),
        mentions: Vec::new(),
        styles: Vec::new(),
        writer: Writer::from_bool(notice),
        deleted: crate::message::Deletion::from_bool(text.is_empty()),
        pressed: None,
        canvas: ambre_core::StaticKey::<ambre_core::Canvases>::CONTENT,
        from_thread: None,
        call: None,
    }
}

/// A target, an edit and a copy each debug the length of the text alone.
/// A message is plaintext.
#[test]
fn a_message_text_debugs_its_length_alone() {
    let target = target(
        MessageAt::Segment(Id::<Segment>::mint()),
        "secret words",
        false,
    );
    let edit = PendingEdit {
        channel: target.channel,
        at: target.at,
        message: target.message,
        text: target.text.clone(),
        mentions: Vec::new(),
        styles: Vec::new(),
    };
    let send = MessageAction::Send(LogicCommand::Channel {
        channel_id: target.channel,
        command: MurmureCommand::EditMessage {
            at: target.at,
            message: target.message,
            draft: crate::message::MessageDraft {
                text: target.text.clone(),
                mentions: Vec::new(),
                styles: Vec::new(),
            },
            now: Instant::<Authored>::default(),
        },
    });
    let shown = [
        (format!("{target:?}"), "text: ByteCount(12)"),
        (format!("{edit:?}"), "text: ByteCount(12)"),
        (
            format!("{:?}", MessageAction::Copy(target.text.clone())),
            "Copy(ByteCount(12))",
        ),
        (format!("{send:?}"), "text: 12 chars"),
    ];
    for (shown, length) in shown {
        assert!(!shown.contains("secret"), "{shown}");
        assert!(shown.contains(length), "{shown}");
    }
}

/// The answer to the `@channel` question sends the held draft again,
/// confirmed, to the channel or the thread it was for (`MURMURE-557`).
#[test]
fn a_confirmed_at_channel_sends_the_held_draft_again() {
    let channel = Id::<Channel>::mint();
    let draft = crate::message::MessageDraft {
        text: "@channel hi".to_owned(),
        mentions: Vec::new(),
        styles: Vec::new(),
    };
    let asked = AskedAll {
        channel,
        members: ambre_core::Count::<ambre_core::Members>::new(12),
        held: HeldSend {
            draft: draft.clone(),
            attachments: Vec::new(),
            reply: None,
        },
    };
    assert_eq!(asked.region(), Region::Channel);
    assert!(matches!(
        asked.clone().command(Instant::<Authored>::new(7)),
        LogicCommand::Channel {
            channel_id,
            command: MurmureCommand::SendMessage { draft: d, now, confirmed: crate::message::Confirmation::Confirmed, .. },
        } if channel_id == channel && d == draft && now.get() == 7
    ));
    let root = Id::<Message>::mint();
    let reply = AskedAll {
        held: HeldSend {
            draft: draft.clone(),
            attachments: Vec::new(),
            reply: Some(HeldReply {
                root,
                also_in_channel: ReplyEcho::AlsoInChannel,
            }),
        },
        ..asked
    };
    assert_eq!(reply.region(), Region::Thread);
    assert!(matches!(
        reply.command(Instant::<Authored>::new(8)),
        LogicCommand::Channel {
            channel_id,
            command: MurmureCommand::Reply {
                root: r,
                draft: d,
                attachments: a,
                also_in_channel: ReplyEcho::AlsoInChannel,
                now,
                confirmed: crate::message::Confirmation::Confirmed,
            },
        } if channel_id == channel && r == root && d == draft && a.is_empty() && now.get() == 8
    ));
    assert_eq!(
        asked_all_title(ambre_core::Count::<ambre_core::Members>::new(12)),
        "Notify all 12 members of this channel?"
    );
}

/// Every action of a message is a command of the table, so the menu,
/// the palette and a chord reach the same entry (`MURMURE-419`).
#[test]
fn every_action_of_a_message_is_a_command_of_the_table() {
    let full = target(MessageAt::Segment(Id::<Segment>::mint()), "hi", false);
    let ids = message_actions(&full, Some(full.author));
    assert_eq!(
        ids,
        [
            REPLY,
            REACT,
            MARK_UNREAD,
            COPY_TEXT,
            COPY_LINK,
            EDIT,
            DELETE
        ]
    );
    for id in ids {
        assert!(
            ambre_commands::find(COMMANDS, id).is_some(),
            "{}",
            id.as_str()
        );
    }
}

/// A notice takes no reply, a reply in a thread neither a thread nor a
/// cursor, and a message with no text no copy (`MURMURE-419`).
#[test]
fn the_actions_follow_the_message() {
    let segment = MessageAt::Segment(Id::<Segment>::mint());
    let notice = target(segment, "joined", true);
    assert_eq!(message_actions(&notice, None), [MARK_UNREAD, COPY_TEXT]);
    let reply = target(MessageAt::Thread(Id::<Message>::mint()), "one", false);
    assert_eq!(message_actions(&reply, None), [REACT, COPY_TEXT, COPY_LINK]);
    let deleted = target(segment, "", false);
    assert_eq!(message_actions(&deleted, None), [REPLY, MARK_UNREAD]);
    assert!(message_action(REPLY, &reply, None).is_none(), "not offered");
    let not_one = message_action(SEARCH, &deleted, None);
    assert!(not_one.is_none(), "not an action");
}

/// The reply action on a copy opens the thread it came from, never one
/// of its own (`MURMURE-533`). A copy whose root is not loaded asks
/// Logic to seek it (`MURMURE-545`).
#[test]
fn the_reply_on_a_copy_opens_the_thread_it_came_from() {
    let segment = MessageAt::Segment(Id::<Segment>::mint());
    let mut copy = target(segment, "ok", false);
    let root = MessageRef {
        segment: Id::<Segment>::mint(),
        message: Id::<Message>::mint(),
    };
    copy.from_thread = Some(FromThread::Root(root));
    let Some(MessageAction::Open(MurmurePane::Thread { channel, root: at })) =
        message_action(REPLY, &copy, None)
    else {
        panic!("the reply opens a thread");
    };
    assert_eq!((channel, at), (copy.channel, root));
    let thread = Id::<Document>::mint();
    copy.from_thread = Some(FromThread::Unloaded(thread));
    assert_eq!(
        message_actions(&copy, None),
        [REPLY, REACT, MARK_UNREAD, COPY_TEXT, COPY_LINK]
    );
    let Some(MessageAction::Send(LogicCommand::Channel {
        channel_id,
        command: MurmureCommand::SeekRoot { thread: sought },
    })) = message_action(REPLY, &copy, None)
    else {
        panic!("the reply seeks the root");
    };
    assert_eq!((channel_id, sought), (copy.channel, thread));
}

/// Only the author is offered the deletion of a message, in a channel or
/// in a thread. A notice and a message deleted already offer none.
/// The action asks for a confirmation, and sends nothing (`MURMURE-512`).
#[test]
fn only_the_author_deletes_a_message_and_only_once_confirmed() {
    let segment = MessageAt::Segment(Id::<Segment>::mint());
    let own = target(segment, "hi", false);
    let me = Some(own.author);
    assert_eq!(message_actions(&own, None).last(), Some(&COPY_LINK));
    let other = Some(Id::<User>::mint());
    assert!(
        !message_actions(&own, other).contains(&DELETE),
        "not theirs"
    );
    let reply = target(MessageAt::Thread(Id::<Message>::mint()), "one", false);
    let reply_ids = message_actions(&reply, Some(reply.author));
    assert_eq!(reply_ids, [REACT, COPY_TEXT, COPY_LINK, EDIT, DELETE]);
    let notice = target(segment, "joined", true);
    let notice_ids = message_actions(&notice, Some(notice.author));
    assert!(!notice_ids.contains(&DELETE), "a notice");
    let gone = target(segment, "", false);
    let gone_ids = message_actions(&gone, Some(gone.author));
    assert!(!gone_ids.contains(&DELETE), "deleted already");

    let Some(MessageAction::ConfirmDelete(pending)) = message_action(DELETE, &own, me) else {
        panic!("delete asks for a confirmation");
    };
    let asked = PendingDelete {
        channel: own.channel,
        at: own.at,
        message: own.message,
    };
    assert_eq!(pending, asked);
    let now = Instant::<Authored>::new(1_700_000_000_000);
    let LogicCommand::Channel {
        channel_id,
        command:
            MurmureCommand::DeleteMessage {
                at,
                message,
                now: t,
            },
    } = pending.command(now)
    else {
        panic!("the confirmation deletes the message");
    };
    assert_eq!(
        (channel_id, at, message, t),
        (own.channel, own.at, own.message, now)
    );
}

/// Only the author is offered the edit of a message, in the channel and
/// in a thread. The action hands the message to the composer and sends
/// nothing (`MURMURE-203`, `MURMURE-526`).
#[test]
fn only_the_author_edits_a_message_or_a_reply() {
    let segment = MessageAt::Segment(Id::<Segment>::mint());
    let own = target(segment, "hi", false);
    let me = Some(own.author);
    assert!(!message_actions(&own, Some(Id::<User>::mint())).contains(&EDIT));
    let reply = target(MessageAt::Thread(Id::<Message>::mint()), "one", false);
    let Some(MessageAction::Edit(of_reply)) = message_action(EDIT, &reply, Some(reply.author))
    else {
        panic!("a reply is edited in its thread");
    };
    assert_eq!((of_reply.at, of_reply.message), (reply.at, reply.message));
    let others = message_actions(&reply, Some(Id::<User>::mint()));
    assert!(!others.contains(&EDIT), "nor another member's reply");
    let notice = target(segment, "joined", true);
    assert!(!message_actions(&notice, Some(notice.author)).contains(&EDIT));
    let gone = target(segment, "", false);
    assert!(!message_actions(&gone, Some(gone.author)).contains(&EDIT));

    let Some(MessageAction::Edit(pending)) = message_action(EDIT, &own, me) else {
        panic!("edit loads the composer");
    };
    let asked = PendingEdit {
        channel: own.channel,
        at: own.at,
        message: own.message,
        text: "hi".to_owned(),
        mentions: Vec::new(),
        styles: Vec::new(),
    };
    assert_eq!(pending, asked);
}

/// Reply opens the thread of the message, mark unread sends the cursor
/// back to it, and copy hands its text over (`MURMURE-419`).
#[test]
fn each_action_does_what_its_title_says() {
    let segment = Id::<Segment>::mint();
    let target = target(MessageAt::Segment(segment), "hi", false);
    let root = MessageRef {
        segment,
        message: target.message,
    };
    let Some(MessageAction::Open(MurmurePane::Thread { channel, root: at })) =
        message_action(REPLY, &target, None)
    else {
        panic!("reply opens a thread");
    };
    assert_eq!((channel, at), (target.channel, root));
    let Some(MessageAction::Send(LogicCommand::Channel {
        channel_id,
        command: MurmureCommand::MarkUnread {
            segment: s,
            message,
        },
    })) = message_action(MARK_UNREAD, &target, None)
    else {
        panic!("mark unread sends the cursor back");
    };
    assert_eq!(
        (channel_id, s, message),
        (target.channel, segment, target.message)
    );
    let Some(MessageAction::Copy(text)) = message_action(COPY_TEXT, &target, None) else {
        panic!("copy hands the text over");
    };
    assert_eq!(text, "hi");
    let Some(MessageAction::React(pending)) = message_action(REACT, &target, None) else {
        panic!("react opens the picker");
    };
    let LogicCommand::Channel {
        channel_id,
        command:
            MurmureCommand::React {
                at,
                message,
                emoji,
                now,
            },
    } = pending.command(
        ambre_bus::Emoji::from("\u{1F680}"),
        Instant::<Authored>::new(9),
    )
    else {
        panic!("a pick reacts to the message");
    };
    assert_eq!(
        (channel_id, at, message, emoji.as_str(), now),
        (
            target.channel,
            MessageAt::Segment(segment),
            target.message,
            "\u{1F680}",
            Instant::<Authored>::new(9)
        )
    );
}

/// Each verb of the call has one command, and that command names the verb back. The
/// palette then runs what the icon runs (`MURMURE-730`, `MURMURE-731`).
#[test]
fn each_call_command_names_one_verb_and_back() {
    let channel = Id::<Channel>::mint();
    let verbs = [
        CallVerb::Start(channel),
        CallVerb::Mute,
        CallVerb::Unmute,
        CallVerb::CameraOn,
        CallVerb::CameraOff,
        CallVerb::ShareScreen,
        CallVerb::StopSharing,
        CallVerb::Fill,
        CallVerb::Shrink,
        CallVerb::Participants,
        CallVerb::Devices,
        CallVerb::PreviousPage,
        CallVerb::NextPage,
        CallVerb::BackToCall,
        CallVerb::HangUp,
        CallVerb::Accept,
        CallVerb::Decline,
    ];
    for verb in verbs {
        let command = call_command(verb);
        assert!(
            ambre_commands::find(COMMANDS, command.id).is_some(),
            "{verb:?}"
        );
        assert_eq!(call_verb(command.id, Some(channel)), Some(verb));
    }
    assert_eq!(
        call_verb(START_CALL, None),
        None,
        "no channel shown, no start"
    );
    assert_eq!(
        call_verb(PIN, Some(channel)),
        None,
        "a pin needs a participant"
    );
    assert_eq!(call_verb(UNPIN, Some(channel)), None);
    assert!(ambre_commands::find(COMMANDS, PIN).is_some());
    assert!(ambre_commands::find(COMMANDS, UNPIN).is_some());
}

/// Each command is described once, with a title in every locale, a
/// group, no blank icon and no chord another command holds.
/// Every shortcut is therefore one command of the table (`MURMURE-170`).
#[test]
fn the_table_has_no_defect() {
    assert_eq!(ambre_commands::table_defects(COMMANDS), []);
    let mut keymap = Keymap::new();
    bind_keys(&mut keymap);
    let bound = COMMANDS.iter().flat_map(|c| c.keybindings).count();
    assert_eq!(keymap.len().get() as usize, bound);
}

/// The list holds each chord of the table where it acts anywhere, then
/// each key of a conversation where its region takes it (`MURMURE-540`).
#[test]
fn the_key_list_holds_every_chord_and_every_key_of_a_conversation() {
    let list = key_list(&Locale::En);
    let chords = COMMANDS.iter().flat_map(|c| c.keybindings).count();
    assert_eq!(list.len(), chords + REGION_KEYS.len());
    let palette = KeyRow {
        keys: KeyBinding::primary(KeyChar::K),
        action: "Command palette".to_owned(),
        place: KeyPlace::Anywhere,
    };
    assert_eq!(list[0], palette);
    let (anywhere, region) = list.split_at(chords);
    assert!(anywhere.iter().all(|row| row.place == KeyPlace::Anywhere));
    assert!(region.iter().all(|row| row.place != KeyPlace::Anywhere));
    let also = KeyRow {
        keys: KeyBinding::new(ModifierKeys::ALT, Key::Enter),
        action: "Also send the reply to the channel".to_owned(),
        place: KeyPlace::ThreadComposer,
    };
    assert!(region.contains(&also), "the chord of the box");
    assert_eq!(also.keys.to_string(), "Alt+Enter");
    assert!(ambre_commands::find(COMMANDS, KEYS).is_some());
}

/// The shell resolves its chords before a region sees a key. A key of a
/// conversation that a chord held would never reach it (`MURMURE-541`).
#[test]
fn no_key_of_a_conversation_is_a_chord_of_the_table() {
    let mut keymap = Keymap::new();
    bind_keys(&mut keymap);
    for key in REGION_KEYS {
        assert_eq!(keymap.resolve(key.keys), None, "{}", key.keys);
    }
}

/// No chord of the table is one the browser services. Those are the
/// clipboard chords, modern and legacy, and the undo and redo chords.
/// Nor is it one the browser keeps from the page, such as the tab chords
/// or the task manager of Chrome (`MURMURE-171`).
#[test]
fn no_chord_is_one_the_browser_services() {
    let reserved = [
        KeyBinding::shift(Key::Escape),
        KeyBinding::primary(KeyChar::W),
        KeyBinding::primary(KeyChar::T),
        KeyBinding::primary(KeyChar::N),
        KeyBinding::primary_shift(KeyChar::W),
        KeyBinding::primary_shift(KeyChar::T),
        KeyBinding::primary_shift(KeyChar::N),
        KeyBinding::new(ModifierKeys::PRIMARY, Key::Tab),
    ];
    let serviced: Vec<KeyBinding> = [
        shared::CUT_CHORDS,
        shared::COPY_CHORDS,
        shared::PASTE_CHORDS,
        shared::PASTE_PLAIN_CHORDS,
        shared::UNDO_CHORDS,
        shared::REDO_CHORDS,
        &reserved,
    ]
    .concat();
    for command in COMMANDS {
        for chord in command.keybindings {
            assert!(
                !serviced.contains(chord),
                "{} takes {chord}",
                command.id.as_str()
            );
        }
    }
}
