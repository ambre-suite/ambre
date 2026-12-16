//! The files a message or a reply carries against their contract rows
//! (`features/ambre-spec-murmure-attachments.md`).

use crate::Receipt;
use crate::message::{Attachment, MessageAt, MessageDraft, MessageView, MurmureEvent, ReplyEcho};
use ambre_bus::{Authored, ContentHash, Instant, MediaType, Octets};
use ambre_core::Count;
use ambre_core::Validated;
use ambre_core::id::{Channel, Document, Id, Message, User};
use ambre_core::{Payload, PeerEntryBytes};

use crate::{ChannelState, ChannelType, MurmureError, Opening, OpeningChannel};

const NOW: Instant<Authored> = Instant::<Authored>::new(1_700_000_000_000);

fn file(hex: char, name: &str) -> Attachment {
    Attachment {
        media_ref: Validated::<ContentHash>::parse(hex.to_string().repeat(64)).expect("an address"),
        name: name.to_owned(),
        media_type: MediaType::new("image/png".to_owned()),
        size: Count::<Octets>::new(4_096),
    }
}

fn plain(text: &str) -> MessageDraft {
    MessageDraft {
        text: text.to_owned(),
        mentions: Vec::new(),
        styles: Vec::new(),
    }
}

fn channel() -> ChannelState {
    ChannelState::create(Id::<Channel>::mint(), ChannelType::Public, None, NOW)
        .expect("create")
        .identify()
}

/// Another member opening `state`'s channel from its snapshots.
fn open_from(state: &ChannelState) -> ChannelState {
    let meta_id = state.meta_id();
    let active = state.active_id().document_id();
    let mut opening = OpeningChannel::new(state.channel_id(), meta_id);
    let meta = state.snapshot(meta_id.document_id()).expect("meta");
    assert_eq!(
        opening.receive(meta_id.document_id(), (&meta).into()),
        Receipt::Kept
    );
    assert!(matches!(
        opening.ready(meta_id.document_id()),
        Ok(Opening::OpenSegments(_))
    ));
    let segment = state.snapshot(active).expect("segment");
    assert_eq!(opening.receive(active, (&segment).into()), Receipt::Kept);
    match opening.ready(active) {
        Ok(Opening::Open(state)) => *state,
        other => panic!("the channel opens: {other:?}"),
    }
}

/// `MURMURE-134`: a file travels as its address, its name, its type and its
/// size, and reads back whole once another member opens the segment. No byte
/// of the file is in the delta.
#[test]
fn a_file_travels_by_its_address_and_reads_back_whole() {
    let mut state = channel();
    let alice = Id::<User>::mint();
    let files = [file('a', "plan.png"), file('b', "map.png")];
    let sent = state
        .send_attached(&plain(""), &files, alice, NOW)
        .expect("send");
    let MurmureEvent::Messages { messages, .. } = &sent.event else {
        panic!("a send shows its message");
    };
    assert_eq!(messages[0].attachments, files);
    let read = open_from(&state).messages(state.active_id()).expect("held");
    assert_eq!(read[0].attachments, files);
    // The delta names the address, never what the file holds.
    let delta = String::from_utf8_lossy(sent.delta.as_bytes());
    assert!(delta.contains(files[0].media_ref.as_str()));
}

/// A file with no name is refused before anything is written.
#[test]
fn a_file_with_no_name_writes_nothing() {
    let mut state = channel();
    let refused = state.send_attached(&plain("hi"), &[file('a', " ")], Id::<User>::mint(), NOW);
    assert_eq!(refused.err(), Some(MurmureError::BadAttachment));
    assert!(state.messages(state.active_id()).expect("held").is_empty());
}

/// A deleted message carries no file, and its list leaves the document.
#[test]
fn a_deleted_message_carries_no_file() {
    let mut state = channel();
    let alice = Id::<User>::mint();
    state
        .send_attached(&plain("x"), &[file('a', "a.png")], alice, NOW)
        .expect("send");
    let segment = state.active_id();
    let id = state.messages(segment).expect("held")[0].id;
    state.delete(segment, id, alice).expect("delete");
    let read = &state.messages(segment).expect("held")[0];
    assert_eq!(read.deleted, crate::message::Deletion::Deleted);
    assert!(read.attachments.is_empty());
}

/// `MURMURE-240`: the delete of a message names each of its files once, but
/// none another live message of its author still carries. Another author's
/// message, or a deleted one, names nothing.
#[test]
fn a_delete_names_the_files_no_other_own_message_carries() {
    let mut state = channel();
    let alice = Id::<User>::mint();
    let bob = Id::<User>::mint();
    let (a, b, c) = (file('a', "a.png"), file('b', "b.png"), file('c', "c.png"));
    state
        .send_attached(&plain("1"), &[a.clone(), b.clone(), a.clone()], alice, NOW)
        .expect("send");
    state
        .send_attached(&plain("2"), std::slice::from_ref(&b), alice, NOW)
        .expect("send");
    state
        .send_attached(&plain("3"), std::slice::from_ref(&c), bob, NOW)
        .expect("send");
    let segment = state.active_id();
    let ids: Vec<_> = state
        .messages(segment)
        .expect("held")
        .iter()
        .map(|m| m.id)
        .collect();
    assert_eq!(state.erasable(segment, ids[0], alice), [a.media_ref]);
    assert!(state.erasable(segment, ids[2], alice).is_empty(), "Bob's");
    assert_eq!(state.erasable(segment, ids[2], bob), [c.media_ref]);
    state.delete(segment, ids[0], alice).expect("delete");
    assert!(state.erasable(segment, ids[0], alice).is_empty(), "deleted");
    assert_eq!(state.erasable(segment, ids[1], alice), [b.media_ref]);
}

/// `MURMURE-240`: the files of another author's message are never named for
/// erasure, even when no message of the asking author carries them.
#[test]
fn a_message_of_another_author_names_no_file_to_erase() {
    let mut state = channel();
    let (alice, bob) = (Id::<User>::mint(), Id::<User>::mint());
    let (a, c) = (file('a', "a.png"), file('c', "c.png"));
    state
        .send_attached(&plain("1"), std::slice::from_ref(&c), bob, NOW)
        .expect("send");
    state
        .send_attached(&plain("2"), std::slice::from_ref(&a), alice, NOW)
        .expect("send");
    let segment = state.active_id();
    let bobs = state.messages(segment).expect("held")[0].id;
    assert!(state.erasable(segment, bobs, alice).is_empty());
    assert_eq!(state.erasable(segment, bobs, bob), [c.media_ref]);
}

/// `root`'s thread in `state`, created, its PeerID landed and linked, so it
/// takes replies.
fn thread_of(state: &mut ChannelState, root: Id<Message>) -> Id<Document> {
    let crate::ThreadTarget::Create(thread) = state.reply_target(root, NOW).expect("target") else {
        panic!("a root with no thread creates one");
    };
    let peer = crate::logic::session::next_peer();
    state
        .adopt_session(
            thread,
            peer,
            Payload::<PeerEntryBytes>::new(peer.get().to_le_bytes().to_vec()),
        )
        .expect("adopt");
    state
        .thread_linked(state.active_id(), root, thread, None)
        .expect("link");
    thread
}

/// The replies `state` holds in `thread`.
fn replies(state: &ChannelState, thread: Id<Document>) -> Vec<MessageView> {
    match state.thread_view(thread) {
        Some(MurmureEvent::ThreadMessages { messages, .. }) => messages,
        other => panic!("the thread's replies: {other:?}"),
    }
}

/// `MURMURE-857`, `MURMURE-858`, `MURMURE-861`: a reply carries its files by their
/// addresses, as a message does, and its copy to the channel carries the
/// same files. No byte of a file is in the delta, and a file with no name
/// writes nothing.
#[test]
fn a_reply_and_its_copy_carry_their_files_by_their_address() {
    let mut state = channel();
    let alice = Id::<User>::mint();
    state.send(&plain("root"), alice, NOW).expect("send");
    let segment = state.active_id();
    let root = state.messages(segment).expect("held")[0].id;
    let thread = thread_of(&mut state, root);
    let refused = state.reply_attached(
        root,
        &plain("x"),
        &[file('a', " ")],
        alice,
        NOW,
        ReplyEcho::AlsoInChannel,
    );
    assert_eq!(refused.err(), Some(MurmureError::BadAttachment));
    assert!(replies(&state, thread).is_empty(), "nothing written");
    assert_eq!(state.messages(segment).expect("held").len(), 1, "no copy");

    let files = [file('a', "plan.png"), file('b', "map.png")];
    let replied = state
        .reply_attached(
            root,
            &plain("see"),
            &files,
            alice,
            NOW,
            ReplyEcho::AlsoInChannel,
        )
        .expect("reply");
    assert_eq!(replies(&state, thread)[0].attachments, files);
    let copy = &state.messages(segment).expect("held")[1];
    assert_eq!(
        (copy.also_in_thread, copy.attachments.as_slice()),
        (Some(thread), &files[..])
    );
    // The delta names the address, never what the file holds.
    let delta = String::from_utf8_lossy(replied.reply.delta.as_bytes());
    assert!(delta.contains(files[0].media_ref.as_str()));
}

/// `MURMURE-859`: the delete of a reply names each file no other live
/// message or reply of its author carries. A reply and its copy keep their
/// files until the last of the two goes. A reply keeps the file of a
/// message of the channel.
#[test]
fn a_delete_of_a_reply_names_the_files_no_other_own_message_carries() {
    let mut state = channel();
    let alice = Id::<User>::mint();
    let (a, b) = (file('a', "a.png"), file('b', "b.png"));
    state.send(&plain("root"), alice, NOW).expect("send");
    let segment = state.active_id();
    let root = state.messages(segment).expect("held")[0].id;
    let thread = thread_of(&mut state, root);
    state
        .reply_attached(
            root,
            &plain("both"),
            std::slice::from_ref(&a),
            alice,
            NOW,
            ReplyEcho::AlsoInChannel,
        )
        .expect("reply");
    state
        .reply_attached(
            root,
            &plain("alone"),
            std::slice::from_ref(&b),
            alice,
            NOW,
            ReplyEcho::ThreadOnly,
        )
        .expect("reply");
    state
        .send_attached(&plain("again"), std::slice::from_ref(&b), alice, NOW)
        .expect("send");
    let held = replies(&state, thread);
    let (both, alone) = (held[0].id, held[1].id);
    let messages = state.messages(segment).expect("held");
    let (copy, again) = (messages[1].id, messages[2].id);
    let at = MessageAt::Thread(root);

    assert!(
        state.erasable(at, both, alice).is_empty(),
        "its copy keeps it"
    );
    assert!(state.erasable(segment, copy, alice).is_empty(), "its reply");
    assert!(
        state.erasable(at, alone, alice).is_empty(),
        "the message keeps it"
    );
    assert!(
        state.erasable(segment, again, alice).is_empty(),
        "the reply"
    );
    state.delete(at, both, alice).expect("delete");
    assert!(state.erasable(at, both, alice).is_empty(), "deleted");
    assert_eq!(state.erasable(segment, copy, alice), [a.media_ref]);
    state.delete(segment, again, alice).expect("delete");
    assert_eq!(state.erasable(at, alone, alice), [b.media_ref]);
    assert!(
        state.erasable(at, alone, Id::<User>::mint()).is_empty(),
        "another author"
    );
}

/// `MURMURE-875`, audit `W474`: a message a peer wrote with more attachments
/// than the bound is read with the first ones alone. Each viewer fetches and
/// decodes no more pictures than the bound for one row.
#[test]
fn a_message_is_read_with_its_first_attachments_up_to_the_bound() {
    let doc = loro::LoroDoc::new();
    let message = crate::logic::document::schema::Fields::<
        crate::logic::document::schema::MessageKey,
    >::new(doc.get_map("message"));
    let bound =
        usize::try_from(crate::logic::attachment::MESSAGE_MAX_ATTACHMENTS.get()).expect("fits");
    let files: Vec<Attachment> = (0..bound + 8).map(|_| file('a', "pic.png")).collect();
    crate::logic::attachment::write(&message, &files).expect("the attachments");
    doc.commit();
    assert_eq!(crate::logic::attachment::read(&message).len(), bound);
    let few: Vec<Attachment> = (0..3).map(|_| file('b', "pic.png")).collect();
    let other =
        crate::logic::document::schema::Fields::<crate::logic::document::schema::MessageKey>::new(
            doc.get_map("other"),
        );
    crate::logic::attachment::write(&other, &few).expect("three attachments");
    doc.commit();
    assert_eq!(crate::logic::attachment::read(&other), few);
}
