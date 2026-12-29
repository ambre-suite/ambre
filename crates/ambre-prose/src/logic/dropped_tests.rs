use ambre_bus::RestEvent;
use ambre_bus::rest::Request;
use ambre_core::{Availability, ContentHash, PeerId, Seq, Validated};

use crate::logic::ProseState;
use crate::logic::outcome::ProseOutcome;
use crate::logic::pictures::tests::{record, refusal, uploaded, uploads};
use crate::logic::tests::{hash_of, history_of, png};
use crate::message::{BlockId, BlockInit, DropPlace, ProseCommand, ProseRefusal};
use crate::ui::tests::append;

/// A document of three paragraphs, the empty one it opens on first.
fn document() -> (ProseState, Vec<BlockId>) {
    let mut state = ProseState::with_peer(PeerId::new(1)).expect("a document");
    for text in ["one", "two"] {
        append(&mut state, BlockInit::Paragraph, text);
    }
    let blocks = state.root_blocks();
    (state, blocks)
}

/// Drop the files at `place`, and answer the requests that store them.
fn dropped(
    state: &mut ProseState,
    place: Option<DropPlace>,
    files: Vec<Vec<u8>>,
) -> (ProseOutcome, Vec<Seq<Request>>) {
    let outcome = state.handle_command(ProseCommand::InsertPictures {
        place,
        files: files.into_iter().map(ambre_core::Payload::new).collect(),
    });
    let stored = uploads(state).into_iter().map(|(id, _)| id).collect();
    (outcome, stored)
}

fn addresses(state: &ProseState) -> Vec<Option<Validated<ContentHash>>> {
    let blocks = state.root_blocks().into_iter();
    blocks
        .map(|block| state.image_record(&crate::logic::outcome::tree_id(block)))
        .map(|picture| picture.and_then(|picture| picture.address))
        .collect()
}

/// `PROSE-FEAT-494`: the pictures of a drop land in the order of the files, on
/// the side of the block named. The uploads may answer in another order. One
/// undo takes them all back, and the answer offers it (`UNDO-006`).
#[test]
fn the_pictures_of_a_drop_land_in_their_order_in_one_step() {
    let (a, b) = (hash_of('a'), hash_of('b'));
    let (first, second) = (Some(a.clone()), Some(b.clone()));
    let cases = [
        (DropPlace::Before as fn(_) -> _, 0, 0),
        (DropPlace::Before, 2, 2),
        (DropPlace::After, 1, 2),
        (DropPlace::After, 2, 3),
    ];
    for (side, block, at) in cases {
        let (mut state, blocks) = document();
        let files = vec![png(30, 20), png(8, 8)];
        let (outcome, ids) = dropped(&mut state, Some(side(blocks[block])), files);
        assert!(outcome.update.is_none() && outcome.display.is_empty());
        let late = state
            .handle_media_event(ids[1], uploaded(&b))
            .expect("ours");
        assert!(late.update.is_none(), "nothing lands before the last one");
        assert_eq!(state.root_blocks(), blocks);
        let landed = state
            .handle_media_event(ids[0], uploaded(&a))
            .expect("ours");
        assert!(landed.update.is_some());
        let undo = (Availability::Enabled, Availability::Disabled);
        assert_eq!(history_of(&landed), [undo]);
        let mut expected = vec![None; 3];
        expected.splice(at..at, [first.clone(), second.clone()]);
        assert_eq!(addresses(&state), expected, "beside block {block}");
        state.handle_command(ProseCommand::Undo);
        assert_eq!(state.root_blocks(), blocks, "one undo");
    }
}

/// `PROSE-FEAT-494`: a file this build cannot read, and one the media flow
/// did not store, are named to the author. The others land.
#[test]
fn a_drop_leaves_out_the_pictures_it_cannot_take() {
    let (mut state, blocks) = document();
    let files = vec![b"no picture".to_vec(), png(30, 20), png(8, 8), png(9, 9)];
    let (outcome, ids) = dropped(&mut state, Some(DropPlace::After(blocks[1])), files);
    assert_eq!(refusal(&outcome), ProseRefusal::PictureUnreadable);
    assert_eq!(ids.len(), 3, "the unreadable file never leaves");
    let _ = state.handle_media_error(ids[0]).expect("ours");
    let _ = state.handle_media_event(ids[1], uploaded(&hash_of('b')));
    let landed = state.handle_media_error(ids[2]).expect("ours");
    assert_eq!(refusal(&landed), ProseRefusal::PictureNotStored);
    assert!(landed.update.is_some());
    assert_eq!(addresses(&state), [None, None, Some(hash_of('b')), None]);

    let (mut state, blocks) = document();
    let (_, ids) = dropped(&mut state, None, vec![png(8, 8)]);
    let lost: RestEvent = RestEvent::MediaDownloaded {
        document_id: ambre_core::id::Id::from_bytes([1; 16]),
        content_hash: hash_of('a'),
        data: ambre_core::Payload::new(Vec::new()),
    };
    let landed = state.handle_media_event(ids[0], lost).expect("ours");
    assert_eq!(refusal(&landed), ProseRefusal::PictureNotStored);
    assert!(landed.update.is_none());
    assert_eq!(state.root_blocks(), blocks, "nothing is written");
}

/// `PROSE-FEAT-494`: the block under the pointer may leave before the upload
/// answers. The picture then lands after the block of the caret.
#[test]
fn a_dropped_picture_outlives_the_block_it_was_dropped_beside() {
    let (mut state, blocks) = document();
    let place = Some(DropPlace::Before(blocks[1]));
    let (_, ids) = dropped(&mut state, place, vec![png(8, 8)]);
    state.handle_command(ProseCommand::DeleteBlock {
        block_id: blocks[1],
    });
    let landed = state.handle_media_event(ids[0], uploaded(&hash_of('a')));
    assert!(landed.expect("ours").update.is_some());
    let after = state.root_blocks();
    assert_eq!((after[0], after[1]), (blocks[0], blocks[2]));
    assert_eq!(record(&state, after[2]).address, Some(hash_of('a')));
}
