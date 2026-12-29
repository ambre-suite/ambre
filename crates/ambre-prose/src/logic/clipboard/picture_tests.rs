use super::*;
use crate::logic::tests::{hash_of, png, serve_decodes};
use crate::message::{BlockType, ImageAlign, PictureShown};
use ambre_client_core::COPIED_FILES_MAX;
use ambre_core::ClipboardBytes;
use ambre_core::id::{Document, Id};

fn size(w: f32, h: f32) -> DisplaySize {
    Size::new(Px::new(w), Px::new(h))
}

/// A document of one paragraph, then a picture 120 by 90 on the right, with
/// text beside it.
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
    state.insert_picture(
        None,
        Some(text),
        &hash_of('a'),
        &Validated::new("a red square"),
        size(120.0, 90.0),
    );
    let block_id = state.root_blocks()[1];
    state.handle_command(ProseCommand::SetImageAlign {
        block_id,
        align: ImageAlign::Right,
    });
    state.handle_command(ProseCommand::SetImageWrap {
        block_id,
        wrap: crate::message::ImageWrap::Side,
    });
    state.handle_command(ProseCommand::SetImageDistance {
        block_id,
        distance: ambre_core::PrintLength::new(18.0),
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
        held: crate::message::HeldMarks::default(),
    })
}

fn refusal(outcome: &ProseOutcome) -> Option<ProseRefusal> {
    outcome.display.iter().find_map(|event| match event {
        ProseEvent::Error(error) => Some(error.reason.clone()),
        _ => None,
    })
}

/// The bytes the answer of a copy holds.
fn clipboard(answer: Option<ProseEvent>) -> Payload<ClipboardBytes> {
    let Some(ProseEvent::Clipboard { payload, .. }) = answer else {
        panic!("a copy answers with the clipboard");
    };
    payload
}

/// The bytes of a copied picture of `document`, as a page may write them.
fn crafted(document: Id<Document>, size: DisplaySize) -> Payload<ClipboardBytes> {
    let picture = ClipPicture {
        document: Some(document),
        address: Some(hash_of('a')),
        size: Size::new(Some(size.width), Some(size.height)),
        align: ambre_prose_form::IrImageAlign::Center,
        ..ClipPicture::default()
    };
    let block = ClipBlock {
        kind: ClipKind::Picture(Box::new(picture)),
        runs: Vec::new(),
    };
    clipboard(Some(copied(ambre_bus::CopyTicket::FIRST, vec![block])))
}

fn kinds(state: &ProseState) -> Vec<Option<BlockType>> {
    let blocks = state.root_blocks();
    blocks.iter().map(|id| state.block_type_of(id)).collect()
}

/// `PROSE-UI-512`: the copy of a picture, pasted in its document, holds the
/// address, the size, the alignment, the text beside it and both texts. The
/// copy writes nothing, and one undo takes the paste back.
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
    let id = Id::mint();
    state.set_document_id(id);
    let outcome = paste(
        &mut state,
        (block_id(inside), 0),
        None,
        &crafted(id, size(10.0, 10.0)),
    );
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

/// `PROSE-UI-513`: a copy whose file never came names a picture another
/// document cannot open, so that one
/// refuses the paste by name. The text the paste would have replaced stays.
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
    for bad in [
        size(0.0, 10.0),
        size(f32::NAN, 10.0),
        size(10.0, f32::INFINITY),
    ] {
        let (mut state, text, _) = document(1, id);
        let outcome = paste(&mut state, (text, 5), None, &crafted(id, bad));
        assert_eq!(refusal(&outcome), Some(ProseRefusal::PictureWithoutArea));
        assert_eq!(state.root_blocks().len(), 2);
    }
    let (mut state, header) = crate::logic::bands::tests::with_header();
    state.set_document_id(id);
    let outcome = paste(
        &mut state,
        (header, 0),
        None,
        &crafted(id, size(10.0, 10.0)),
    );
    assert_eq!(refusal(&outcome), Some(ProseRefusal::NestingRefused));
    let (mut state, text, _) = document(1, id);
    paste(&mut state, (text, 5), None, &crafted(id, size(1e9, 10.0)));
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

/// The bytes of a copy whose file came, from a document that is gone since.
fn whole_copy(file: Vec<u8>) -> Payload<ClipboardBytes> {
    let (mut state, _, picture) = document(1, Id::mint());
    copy(&mut state, picture);
    let mut waiting = state.take_copied_pictures().expect("a copy owes its file");
    assert_eq!(waiting.next_file(), Some(&hash_of('a')));
    assert!(state.take_copied_pictures().is_none(), "asked once");
    waiting.take_file(Some(Payload::new(file)));
    clipboard(waiting.completed())
}

/// The one upload `state` owes, answered with `address`, or refused.
fn answer(state: &mut ProseState, address: Option<char>) -> ProseOutcome {
    let [MediaRequest::Upload { id, .. }] = state.take_media_requests()[..] else {
        panic!("one upload");
    };
    let outcome = match address {
        Some(digit) => state.handle_media_event(
            id,
            RestEvent::MediaUploaded {
                document_id: Id::from_bytes([1; 16]),
                content_hash: hash_of(digit),
            },
        ),
        None => state.handle_media_error(id),
    };
    outcome.expect("the answer is this document's")
}

/// `PROSE-UI-521`: another document stores the picture first, then writes it
/// under its own address, with the size, the alignment and the texts. It then
/// decodes, and one undo takes it back.
#[test]
fn another_document_stores_the_picture_then_writes_it() {
    let bytes = whole_copy(png(30, 20));
    let (mut state, text, _) = document(2, Id::mint());
    let outcome = paste(&mut state, (text, 5), None, &bytes);
    assert_eq!(refusal(&outcome), None);
    assert_eq!(state.root_blocks().len(), 2, "nothing before the address");
    let outcome = answer(&mut state, Some('f'));
    assert!(outcome.update.is_some());
    assert!(
        outcome
            .display
            .iter()
            .any(|event| matches!(event, ProseEvent::UndoState { .. }))
    );
    let record = state.image_record(&tree_id(state.root_blocks()[1]));
    let record = record.expect("a picture");
    assert_eq!(record.address, Some(hash_of('f')));
    assert_eq!(record.size, size(120.0, 90.0));
    assert_eq!(record.align, ImageAlign::Right);
    assert_eq!(
        (record.alt.as_str(), record.caption.as_str()),
        ("a red square", "Figure 1")
    );
    serve_decodes(&mut state);
    assert!(matches!(state.shown(&hash_of('f')), PictureShown::Ready(_)));
    state.handle_command(ProseCommand::Undo);
    assert_eq!(state.root_blocks().len(), 2);
}

/// `PROSE-UI-523`: the picture replaces the selected text once it is stored,
/// though a letter came before that text since. One undo gives the text back.
#[test]
fn a_stored_picture_replaces_the_selected_text_where_it_moved() {
    let bytes = whole_copy(png(30, 20));
    let (mut state, text, _) = document(2, Id::mint());
    paste(&mut state, (text, 1), Some((text, 4)), &bytes);
    state.handle_command(ProseCommand::InsertText {
        block_id: text,
        pos: Pos::<DocChar>::ZERO,
        text: ">>".into(),
    });
    assert_eq!(state.text_of(&text).as_deref(), Some(">>above"));
    answer(&mut state, Some('f'));
    assert_eq!(state.text_of(&text).as_deref(), Some(">>ae"));
    assert_eq!(state.root_blocks().len(), 3);
    state.handle_command(ProseCommand::Undo);
    assert_eq!(state.text_of(&text).as_deref(), Some(">>above"));
    assert_eq!(state.root_blocks().len(), 2);
}

/// `PROSE-UI-524`: an upload that failed, or a text a peer removed meanwhile,
/// writes nothing and is told by name. The selected text stays.
#[test]
fn a_picture_not_stored_writes_nothing_and_is_named() {
    let bytes = whole_copy(png(30, 20));
    let (mut state, text, _) = document(2, Id::mint());
    paste(&mut state, (text, 0), Some((text, 5)), &bytes);
    let outcome = answer(&mut state, None);
    assert!(outcome.update.is_none());
    assert_eq!(refusal(&outcome), Some(ProseRefusal::PictureNotStored));
    assert_eq!(state.text_of(&text).as_deref(), Some("above"));

    paste(&mut state, (text, 5), None, &bytes);
    state.handle_command(ProseCommand::DeleteBlock { block_id: text });
    let outcome = answer(&mut state, Some('f'));
    assert!(outcome.update.is_none());
    assert_eq!(refusal(&outcome), Some(ProseRefusal::PasteTargetGone));
}

/// `PROSE-UI-525`: a page may write the file. One that is no picture never
/// leaves, nor one for a header, and a photograph leaves with no metadata.
#[test]
fn a_crafted_file_leaves_stripped_or_not_at_all() {
    use crate::logic::document::picture::tests::{contains, jpeg_with_metadata};
    let (mut state, text, _) = document(2, Id::mint());
    let outcome = paste(
        &mut state,
        (text, 5),
        None,
        &whole_copy(b"nothing".to_vec()),
    );
    assert_eq!(refusal(&outcome), Some(ProseRefusal::PictureUnreadable));
    assert!(state.take_media_requests().is_empty());
    paste(
        &mut state,
        (text, 5),
        None,
        &whole_copy(jpeg_with_metadata()),
    );
    let [MediaRequest::Upload { data, .. }] = &state.take_media_requests()[..] else {
        panic!("one upload");
    };
    assert!(!contains(data.as_bytes(), b"secret place"));
    let (mut state, header) = crate::logic::bands::tests::with_header();
    state.set_document_id(Id::mint());
    let outcome = paste(&mut state, (header, 0), None, &whole_copy(png(3, 3)));
    assert_eq!(refusal(&outcome), Some(ProseRefusal::NestingRefused));
    assert!(state.take_media_requests().is_empty());
}

/// `PROSE-UI-526`: a copy leaves out a file past the bound. The other document
/// says so and writes nothing, and its own document pastes it still.
#[test]
fn a_file_past_the_bound_stays_out_of_the_copy() {
    let bound = usize::try_from(COPIED_FILES_MAX.get()).expect("it fits");
    let (mut state, text, picture) = document(1, Id::mint());
    copy(&mut state, picture);
    let mut waiting = state.take_copied_pictures().expect("a copy owes its file");
    waiting.take_file(Some(Payload::new(vec![0; bound + 1])));
    let payload = clipboard(waiting.completed());
    assert!(payload.as_bytes().len() < 1000, "the file is left out");
    assert!(whole_copy(vec![0; bound]).as_bytes().len() > bound);
    let (mut other, place, _) = document(2, Id::mint());
    let outcome = paste(&mut other, (place, 0), Some((place, 5)), &payload);
    assert_eq!(refusal(&outcome), Some(ProseRefusal::CopiedPictureTooLarge));
    assert!(other.take_media_requests().is_empty());
    assert_eq!(other.text_of(&place).as_deref(), Some("above"));
    assert!(
        paste(&mut state, (text, 5), None, &payload)
            .update
            .is_some()
    );
}

/// Type `text` in a paragraph of its own under the last block.
fn paragraph(state: &mut ProseState, text: &str) -> BlockId {
    let after = state.root_blocks().last().copied();
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: after,
        init: crate::message::BlockInit::Paragraph,
        style_id: None,
    });
    let block = *state.root_blocks().last().expect("a block");
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: text.into(),
    });
    block
}

/// `above`, the picture of [`document`], `middle`, a picture at `b`, the
/// first picture again, then `below`. Answers the first and the last text.
fn passage(peer: u64) -> (ProseState, BlockId, BlockId) {
    let (mut state, first, picture) = document(peer, Id::mint());
    let middle = paragraph(&mut state, "middle");
    let mut after = middle;
    for (digit, width) in [('b', 40.0), ('a', 60.0)] {
        state.insert_picture(
            None,
            Some(after),
            &hash_of(digit),
            &Validated::new("a blue square"),
            size(width, 30.0),
        );
        let at = state.root_blocks().iter().position(|id| *id == after);
        after = state.root_blocks()[at.expect("a place") + 1];
    }
    assert_ne!(after, picture);
    let last = paragraph(&mut state, "below");
    (state, first, last)
}

/// The answer of the copy from `ab` to `be`, with the files `files` gives.
fn copy_passage(
    state: &mut ProseState,
    (first, last): (BlockId, BlockId),
    files: impl Fn(&Validated<ContentHash>) -> Option<Vec<u8>>,
) -> Payload<ClipboardBytes> {
    let answer = state.handle_command(ProseCommand::CopyRange {
        ticket: ambre_bus::CopyTicket::FIRST,
        anchor: (first, Pos::<DocChar>::new(2)),
        focus: (last, Pos::<DocChar>::new(2)),
    });
    assert!(answer.update.is_none(), "a copy writes nothing");
    let mut waiting = state.take_copied_pictures().expect("a copy owes its files");
    while let Some(address) = waiting.next_file().cloned() {
        waiting.take_file(files(&address).map(Payload::new));
    }
    clipboard(waiting.completed().or(answer.display.into_iter().next()))
}

/// Each root block: its text, or the address, width and caption of a picture.
fn drawn(state: &ProseState) -> Vec<String> {
    let blocks = state.root_blocks();
    blocks
        .iter()
        .map(|id| match state.image_record(&tree_id(*id)) {
            Some(picture) => format!(
                "[{} {} {}]",
                &picture.address.expect("an address").as_str()[..1],
                picture.size.width.get(),
                picture.caption.as_str()
            ),
            None => state.text_of(id).unwrap_or_default(),
        })
        .collect()
}

/// `PROSE-UI-527`: a passage pastes in its own document with each picture at
/// its place, and one undo takes the whole back. The plain text holds the
/// words of each picture.
#[test]
fn a_passage_keeps_its_pictures_in_its_document() {
    let (mut state, first, last) = passage(1);
    let before = drawn(&state);
    let bytes = copy_passage(&mut state, (first, last), |_| None);
    let outcome = paste(&mut state, (last, 5), None, &bytes);
    assert_eq!(refusal(&outcome), None);
    assert!(state.take_media_requests().is_empty(), "it holds each file");
    let mut expected = before.clone();
    expected.pop();
    expected.extend(
        [
            "belowove",
            "[a 120 Figure 1]",
            "middle",
            "[b 40 ]",
            "[a 60 ]",
            "be",
        ]
        .map(String::from),
    );
    assert_eq!(drawn(&state), expected);
    state.handle_command(ProseCommand::Undo);
    assert_eq!(drawn(&state), before);
    let answer = state.handle_command(ProseCommand::CopyRange {
        ticket: ambre_bus::CopyTicket::FIRST,
        anchor: (last, Pos::<DocChar>::new(2)),
        focus: (first, Pos::<DocChar>::new(2)),
    });
    let Some(ProseEvent::Clipboard { text, html, .. }) = answer.display.first() else {
        panic!("a copy answers with the clipboard");
    };
    let words = "ove\nFigure 1\nmiddle\na blue square\na blue square\nbe";
    assert_eq!(text, words);
    assert!(html.contains("<p>Figure 1</p><p>middle</p>"), "{html}");
}

/// `PROSE-UI-527`: another document stores each distinct file once, writes
/// nothing until the last one answers, and keeps the order. One undo takes
/// the whole back.
#[test]
fn a_passage_keeps_its_pictures_in_another_document() {
    let (mut source, first, last) = passage(1);
    let bytes = copy_passage(&mut source, (first, last), |address| {
        Some(png(if *address == hash_of('a') { 30 } else { 7 }, 20))
    });
    let (mut state, text, picture) = document(2, Id::mint());
    state.handle_command(ProseCommand::DeleteBlock { block_id: picture });
    let outcome = paste(&mut state, (text, 1), Some((text, 4)), &bytes);
    assert_eq!(refusal(&outcome), None);
    let uploads = state.take_media_requests();
    assert_eq!(uploads.len(), 2, "one per distinct file");
    for (upload, digit) in uploads.into_iter().zip(['e', 'f']) {
        assert_eq!(drawn(&state), ["above"], "nothing before the last answer");
        let MediaRequest::Upload { id, .. } = upload else {
            panic!("an upload");
        };
        state
            .handle_media_event(id, stored(digit))
            .expect("its own");
    }
    let landed = [
        "aove",
        "[e 120 Figure 1]",
        "middle",
        "[f 40 ]",
        "[e 60 ]",
        "bee",
    ];
    assert_eq!(drawn(&state), landed);
    state.handle_command(ProseCommand::Undo);
    assert_eq!(drawn(&state), ["above"]);
}

fn stored(digit: char) -> RestEvent {
    RestEvent::MediaUploaded {
        document_id: Id::from_bytes([1; 16]),
        content_hash: hash_of(digit),
    }
}

/// `PROSE-UI-528`: a picture whose file did not come with the copy, and one
/// the relay did not store, are left out. The text and the other picture land,
/// and the author is told how many are missing.
#[test]
fn a_picture_a_paste_cannot_store_is_left_out_and_counted() {
    let (mut source, first, last) = passage(1);
    let bytes = copy_passage(&mut source, (first, last), |address| {
        (*address == hash_of('a')).then(|| png(30, 20))
    });
    let (mut state, text, picture) = document(2, Id::mint());
    state.handle_command(ProseCommand::DeleteBlock { block_id: picture });
    let left_out = |count| Some(ProseRefusal::PicturesLeftOut(Count::new(count)));

    paste(&mut state, (text, 5), None, &bytes);
    let outcome = answer(&mut state, Some('f'));
    assert_eq!(refusal(&outcome), left_out(1));
    let landed = ["aboveove", "[f 120 Figure 1]", "middle", "[f 60 ]", "be"];
    assert_eq!(drawn(&state), landed);
    state.handle_command(ProseCommand::Undo);

    paste(&mut state, (text, 5), None, &bytes);
    let outcome = answer(&mut state, None);
    assert_eq!(refusal(&outcome), left_out(3));
    assert_eq!(drawn(&state), ["aboveove", "middle", "be"]);
}

/// `PROSE-UI-529`: the caret goes after the passage when the author waited
/// there, and stays with an author who typed or moved meanwhile.
#[test]
fn a_late_paste_leaves_the_caret_of_an_author_who_moved_on() {
    let (mut source, first, last) = passage(1);
    let bytes = copy_passage(&mut source, (first, last), |_| Some(png(30, 20)));
    let caret = |outcome: &ProseOutcome| {
        let mut events = outcome.display.iter();
        events.any(|event| matches!(event, ProseEvent::CaretPlaced { .. }))
    };
    let (mut state, text, _) = document(2, Id::mint());
    paste(&mut state, (text, 5), None, &bytes);
    assert!(caret(&answer(&mut state, Some('f'))));

    paste(&mut state, (text, 0), None, &bytes);
    state.handle_command(ProseCommand::InsertText {
        block_id: text,
        pos: Pos::<DocChar>::ZERO,
        text: "x".into(),
    });
    let outcome = answer(&mut state, Some('f'));
    assert!(outcome.update.is_some() && !caret(&outcome), "typed");

    paste(&mut state, (text, 0), None, &bytes);
    let elsewhere = *state.root_blocks().last().expect("a block");
    state.caret = Some(tree_id(elsewhere));
    let outcome = answer(&mut state, Some('f'));
    assert!(outcome.update.is_some() && !caret(&outcome), "moved");
}

/// `PROSE-UI-530`: a deletion that crosses pictures takes them, and one undo
/// gives them back.
#[test]
fn a_deletion_across_pictures_takes_them() {
    let (mut state, first, last) = passage(1);
    let before = drawn(&state);
    state.handle_command(ProseCommand::DeleteRange {
        anchor: (first, Pos::<DocChar>::new(2)),
        focus: (last, Pos::<DocChar>::new(2)),
    });
    assert_eq!(drawn(&state), ["ablow"]);
    state.handle_command(ProseCommand::Undo);
    assert_eq!(drawn(&state), before);
}

/// `PROSE-UI-544`: a copy whose ends are pictures lands them at its two edges.
/// A paste over such a range replaces them once its files are stored, and one
/// undo gives the first document back.
#[test]
fn a_range_from_picture_to_picture_takes_both() {
    let (mut source, ..) = passage(1);
    let blocks = source.root_blocks();
    let whole = (blocks[1], *blocks.get(4).expect("a picture"));
    let answer_of = source.handle_command(ProseCommand::CopyRange {
        ticket: ambre_bus::CopyTicket::FIRST,
        anchor: (whole.0, Pos::<DocChar>::ZERO),
        focus: (whole.1, Pos::<DocChar>::ZERO),
    });
    assert!(answer_of.update.is_none(), "a copy writes nothing");
    let mut waiting = source
        .take_copied_pictures()
        .expect("a copy owes its files");
    while waiting.next_file().is_some() {
        waiting.take_file(Some(Payload::new(png(30, 20))));
    }
    let bytes = clipboard(waiting.completed());

    let (mut state, first, last) = passage(2);
    state.handle_command(ProseCommand::DeleteText {
        block_id: last,
        range: ambre_core::index::Span::<DocChar>::new(
            Pos::<DocChar>::ZERO,
            Pos::<DocChar>::new(5),
        ),
    });
    let before = drawn(&state);
    let picture = state.root_blocks()[1];
    state.caret = Some(tree_id(last));
    paste(&mut state, (picture, 0), Some((last, 0)), &bytes);
    assert_eq!(drawn(&state), before, "nothing lands before the files");
    let outcome = answer(&mut state, Some('f'));
    assert_eq!(refusal(&outcome), None);
    let landed = [
        "above",
        "[f 120 Figure 1]",
        "middle",
        "[f 40 ]",
        "[f 60 ]",
        "",
    ];
    assert_eq!(drawn(&state), landed);
    assert_eq!(state.root_blocks()[0], first);
    state.handle_command(ProseCommand::Undo);
    assert_eq!(drawn(&state), before);
}

/// `PROSE-UI-544`: while suggesting, a deletion from picture to picture marks
/// the text between them, and each picture stays.
#[test]
fn a_suggested_deletion_from_picture_to_picture_marks_the_text() {
    let (mut state, ..) = passage(1);
    let before = drawn(&state);
    let blocks = state.root_blocks();
    state.set_user_id(Id::mint());
    state.handle_command(ProseCommand::EnableTrackChanges {
        mode: crate::message::EditMode::Suggesting,
    });
    let outcome = state.handle_command(ProseCommand::DeleteRange {
        anchor: (blocks[1], Pos::<DocChar>::ZERO),
        focus: (blocks[4], Pos::<DocChar>::ZERO),
    });
    assert_eq!(refusal(&outcome), None);
    assert!(outcome.update.is_some(), "the text is marked");
    assert_eq!(drawn(&state), before);
}

/// `PROSE-UI-531`: a passage pasted in a cell keeps its text there, and its
/// pictures land in order after the table. A header refuses it, and stores
/// nothing.
#[test]
fn a_passage_in_a_cell_puts_its_pictures_after_the_table() {
    let (mut source, first, last) = passage(1);
    let bytes = copy_passage(&mut source, (first, last), |address| {
        Some(png(if *address == hash_of('a') { 30 } else { 7 }, 20))
    });
    let (mut state, table) =
        crate::logic::tables::tests::document_with_table(ambre_core::PeerId::new(2), 1, 1);
    state.set_document_id(Id::mint());
    let cell = crate::logic::tables::tests::cell_at(&state, table, 0, 0);
    let texts = |state: &ProseState| -> Vec<Option<String>> {
        let tree = document::blocks(&state.doc);
        let inside = document::children_of(&tree, Some(cell));
        inside
            .iter()
            .map(|id| state.text_of(&block_id(*id)))
            .collect()
    };
    let inside = document::children_of(&document::blocks(&state.doc), Some(cell))[0];
    let before = drawn(&state);
    paste(&mut state, (block_id(inside), 0), None, &bytes);
    for (upload, digit) in state.take_media_requests().into_iter().zip(['e', 'f']) {
        let MediaRequest::Upload { id, .. } = upload else {
            panic!("an upload");
        };
        state
            .handle_media_event(id, stored(digit))
            .expect("its own");
    }
    assert_eq!(
        texts(&state),
        ["ove", "middle", "be"].map(|text| Some(text.to_owned()))
    );
    let blocks = state.root_blocks();
    let under = blocks
        .iter()
        .position(|id| tree_id(*id) == table)
        .expect("a table")
        + 1;
    assert_eq!(
        drawn(&state)[under..under + 3],
        ["[e 120 Figure 1]", "[f 40 ]", "[e 60 ]"]
    );
    state.handle_command(ProseCommand::Undo);
    assert_eq!(drawn(&state), before);

    let (mut state, header) = crate::logic::bands::tests::with_header();
    state.set_document_id(Id::mint());
    let outcome = paste(&mut state, (header, 0), None, &bytes);
    assert_eq!(refusal(&outcome), Some(ProseRefusal::NestingRefused));
    assert!(state.take_media_requests().is_empty());
}

/// `PROSE-UI-526`: the bound holds for the files of one copy together. The
/// file that passes it stays out, and no other is asked for.
#[test]
fn the_files_of_one_copy_share_the_bound() {
    let bound = usize::try_from(COPIED_FILES_MAX.get()).expect("it fits");
    let (mut state, first, last) = passage(1);
    let bytes = copy_passage(&mut state, (first, last), |_| Some(vec![0; bound / 2 + 1]));
    assert!(bytes.as_bytes().len() > bound / 2 && bytes.as_bytes().len() < bound);
}

/// The base64 of `bytes`, as a page spells a file.
fn base64(bytes: &[u8]) -> String {
    const SYMBOLS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let symbol = |group: &[u8], at: usize| {
        let byte = |i: usize| u32::from(group.get(i).copied().unwrap_or(0));
        let word = byte(0) << 16 | byte(1) << 8 | byte(2);
        char::from(SYMBOLS[(word >> (18 - 6 * at) & 63) as usize])
    };
    let groups = bytes.chunks(3);
    groups
        .flat_map(|group| (0..=group.len()).map(move |at| symbol(group, at)))
        .collect()
}

fn paste_page(state: &mut ProseState, at: (BlockId, u32), html: String) -> ProseOutcome {
    state.handle_converted(ProseCommand::Paste {
        at: (at.0, Pos::<DocChar>::new(at.1)),
        over: None,
        text: String::new(),
        html: Some(html),
        payload: None,
        held: crate::message::HeldMarks::default(),
    })
}

/// `PROSE-UI-226`, `PROSE-UI-531`: a pasted page stores the picture its address holds, then
/// lands it at its place, at the size the page states. A picture held in a
/// cell lands after its table. One undo takes the whole back.
#[test]
fn a_page_lands_its_pictures_at_their_place() {
    let (mut state, text, picture) = document(1, Id::mint());
    state.handle_command(ProseCommand::DeleteBlock { block_id: picture });
    let img = format!(
        "<img width=60 src='data:image/png;base64,{}'>",
        base64(&png(30, 20))
    );
    let html = format!("<p>one</p><p>two {img}</p><p>three</p>");
    let outcome = paste_page(&mut state, (text, 5), html);
    assert_eq!(refusal(&outcome), None);
    assert_eq!(drawn(&state), ["above"], "the file is stored first");
    let outcome = answer(&mut state, Some('e'));
    assert_eq!(refusal(&outcome), None);
    assert_eq!(drawn(&state), ["aboveone", "two", "[e 60 ]", "three"]);
    let id = state.root_blocks()[2];
    let record = state.image_record(&tree_id(id)).expect("a picture");
    assert_eq!(record.size, size(60.0, 40.0), "the height follows the file");
    state.handle_command(ProseCommand::Undo);
    assert_eq!(drawn(&state), ["above"]);

    let table = format!("<table><tr><td>a{img}</td><td>b</td></tr></table><p>under</p>");
    paste_page(&mut state, (text, 5), table);
    answer(&mut state, Some('e'));
    let blocks = kinds(&state);
    let table = blocks
        .iter()
        .position(|kind| matches!(kind, Some(BlockType::Table)))
        .expect("a table");
    assert!(
        matches!(blocks[table + 1], Some(BlockType::Image)),
        "{blocks:?}"
    );
}

/// `PROSE-UI-541`: a picture that a page names by an address asks the network
/// for nothing. The text lands and the picture is counted. Alone, it is
/// refused under a name of its own.
#[test]
fn a_remote_picture_of_a_page_is_counted_and_never_fetched() {
    let (mut state, text, _) = document(1, Id::mint());
    let img = "<img src='https://example.org/a.png' alt='logo'>";
    let outcome = paste_page(&mut state, (text, 5), format!("<p>one</p>{img}"));
    assert!(state.take_media_requests().is_empty());
    assert_eq!(
        refusal(&outcome),
        Some(ProseRefusal::PicturesLeftOut(Count::new(1)))
    );
    assert_eq!(drawn(&state)[0], "aboveone");
    let outcome = paste_page(&mut state, (text, 5), img.to_owned());
    assert_eq!(refusal(&outcome), Some(ProseRefusal::PictureAtAnAddress));
    assert!(outcome.update.is_none());
}
