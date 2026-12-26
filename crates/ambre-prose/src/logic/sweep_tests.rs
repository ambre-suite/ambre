use super::*;
use crate::logic::outcome::tree_id;
use crate::message::DocChar;
use crate::message::{BlockId, BlockInit, CursorPosition, ProseCommand};
use ambre_core::FixedBytes;
use ambre_core::authorship::PeerEntry;
use ambre_core::id::{Id, User};
use ambre_core::index::Pos;

/// Bob's user.
const BOB: Id<User> = Id::from_bytes([2; 16]);

/// Alice on one document, and Bob on the same one under a session the
/// registry ties to his user. Bob adds a block and hides it, and Alice
/// reads both writes.
fn bob_hid_a_block() -> (ProseState, ProseState, BlockId) {
    let mut alice = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    let mut bob = ProseState::with_peer(ambre_core::PeerId::new(2)).expect("a document is built");
    bob.import_snapshot(&alice.export_snapshot())
        .expect("the seed imports");
    let entry = PeerEntry {
        user: BOB,
        nonce: FixedBytes::from_array([9; 16]),
        signature: FixedBytes::from_array([0; 64]),
    };
    assert!(bob.adopt_session(ambre_core::PeerId::new(22), entry));
    let first = bob.root_blocks()[0];
    bob.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(first),
        init: BlockInit::Paragraph,
        style_id: None,
    });
    let hidden = bob.root_blocks()[1];
    bob.handle_command(ProseCommand::InsertText {
        block_id: hidden,
        pos: Pos::<DocChar>::ZERO,
        text: "gone".to_owned(),
    });
    bob.handle_command(ProseCommand::DeleteBlock { block_id: hidden });
    alice
        .import_snapshot(&bob.export_snapshot())
        .expect("Bob's writes import");
    (alice, bob, hidden)
}

/// Whether the block's node is still in the tree, hidden or not.
fn kept(state: &ProseState, block: BlockId) -> bool {
    let tree = document::blocks(state.document());
    tree.is_node_deleted(&tree_id(block)) == Ok(false)
}

#[test]
fn a_block_hidden_by_a_session_that_ended_is_removed_for_good() {
    let (mut alice, mut bob, hidden) = bob_hid_a_block();
    let delta = alice.sweep_hidden().update.expect("the removal travels");

    assert!(!kept(&alice, hidden));
    assert_eq!(
        document::get_block_text(alice.document(), &tree_id(hidden)).to_string(),
        "",
        "the body goes with the node"
    );
    bob.apply_remote(&delta);
    assert!(!kept(&bob, hidden), "every peer reads the removal");
    assert!(
        alice.sweep_hidden().update.is_none(),
        "a second pass writes nothing"
    );
}

#[test]
fn a_block_hidden_by_a_running_session_stays() {
    let (mut alice, mut bob, hidden) = bob_hid_a_block();
    // Bob's own pass: the session that hid the block is his.
    assert!(bob.sweep_hidden().update.is_none());
    assert!(kept(&bob, hidden));

    // Alice holds Bob's caret, so his session runs.
    let first = bob.root_blocks()[0];
    let frame = bob
        .handle_command(ProseCommand::UpdateCursor {
            pos: CursorPosition {
                block_id: first,
                offset: Pos::<DocChar>::ZERO,
                anchor: None,
            },
            told: crate::message::CaretAudience::Peers,
        })
        .ephemeral
        .expect("a frame");
    alice.apply_ephemeral(BOB, &frame);
    assert!(alice.sweep_hidden().update.is_none());
    assert!(kept(&alice, hidden));

    // Bob can still undo, and the block comes back.
    bob.handle_command(ProseCommand::Undo);
    assert!(bob.root_blocks().contains(&hidden));
}

#[test]
fn a_silent_session_runs_once_it_has_announced_itself() {
    let (mut alice, mut bob, hidden) = bob_hid_a_block();
    // Bob never moved his caret: his announce still reaches Alice.
    let hello = bob.announce().expect("a frame");
    alice.apply_ephemeral(BOB, &hello);
    assert!(alice.sweep_hidden().update.is_none());
    assert!(kept(&alice, hidden));

    // A caret Alice cannot place still says the session runs.
    let first = bob.root_blocks()[0];
    bob.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(first),
        init: BlockInit::Paragraph,
        style_id: None,
    });
    let unseen = bob.root_blocks()[1];
    let frame = bob
        .handle_command(ProseCommand::UpdateCursor {
            pos: CursorPosition {
                block_id: unseen,
                offset: Pos::<DocChar>::ZERO,
                anchor: None,
            },
            told: crate::message::CaretAudience::Peers,
        })
        .ephemeral
        .expect("a frame");
    alice.apply_ephemeral(BOB, &frame);
    assert!(alice.presence_of(BOB).is_none());
    assert!(alice.sweep_hidden().update.is_none());
}

#[test]
fn a_newcomer_is_answered_once() {
    let (mut alice, mut bob, _) = bob_hid_a_block();
    assert!(alice.take_greeting().is_none(), "no one has joined yet");
    let hello = bob.announce().expect("a frame");
    alice.apply_ephemeral(BOB, &hello);
    let answer = alice.take_greeting().expect("Alice answers Bob");
    assert!(alice.take_greeting().is_none(), "once");

    alice.apply_ephemeral(BOB, &hello);
    assert!(alice.take_greeting().is_none(), "Bob is no newcomer now");
    bob.apply_ephemeral(Id::from_bytes([1; 16]), &answer);
    assert!(bob.take_greeting().is_some(), "Bob answers in turn");
}

#[test]
fn a_session_whose_user_left_has_ended() {
    let (mut alice, mut bob, hidden) = bob_hid_a_block();
    let hello = bob.announce().expect("a frame");
    alice.apply_ephemeral(BOB, &hello);
    alice.drop_presence(BOB);
    assert!(alice.sweep_hidden().update.is_some());
    assert!(!kept(&alice, hidden));
}

#[test]
fn the_removal_is_no_step_of_the_undo_stack() {
    let (mut alice, _bob, hidden) = bob_hid_a_block();
    alice.sweep_hidden();
    alice.handle_command(ProseCommand::Undo);
    assert!(!kept(&alice, hidden));
}
