use super::*;
use crate::logic::tests::hash_of;
use crate::message::{BlockType, ProseCommand};
use ambre_core::{ClipboardBytes, Payload, Px, Size};

fn size(w: f32, h: f32) -> DisplaySize {
    Size::new(Px::new(w), Px::new(h))
}

/// A document of one paragraph, then a picture 120 by 90 on the right.
fn document(peer: u64, id: Id<Document>) -> (ProseState, BlockId, BlockId) {
    let mut state =
        ProseState::with_peer(ambre_core::PeerId::new(peer)).expect("a document is built");
    state.set_document_id(id);
    let text = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: text,
        pos: Pos::<DocChar>::ZERO,
        text: "above".into(),
    });
    state.handle_command(ProseCommand::InsertImage {
        parent_id: None,
        after_id: Some(text),
        content_hash: hash_of('a'),
        alt: Validated::new("a red square"),
        size: size(120.0, 90.0),
    });
    let block_id = state.root_blocks()[1];
    state.handle_command(ProseCommand::SetImageAlign {
        block_id,
        align: ImageAlign::Right,
    });
    state.handle_command(ProseCommand::SetImageCaption {
        block_id,
        caption: Validated::new("Figure 1"),
    });
    (state, text, block_id)
}

/// The text, the HTML and the bytes a copy of `block` answers, and whether it
/// wrote to the document or refused.
fn copy(
    state: &mut ProseState,
    block: BlockId,
) -> (String, String, Payload<ClipboardBytes>, bool, bool) {
    let outcome = state.handle_command(ProseCommand::CopyPicture(
        ambre_bus::CopyTicket::FIRST,
        block,
    ));
    let refused = refusal(&outcome).is_some();
    let wrote = outcome.update.is_some();
    outcome
        .display
        .into_iter()
        .find_map(|event| match event {
            ProseEvent::Clipboard {
                text,
                html,
                payload,
                ..
            } => Some((text, html, payload, wrote, refused)),
            _ => None,
        })
        .expect("a copy answers with the clipboard")
}

fn paste(
    state: &mut ProseState,
    at: (BlockId, u32),
    over: Option<(BlockId, u32)>,
    payload: &Payload<ClipboardBytes>,
) -> ProseOutcome {
    let end = |(block, pos): (BlockId, u32)| (block, Pos::<DocChar>::new(pos));
    state.handle_command(ProseCommand::Paste {
        at: end(at),
        over: over.map(end),
        text: "Figure 1".into(),
        html: None,
        payload: Some(payload.clone()),
    })
}

fn refusal(outcome: &ProseOutcome) -> Option<ProseRefusal> {
    outcome.display.iter().find_map(|event| match event {
        ProseEvent::Error(error) => Some(error.reason.clone()),
        _ => None,
    })
}

fn kinds(state: &ProseState) -> Vec<Option<BlockType>> {
    let blocks = state.root_blocks();
    blocks.iter().map(|id| state.block_type_of(id)).collect()
}

/// `PROSE-UI-512`: the copy of a picture, pasted in its document, holds the
/// address, the size, the alignment and both texts. The copy writes nothing,
/// and one undo takes the paste back.
#[test]
fn a_picture_comes_back_whole_and_one_undo_takes_it_away() {
    let (mut state, text, picture) = document(1, Id::mint());
    let whole = state.image_record(&tree_id(picture)).expect("a picture");
    let (plain, html, bytes, wrote, _) = copy(&mut state, picture);
    assert!(!wrote);
    assert_eq!(plain, "Figure 1");
    assert!(html.contains("Figure 1"), "{html}");

    let outcome = paste(&mut state, (text, 5), None, &bytes);
    assert_eq!(refusal(&outcome), None);
    let blocks = state.root_blocks();
    assert_eq!(blocks.len(), 3);
    assert_eq!(blocks[2], picture, "the copy lands under the paragraph");
    assert_eq!(state.image_record(&tree_id(blocks[1])), Some(whole));
    state.handle_command(ProseCommand::Undo);
    assert_eq!(state.root_blocks(), [text, picture]);
}

/// `PROSE-UI-514`: a paste splits no text. It lands after the block that
/// holds the caret, and before a text the caret starts. In a cell, it lands
/// after the table.
#[test]
fn a_picture_lands_at_the_root_beside_the_caret() {
    use BlockType::{Image, Paragraph};
    for (caret, expected) in [
        (0, [Some(Image), Some(Paragraph), Some(Image)]),
        (2, [Some(Paragraph), Some(Image), Some(Image)]),
    ] {
        let (mut state, text, picture) = document(1, Id::mint());
        let (_, _, bytes, ..) = copy(&mut state, picture);
        paste(&mut state, (text, caret), None, &bytes);
        assert_eq!(kinds(&state), expected, "caret {caret}");
        assert_eq!(state.text_of(&text).as_deref(), Some("above"));
    }

    let (mut state, table) =
        crate::logic::tables::tests::document_with_table(ambre_core::PeerId::new(1), 1, 1);
    let cell = crate::logic::tables::tests::cell_at(&state, table, 0, 0);
    let tree = document::blocks(&state.doc);
    let inside = tree.children(TreeParentId::Node(cell)).expect("a body")[0];
    let payload = PicturePayload {
        magic: MAGIC,
        document: None,
        address: hash_of('a'),
        alt: Validated::default(),
        caption: Validated::default(),
        size: size(10.0, 10.0),
        align: ImageAlign::Block,
    };
    let outcome = state.paste_picture((inside, Pos::<DocChar>::ZERO), payload);
    assert_eq!(refusal(&outcome), None);
    let blocks = state.root_blocks();
    let place = blocks.iter().position(|id| tree_id(*id) == table);
    let after = place.and_then(|place| blocks.get(place + 1));
    assert_eq!(
        after.and_then(|id| state.block_type_of(id)),
        Some(Image),
        "after the table"
    );
}

/// `PROSE-UI-513`: another document cannot open the picture, so it refuses the
/// paste by name. The text the paste would have replaced stays.
#[test]
fn another_document_refuses_a_copied_picture() {
    let (mut state, _, picture) = document(1, Id::mint());
    let (_, _, bytes, ..) = copy(&mut state, picture);
    let (mut other, text, _) = document(2, Id::mint());
    for over in [None, Some((text, 5))] {
        let outcome = paste(&mut other, (text, 0), over, &bytes);
        assert_eq!(
            refusal(&outcome),
            Some(ProseRefusal::PictureOfAnotherDocument)
        );
        assert_eq!(other.root_blocks().len(), 2);
        assert_eq!(other.text_of(&text).as_deref(), Some("above"));
    }
}

/// `PROSE-UI-515`: a page may write these bytes. A size with no area is
/// refused, a huge one is held to the bound, and a header takes no picture.
#[test]
fn a_crafted_picture_lands_within_the_bounds_or_not_at_all() {
    let id = Id::mint();
    let crafted = |size: DisplaySize| {
        let payload = PicturePayload {
            magic: MAGIC,
            document: Some(id),
            address: hash_of('a'),
            alt: Validated::default(),
            caption: Validated::default(),
            size,
            align: ImageAlign::Center,
        };
        Payload::<ClipboardBytes>::new(postcard::to_allocvec(&payload).expect("a payload"))
    };
    for bad in [
        size(0.0, 10.0),
        size(f32::NAN, 10.0),
        size(10.0, f32::INFINITY),
    ] {
        let (mut state, text, _) = document(1, id);
        let outcome = paste(&mut state, (text, 5), None, &crafted(bad));
        assert_eq!(refusal(&outcome), Some(ProseRefusal::PictureWithoutArea));
        assert_eq!(state.root_blocks().len(), 2);
    }
    let (mut state, header) = crate::logic::bands::tests::with_header();
    state.set_document_id(id);
    let outcome = paste(&mut state, (header, 0), None, &crafted(size(10.0, 10.0)));
    assert_eq!(refusal(&outcome), Some(ProseRefusal::NestingRefused));
    let (mut state, text, _) = document(1, id);
    paste(&mut state, (text, 5), None, &crafted(size(1e9, 10.0)));
    let landed = tree_id(state.root_blocks()[1]);
    let record = state.image_record(&landed).expect("a picture");
    assert_eq!(record.size.width, picture::MAX_DISPLAY_EDGE);
    assert_eq!(record.align, ImageAlign::Center);
}

/// `PROSE-UI-516`: a peer removed the picture before its copy. The copy is
/// refused, and still answered, so the next paste is not held for ever.
#[test]
fn the_copy_of_a_picture_that_left_is_refused_and_answered() {
    let (mut state, _, picture) = document(1, Id::mint());
    state.handle_command(ProseCommand::DeleteBlock { block_id: picture });
    let (text, _, bytes, wrote, refused) = copy(&mut state, picture);
    assert!(refused && !wrote);
    assert!(text.is_empty() && bytes.as_bytes().is_empty());
}
