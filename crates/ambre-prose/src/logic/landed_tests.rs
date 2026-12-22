use super::*;
use crate::message::{DocChar, EditMode, ProseCommand};
use ambre_core::id::User;
use ambre_core::index::Span;
use ambre_core::{Authored, Instant};

const ALICE: Id<User> = Id::from_bytes([1; 16]);
const CAROL: Id<User> = Id::from_bytes([3; 16]);

fn signed_in(peer: u64, user: Id<User>, name: &str) -> ProseState {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(peer)).expect("a document");
    state.set_user_id(user);
    state.set_display_name(
        ambre_core::Validated::<ambre_core::DisplayName>::parse(name).expect("a name"),
    );
    state
}

/// The document Alice saved: "Hello" with a thread of two replies, then
/// " world" as a suggestion.
fn reviewed_by_alice() -> ProseState {
    let mut alice = signed_in(1, ALICE, "Alice");
    let block_id = alice.root_blocks()[0];
    alice.handle_command(ProseCommand::InsertText {
        block_id,
        pos: Pos::<DocChar>::ZERO,
        text: "Hello".to_owned(),
    });
    alice.handle_command(ProseCommand::AddComment {
        block_id,
        range: Span::<DocChar>::new(Pos::<DocChar>::ZERO, Pos::<DocChar>::new(5)),
        text: "Net or gross?".to_owned(),
        now: Instant::<Authored>::new(10),
    });
    let comment_id = alice.comments()[0].comment_id;
    alice.handle_command(ProseCommand::ReplyToComment {
        comment_id,
        text: "Net.".to_owned(),
        now: Instant::<Authored>::new(20),
    });
    alice.handle_command(ProseCommand::EnableTrackChanges {
        mode: EditMode::Suggesting,
    });
    alice.handle_command(ProseCommand::InsertText {
        block_id,
        pos: Pos::<DocChar>::new(5),
        text: " world".to_owned(),
    });
    alice
}

/// `DOCFILE-024`: Carol opens the file Alice saved. The replies and the
/// suggestion show, in their order, under the name the file gives and as
/// Carol's writes. No undo takes them back, and no delta is owed for them.
#[test]
fn the_review_of_an_opened_file_shows_under_its_names_as_the_openers() {
    let alice = reviewed_by_alice();
    let (threads, suggestions) = (alice.comments(), alice.suggestions());
    let mut carol = signed_in(3, CAROL, "Carol");
    carol
        .import_snapshot(&alice.export_snapshot())
        .expect("the file imports");
    carol.claim_landed_review();

    let mut expected = threads;
    for reply in &mut expected[0].replies {
        reply.user_id = CAROL;
    }
    assert_eq!(expected[0].replies.len(), 2);
    assert_eq!(carol.comments(), expected);
    let mut expected = suggestions;
    expected[0].user_id = CAROL;
    assert_eq!(carol.suggestions(), expected);

    assert_eq!(carol.last_exported_vv, carol.doc.oplog_vv());
    carol.handle_command(ProseCommand::Undo);
    assert_eq!(carol.comments()[0].replies.len(), 2);
}

/// `DOCFILE-024`: the claim writes nothing over what binds already, so a
/// second one changes nothing.
#[test]
fn a_claimed_review_is_not_claimed_again() {
    let mut alice = reviewed_by_alice();
    let before = alice.doc.oplog_vv();
    alice.claim_landed_review();
    assert_eq!(alice.doc.oplog_vv(), before);
}
