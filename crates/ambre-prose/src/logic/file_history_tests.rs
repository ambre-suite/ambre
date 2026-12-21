use super::*;
use crate::message::{AuthorStanding, CommentReply, DocChar, ProseCommand};
use ambre_core::id::{Comment, Id, User};
use ambre_core::index::{self, Pos};
use ambre_core::{Authored, Instant};

const WRITER: Id<User> = Id::from_bytes([7; 16]);
const ALICE: Id<User> = Id::from_bytes([1; 16]);
const BOB: Id<User> = Id::from_bytes([2; 16]);

/// A document another user wrote, with one thread, as a `.ambre` file
/// carries it: no signer of this session vouches for its peer.
fn file_with_a_thread() -> ProseState {
    let mut writer = ProseState::with_peer(ambre_core::PeerId::new(7)).expect("a document");
    writer.set_user_id(WRITER);
    writer.set_display_name(
        ambre_core::Validated::<ambre_core::DisplayName>::parse("Writer").expect("a name"),
    );
    let block = writer.root_blocks()[0];
    writer.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "Net or gross".to_owned(),
    });
    writer.handle_command(ProseCommand::AddComment {
        block_id: block,
        range: index::Span::<DocChar>::new(Pos::<DocChar>::ZERO, Pos::<DocChar>::new(3)),
        text: "Is this net?".to_owned(),
        now: Instant::<Authored>::new(10),
    });
    writer
}

/// `reader`, signed in as `user`, opening the snapshot of `file`.
fn open(file: &ProseState, peer: u64, user: Id<User>) -> ProseState {
    let mut reader = ProseState::with_peer(ambre_core::PeerId::new(peer)).expect("a document");
    reader.set_user_id(user);
    reader
        .import_snapshot(&file.export_snapshot())
        .expect("the file imports");
    reader
}

fn replies(state: &ProseState) -> Vec<CommentReply> {
    state
        .comments()
        .into_iter()
        .flat_map(|thread| thread.replies)
        .collect()
}

fn thread_id(state: &ProseState) -> Id<Comment> {
    state.comments()[0].comment_id
}

/// `AUTHOR-045`: the reader who opened a file reads its replies under the
/// user and the name they store. Each is marked as not verified, once the
/// reader kept the history of the file. Before, as when the ask is lost, and
/// for every other reader of a copy, they stay hidden. The reader's own reply
/// stays verified.
#[test]
fn the_opener_of_a_file_reads_its_authors_as_not_verified() {
    let file = file_with_a_thread();
    let mut alice = open(&file, 9, ALICE);
    assert!(replies(&alice).is_empty(), "no signer vouches for the file");

    let kept = alice.handle_command(ProseCommand::KeepFileHistory);
    assert!(kept.update.is_some(), "the history goes out as a delta");
    let shown = replies(&alice);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].text, "Is this net?");
    assert_eq!(shown[0].user_id, WRITER);
    assert_eq!(shown[0].standing, AuthorStanding::Unverified);
    assert_eq!(shown[0].author.as_ref().map(|n| n.as_str()), Some("Writer"));

    alice.handle_command(ProseCommand::ReplyToComment {
        comment_id: thread_id(&alice),
        text: "Net.".to_owned(),
        now: Instant::<Authored>::new(20),
    });
    let shown = replies(&alice);
    assert_eq!(shown.len(), 2);
    assert_eq!(shown[1].standing, AuthorStanding::Verified);
    assert_eq!(shown[1].user_id, ALICE);

    // Bob reads Alice's copy: the history binds to Alice alone.
    let mut bob = open(&alice, 11, BOB);
    let nonce = ambre_core::FixedBytes::<ambre_core::SessionNonce>::from_array([0; 16]);
    bob.admit_signer(ambre_core::PeerId::new(9), Some(ALICE), nonce);
    let read = replies(&bob);
    assert_eq!(read.len(), 1, "Bob reads Alice's reply alone");
    assert_eq!(read[0].standing, AuthorStanding::Verified);
}
