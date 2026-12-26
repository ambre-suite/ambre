use super::*;
use crate::logic::ProseState;
use crate::message::ProseCommand;

fn a_user(byte: u8) -> Id<User> {
    Id::<User>::from_bytes([byte; 16])
}

#[test]
fn a_caret_is_never_written_to_the_document() {
    let mut state = ProseState::new().expect("a document is built");
    let block = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "hello".to_owned(),
    });
    let before = state.export_snapshot();
    let outcome = state.handle_command(ProseCommand::UpdateCursor {
        pos: CursorPosition {
            block_id: block,
            offset: Pos::<DocChar>::new(3),
            anchor: None,
        },
        told: crate::message::CaretAudience::Peers,
    });
    assert!(outcome.update.is_none());
    assert!(outcome.ephemeral.is_some());
    assert_eq!(state.export_snapshot().len(), before.len());
}

#[test]
fn a_caret_resolves_to_the_same_place_on_both_peers() {
    let mut alice = ProseState::new().expect("a document is built");
    let block = alice.root_blocks()[0];
    let seed = alice.export_snapshot();
    let mut bob = ProseState::new().expect("a document is built");
    bob.import_snapshot(&seed).expect("the seed imports");

    let hello = alice
        .handle_command(ProseCommand::InsertText {
            block_id: block,
            pos: Pos::<DocChar>::ZERO,
            text: "hello".to_owned(),
        })
        .update
        .expect("a delta");
    bob.apply_remote(&hello);

    let frame = alice
        .handle_command(ProseCommand::UpdateCursor {
            pos: CursorPosition {
                block_id: block,
                offset: Pos::<DocChar>::new(5),
                anchor: None,
            },
            told: crate::message::CaretAudience::Peers,
        })
        .ephemeral
        .expect("a frame");
    // Bob inserts in front of Alice's caret before he reads her frame. An
    // offset would name the wrong character; the cursor does not.
    let shove = bob
        .handle_command(ProseCommand::InsertText {
            block_id: block,
            pos: Pos::<DocChar>::ZERO,
            text: "oh ".to_owned(),
        })
        .update
        .expect("a delta");
    alice.apply_remote(&shove);
    bob.apply_ephemeral(a_user(1), &frame);
    let bob_view = bob.presence_of(a_user(1)).expect("Alice's caret");
    assert_eq!(bob_view.offset, Pos::<DocChar>::new(8));
}

/// `PRESENCE-017`, audit `P63`: Mallory sends a sample under the name of
/// Alice. Each caret the view is handed ends on the handle of the user
/// Sync resolved, so the two never read one label.
#[test]
fn a_peer_named_like_another_reads_its_own_handle() {
    let mut sender = ProseState::new().expect("a document is built");
    sender.set_display_name(
        ambre_core::Validated::<ambre_core::DisplayName>::parse("Alice").expect("a name"),
    );
    let block = sender.root_blocks()[0];
    let frame = sender
        .handle_command(ProseCommand::UpdateCursor {
            pos: CursorPosition {
                block_id: block,
                offset: Pos::<DocChar>::ZERO,
                anchor: None,
            },
            told: crate::message::CaretAudience::Peers,
        })
        .ephemeral
        .expect("a frame");
    let mut reader = ProseState::new().expect("a document is built");
    reader
        .import_snapshot(&sender.export_snapshot())
        .expect("the seed imports");
    let (alice, mallory) = (a_user(1), a_user(2));
    reader.apply_ephemeral(alice, &frame);
    let events = reader.apply_ephemeral(mallory, &frame);
    let labels: Vec<String> = events
        .iter()
        .flat_map(|e| match e {
            ProseEvent::RemoteCursors { cursors } => cursors.clone(),
            _ => Vec::new(),
        })
        .filter_map(|c| c.display_name.map(|n| n.as_str().to_owned()))
        .collect();
    let expected: Vec<String> = [alice, mallory]
        .iter()
        .map(|u| format!("Alice ({})", ambre_core::display_handle(u).as_str()))
        .collect();
    assert_eq!(labels.len(), 2);
    for label in expected {
        assert!(labels.contains(&label), "{label} missing from {labels:?}");
    }
}

#[test]
fn a_sample_naming_a_block_this_peer_does_not_hold_is_dropped() {
    let mut alice = ProseState::new().expect("a document is built");
    // A block Alice mints: the root paragraph is shared scaffolding, which
    // every peer holds (`PROSE-129`).
    let root = alice.root_blocks()[0];
    alice.handle_command(ProseCommand::SplitBlock {
        block_id: root,
        pos: Pos::<DocChar>::ZERO,
    });
    let block = alice
        .root_blocks()
        .into_iter()
        .find(|b| *b != root)
        .expect("the split mints a block");
    let frame = alice
        .handle_command(ProseCommand::UpdateCursor {
            pos: CursorPosition {
                block_id: block,
                offset: Pos::<DocChar>::ZERO,
                anchor: None,
            },
            told: crate::message::CaretAudience::Peers,
        })
        .ephemeral
        .expect("a frame");
    // A second document that never received Alice's block at all.
    let mut stranger = ProseState::new().expect("a document is built");
    stranger.apply_ephemeral(a_user(2), &frame);
    assert!(stranger.presence_of(a_user(2)).is_none());
}

#[test]
fn a_malformed_sample_is_dropped_rather_than_raised() {
    let mut state = ProseState::new().expect("a document is built");
    let events = state.apply_ephemeral(a_user(3), &vec![0xFF, 0x00].into());
    assert!(events.is_empty());
}

/// `PROSE-176`: a sample that arrives before the block it names draws no
/// caret, then draws it once the block lands.
#[test]
fn a_caret_shows_once_the_block_it_names_arrives() {
    let mut alice = ProseState::new().expect("a document is built");
    let mut bob = ProseState::new().expect("a document is built");
    let root = alice.root_blocks()[0];
    let split = alice.handle_command(ProseCommand::SplitBlock {
        block_id: root,
        pos: Pos::<DocChar>::ZERO,
    });
    let pos = CursorPosition {
        block_id: alice.root_blocks()[1],
        offset: Pos::<DocChar>::ZERO,
        anchor: None,
    };
    let sample = alice
        .handle_command(ProseCommand::UpdateCursor {
            pos,
            told: crate::message::CaretAudience::Peers,
        })
        .ephemeral
        .expect("a sample");
    bob.apply_ephemeral(a_user(1), &sample);
    assert_eq!(bob.presence_of(a_user(1)), None);
    let events = bob.apply_remote(&split.update.expect("the split travels"));
    assert_eq!(bob.presence_of(a_user(1)), Some(pos));
    assert!(
        events.iter().any(
            |event| matches!(event, ProseEvent::RemoteCursors { cursors } if cursors.len() == 1)
        )
    );
}

/// `PROSE-130`: a session that placed no caret says that it runs, and a peer
/// draws nothing for it.
#[test]
fn an_announced_session_draws_no_caret() {
    let mut alice = ProseState::new().expect("a document is built");
    let mut bob = ProseState::new().expect("a document is built");
    let hello = alice.announce().expect("a sample");
    let events = bob.apply_ephemeral(a_user(1), &hello);
    assert!(bob.is_live(&a_user(1)));
    assert!(matches!(
        &events[..],
        [ProseEvent::RemoteCursors { cursors }] if cursors.is_empty()
    ));

    // Once placed, the caret is what a newcomer is answered with.
    let pos = CursorPosition {
        block_id: alice.root_blocks()[0],
        offset: Pos::<DocChar>::ZERO,
        anchor: None,
    };
    alice.handle_command(ProseCommand::UpdateCursor {
        pos,
        told: crate::message::CaretAudience::Peers,
    });
    let hello = alice.announce().expect("a sample");
    bob.apply_ephemeral(a_user(1), &hello);
    assert_eq!(bob.presence_of(a_user(1)), Some(pos));
}
