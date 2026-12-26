use super::*;
use crate::logic::outcome::tree_id;
use crate::message::{BlockInit, CrossRefKind, DocChar, EditMode, ProseCommand};
use ambre_core::index::{Pos, Span};
use ambre_core::{Authored, DisplayName, FixedBytes, Instant, PeerId, Px, Size};

const ALICE: Id<User> = Id::from_bytes([1; 16]);
const CAROL: Id<User> = Id::from_bytes([3; 16]);

fn signed_in(peer: u64, user: Id<User>, name: &str) -> ProseState {
    let mut state = ProseState::with_peer(PeerId::new(peer)).expect("a document");
    state.set_user_id(user);
    state.set_display_name(Validated::<DisplayName>::parse(name).expect("a name"));
    state
}

fn type_at(state: &mut ProseState, block: usize, text: &str) {
    let block_id = state.root_blocks()[block];
    state.handle_command(ProseCommand::InsertText {
        block_id,
        pos: Pos::<DocChar>::ZERO,
        text: text.to_owned(),
    });
}

/// The copy Carol makes of `source`, which she reads.
fn copy_of(source: &ProseState, pictures: &Pictures) -> ProseState {
    let copy = signed_in(3, CAROL, "Carol");
    let mut read = ProseState::new().expect("a document");
    read.import_snapshot(&source.export_snapshot())
        .expect("this build reads it");
    let mut signers = source.signers.clone();
    signers.admit(
        source.peer,
        source.my_user_id,
        FixedBytes::from_array([0; 16]),
    );
    read.clean_for_copy(signers);
    read.write_copy(&copy.doc, CAROL, pictures)
        .expect("the copy is written");
    copy.doc.commit();
    copy
}

/// The document Alice wrote: "Hello" with a thread, and " world" suggested.
fn reviewed_by_alice() -> ProseState {
    let mut alice = signed_in(1, ALICE, "Alice");
    type_at(&mut alice, 0, "Hello");
    let block_id = alice.root_blocks()[0];
    alice.handle_command(ProseCommand::AddComment {
        block_id,
        range: Span::<DocChar>::new(Pos::<DocChar>::ZERO, Pos::<DocChar>::new(5)),
        text: "Net or gross?".to_owned(),
        now: Instant::<Authored>::new(10),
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

/// `DUP-004`: the thread and the suggestion are in the copy under the name of
/// Alice, and as writes of Carol, who copied them.
#[test]
fn the_review_keeps_its_names_and_binds_to_the_copier() {
    let alice = reviewed_by_alice();
    let copy = copy_of(&alice, &Pictures::default());

    let (threads, suggestions) = (copy.comments(), copy.suggestions());
    assert_eq!((threads.len(), suggestions.len()), (1, 1));
    let mut expected = alice.comments();
    assert_eq!(expected[0].replies[0].user_id, ALICE);
    expected[0].replies[0].user_id = CAROL;
    assert_eq!(threads[0].replies, expected[0].replies);
    let mut expected = alice.suggestions();
    expected[0].user_id = CAROL;
    expected[0].spans.clone_from(&suggestions[0].spans);
    assert_eq!(suggestions, expected);
}

/// `DUP-005`: a reply that binds to no user shows to nobody in the source, so
/// the copy does not hold it.
#[test]
fn an_unbound_review_stays_out_of_the_copy() {
    let alice = reviewed_by_alice();
    // Carol's device never learnt who holds the session of Alice.
    let mut carol = signed_in(9, CAROL, "Carol");
    carol
        .import_snapshot(&alice.export_snapshot())
        .expect("the document imports");
    let copy = copy_of(&carol, &Pictures::default());
    assert!(
        copy.comments()
            .iter()
            .all(|thread| thread.replies.is_empty())
    );
    assert!(copy.suggestions().is_empty());
    let bytes = copy.export_snapshot();
    assert!(!bytes.as_bytes().windows(5).any(|w| w == b"gross"));
}

/// `DUP-010`, `DUP-011`: the block an ended session hid is in no byte of the copy, and
/// the source still holds it.
#[test]
fn what_was_hidden_is_not_copied() {
    let mut alice = signed_in(1, ALICE, "Alice");
    let first = alice.root_blocks()[0];
    alice.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(first),
        init: BlockInit::Paragraph,
        style_id: None,
    });
    type_at(&mut alice, 1, "SECRETWORD");
    let hidden = alice.root_blocks()[1];
    alice.handle_command(ProseCommand::DeleteBlock { block_id: hidden });
    let before = alice.doc.oplog_vv();

    let copy = copy_of(&alice, &Pictures::default());
    let bytes = copy
        .doc
        .export(loro::ExportMode::all_updates())
        .expect("an export");
    assert!(!bytes.windows(10).any(|w| w == b"SECRETWORD"));
    assert_eq!(copy.root_blocks().len(), 1);
    assert_eq!(alice.doc.oplog_vv(), before, "the source is left as it is");
}

/// `DUP-003`: a reference names the block of the copy, not the one of the
/// source.
#[test]
fn a_reference_follows_its_target() {
    let mut alice = signed_in(1, ALICE, "Alice");
    let first = alice.root_blocks()[0];
    alice.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(first),
        init: BlockInit::Paragraph,
        style_id: None,
    });
    let target = alice.root_blocks()[1];
    alice.handle_command(ProseCommand::InsertCrossRef {
        block_id: first,
        pos: Pos::<DocChar>::ZERO,
        target_block_id: target,
        kind: CrossRefKind::PageNumber,
    });
    let named = |state: &ProseState| {
        document::get_block_text(&state.doc, &tree_id(state.root_blocks()[0]))
            .to_delta()
            .into_iter()
            .find_map(|run| match run {
                loro::TextDelta::Insert {
                    attributes: Some(marks),
                    ..
                } => marks
                    .get(crate::message::mark::MarkRoot::CrossRef.as_str())
                    .and_then(|value| value.as_string())
                    .and_then(|text| xref::decode(text)),
                _ => None,
            })
            .expect("a reference")
            .0
    };
    assert_eq!(named(&alice), tree_id(target));
    let copy = copy_of(&alice, &Pictures::default());
    assert_eq!(named(&copy), tree_id(copy.root_blocks()[1]));
    assert_ne!(named(&copy), named(&alice));
}

/// `DUP-008`: a picture is under the address it took in the copy, and the
/// address of the source is nowhere in it.
#[test]
fn a_picture_takes_its_new_address() {
    let [old, new] = ['a', 'b'].map(crate::logic::tests::hash_of);
    let mut alice = signed_in(1, ALICE, "Alice");
    let first = alice.root_blocks()[0];
    alice.handle_command(ProseCommand::InsertImage {
        parent_id: None,
        after_id: Some(first),
        content_hash: old.clone(),
        alt: Validated::new("a red square"),
        size: Size::new(Px::new(20.0), Px::new(10.0)),
    });
    assert_eq!(alice.picture_addresses(), std::slice::from_ref(&old));
    let mut pictures = Pictures::default();
    pictures.moved(old, new.clone());
    let copy = copy_of(&alice, &pictures);
    assert_eq!(copy.picture_addresses(), [new]);
}
