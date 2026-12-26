//! The author a reader shows for a message and a reaction (`TOILE-FEAT-115`,
//! `TOILE-FEAT-116`, audit `W442`). It is the user the writer resolves to,
//! never the field the writer fills.

use super::*;
use crate::logic::command::{Reaction, ReactionKind, ToileCommand};
use ambre_core::id::Element;
use loro::{ExportMode, LoroDoc, LoroMovableList};

/// A board signed in as `user`.
fn board(user: Id<User>) -> ToileState {
    let mut state = ToileState::new();
    state.set_user_id(user);
    state
}

/// `to` takes the whole board `from` holds. Each then resolves the other's
/// PeerID to its user, as the Logic thread does for each signed delta it
/// accepts (`AUTHOR-039`).
fn join(from: &mut ToileState, to: &mut ToileState) {
    to.apply_remote_snapshot(&from.export_snapshot());
    let nonce = ambre_core::FixedBytes::<ambre_core::SessionNonce>::from_array([0; 16]);
    to.admit_signer(
        ambre_core::PeerId::new(from.doc.peer_id()),
        from.my_user_id,
        nonce,
    );
    from.admit_signer(
        ambre_core::PeerId::new(to.doc.peer_id()),
        to.my_user_id,
        nonce,
    );
}

/// What `writer` writes straight into its document, as a peer running other
/// code would, sent to `reader` as one delta.
fn forge(writer: &mut ToileState, reader: &mut ToileState, write: impl FnOnce(&LoroDoc)) {
    let before = writer.doc.oplog_vv();
    write(&writer.doc);
    writer.doc.commit();
    let delta = writer
        .doc
        .export(ExportMode::updates(&before))
        .expect("an export");
    reader.apply_remote(&ambre_core::Payload::<ambre_core::DeltaBytes>::new(delta));
}

/// The message list of the one thread of `doc`.
fn messages(doc: &LoroDoc) -> LoroMovableList {
    let LoroValue::Map(threads) = doc.get_map(Root::Comments.as_str()).get_deep_value() else {
        panic!("a comments map");
    };
    let id = threads.keys().next().expect("a thread").clone();
    doc.get_map(Root::Comments.as_str())
        .get(&id)
        .and_then(|thread| thread.into_container().ok()?.into_map().ok())
        .and_then(|thread| thread.get(ThreadKey::Messages.as_str()))
        .and_then(|list| list.into_container().ok()?.into_movable_list().ok())
        .expect("a message list")
}

/// The authors and bodies of the one thread of `state`, as its panel reads
/// them.
fn shown(state: &ToileState) -> Vec<(Id<User>, String)> {
    let id = state.comment_thread_ids().pop().expect("a thread");
    state
        .comment_thread(&id)
        .expect("the thread reads")
        .messages
        .into_iter()
        .map(|m| (m.author, m.body))
        .collect()
}

/// Alice opens a thread, and Bob and Mallory hold her board.
fn thread_of_alice() -> (ToileState, ToileState, ToileState, [Id<User>; 3]) {
    let users = [Id::<User>::mint(), Id::<User>::mint(), Id::<User>::mint()];
    let mut alice = board(users[0]);
    alice.handle_command(ToileCommand::CreateComment {
        anchor: CommentAnchor::Point(kurbo::Point::new(0.0, 0.0)),
        body: "ship it".to_owned(),
        ts: Instant::<Authored>::new(0),
    });
    let mut bob = board(users[1]);
    join(&mut alice, &mut bob);
    let mut mallory = board(users[2]);
    join(&mut alice, &mut mallory);
    join(&mut mallory, &mut bob);
    (alice, bob, mallory, users)
}

/// `TOILE-FEAT-115`: a message Mallory writes under Alice's identifier reads
/// as no one's, and Alice's own message still reads as hers.
#[test]
fn a_message_under_the_name_of_another_member_is_shown_under_no_one() {
    let (_alice, mut bob, mut mallory, [alice_id, ..]) = thread_of_alice();
    forge(&mut mallory, &mut bob, |doc| {
        let map = messages(doc)
            .push_container(LoroMap::new())
            .expect("a message map");
        map.insert(MessageKey::Author.as_str(), alice_id.to_string())
            .expect("an author");
        map.insert_container(MessageKey::Body.as_str(), LoroText::new())
            .expect("a body")
            .insert(0, "I approve")
            .expect("a text");
    });
    assert_eq!(shown(&bob), vec![(alice_id, "ship it".to_owned())]);
}

/// `TOILE-FEAT-115`: once Mallory types inside Alice's message, or rewrites
/// its author or its edited mark, the message reads as no one's.
#[test]
fn a_message_another_member_wrote_inside_is_shown_under_no_one() {
    for forged in [MessageKey::Author, MessageKey::Body, MessageKey::Edited] {
        let (_alice, mut bob, mut mallory, [_, _, mallory_id]) = thread_of_alice();
        forge(&mut mallory, &mut bob, |doc| {
            let Some(loro::ValueOrContainer::Container(loro::Container::Map(map))) =
                messages(doc).get(0)
            else {
                panic!("Alice's message");
            };
            if forged == MessageKey::Author {
                map.insert(MessageKey::Author.as_str(), mallory_id.to_string())
                    .expect("an author");
            } else if forged == MessageKey::Edited {
                map.insert(MessageKey::Edited.as_str(), 9_i64)
                    .expect("a mark");
            } else {
                let Some(loro::ValueOrContainer::Container(loro::Container::Text(body))) =
                    map.get(MessageKey::Body.as_str())
                else {
                    panic!("a text body");
                };
                body.insert(0, "do not ").expect("a text");
            }
        });
        assert!(shown(&bob).is_empty(), "a rewritten message kept a name");
    }
}

/// `TOILE-FEAT-116`: a reaction Mallory writes under Alice's key counts for
/// no one, and reads as no reaction of Alice.
#[test]
fn a_reaction_under_the_key_of_another_member_counts_for_no_one() {
    let users = [Id::<User>::mint(), Id::<User>::mint()];
    let mut alice = board(users[0]);
    let out = alice.handle_command(ToileCommand::CreateElement {
        kind: crate::logic::document::values::ElementKind::Sticky,
        at: kurbo::Point::ZERO,
        size: kurbo::Size::new(80.0, 80.0),
        content: crate::logic::command::InitContent::Text("target".into()),
        fill: None,
        correlate: None,
    });
    let target: Id<Element> = out
        .display
        .iter()
        .find_map(|e| match e {
            ToileEvent::ElementCreated { id, .. } => Some(id.clone()),
            _ => None,
        })
        .expect("a created element");
    let mut mallory = board(users[1]);
    join(&mut alice, &mut mallory);
    let vote = ReactionKind::Vote(crate::message::VoteWeight::new(1));
    let reaction = Reaction {
        kind: vote.clone(),
        ts: Instant::<Authored>::new(0),
    };
    let key = super::super::names::ReactionKey::of(&target, &users[0], &vote);
    let bytes = postcard::to_allocvec(&reaction).expect("a reaction");
    forge(&mut mallory, &mut alice, |doc| {
        doc.get_map(Root::Reactions.as_str())
            .insert(key.as_str(), bytes)
            .expect("an entry");
    });
    assert_eq!(alice.reaction_counts(&target).vote_count.get(), 0);

    // The bytes under her key are the ones her own vote writes. The vote
    // still counts, and Mallory reads it as hers.
    let update = alice
        .handle_command(ToileCommand::ToggleReaction {
            targets: vec![target.clone()],
            kind: vote,
        })
        .update
        .expect("her vote is written");
    assert_eq!(alice.reaction_counts(&target).vote_count.get(), 1);
    mallory.apply_remote(&update);
    assert_eq!(mallory.reaction_counts(&target).vote_count.get(), 1);
}
