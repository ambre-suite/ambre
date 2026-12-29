use super::*;
use crate::logic::tests::{arrive, arrive_decoded, hash_of, png, serve_decodes};
use crate::message::BlockId;
use crate::message::{PictureShown, ProseCommand};
use ambre_core::{Px, Size};

fn size(w: f32, h: f32) -> DisplaySize {
    Size::new(Px::new(w), Px::new(h))
}

/// A document holding one picture of `address`, after its first block.
fn with_picture(peer: u64, address: &Validated<ContentHash>) -> (ProseState, BlockId) {
    let mut state =
        ProseState::with_peer(ambre_core::PeerId::new(peer)).expect("a document is built");
    let first = state.root_blocks()[0];
    let outcome = state.insert_picture(
        None,
        Some(first),
        address,
        &ambre_core::Validated::new("a red square"),
        size(200.0, 100.0),
    );
    assert!(
        outcome.update.is_some(),
        "the insert writes: {:?}",
        outcome.display
    );
    let image = state
        .root_blocks()
        .into_iter()
        .find(|id| state.block_type_of(id) == Some(BlockType::Image))
        .expect("a picture block");
    (state, image)
}

pub(crate) fn record(state: &ProseState, block: BlockId) -> ImageRecord {
    state
        .image_record(&crate::logic::outcome::tree_id(block))
        .expect("a picture block")
}

pub(crate) fn refusal(outcome: &ProseOutcome) -> ProseRefusal {
    outcome
        .display
        .iter()
        .find_map(|event| match event {
            ProseEvent::Error(error) => Some(error.reason.clone()),
            _ => None,
        })
        .expect("a refusal")
}

/// `PROSE-FEAT-210`, `PROSE-FEAT-205`: an insert writes one picture block
/// at the named place, holding the address and the size it carried. The
/// document holds the address, never the pixels.
#[test]
fn inserting_writes_one_picture_block_with_its_address_and_size() {
    let before = ProseState::with_peer(ambre_core::PeerId::new(1))
        .expect("a document is built")
        .export_snapshot()
        .len();
    let (state, image) = with_picture(1, &hash_of('a'));
    let roots = state.root_blocks();
    assert_eq!(roots.len(), 2);
    assert_eq!(roots[1], image, "after the block it named");
    let held = record(&state, image);
    assert_eq!(held.address, Some(hash_of('a')));
    assert_eq!(held.size, size(200.0, 100.0));
    assert_eq!(held.alt.as_str(), "a red square");
    // Two hundred by a hundred pixels is 80 000 bytes of samples; the
    // block adds a few hundred bytes of address and attributes.
    let grown = state.export_snapshot().len().get() - before.get();
    assert!(grown < 2_000, "the document grew by {grown} bytes");
}

/// `PROSE-FEAT-052`, `PROSE-FEAT-211`: a picture under a cell or a list
/// item is refused, and the refusal reaches the author.
#[test]
fn an_insertion_under_a_cell_or_a_list_item_is_refused_and_named() {
    let (mut state, table) =
        crate::logic::tables::tests::document_with_table(ambre_core::PeerId::new(1), 1, 1);
    let cell = crate::logic::tables::tests::cell_at(&state, table, 0, 0);
    let outcome = state.insert_picture(
        Some(crate::logic::outcome::block_id(cell)),
        None,
        &hash_of('a'),
        &ambre_core::Validated::default(),
        size(10.0, 10.0),
    );
    assert!(outcome.update.is_none());
    assert_eq!(refusal(&outcome), ProseRefusal::NestingRefused);
    let first = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(first),
        init: crate::message::BlockInit::ListItem {
            style: crate::message::ListStyle::Bullet,
        },
        style_id: None,
    });
    let item = state
        .root_blocks()
        .into_iter()
        .find(|id| state.block_type_of(id) == Some(BlockType::ListItem))
        .expect("a list item");
    let outcome = state.insert_picture(
        Some(item),
        None,
        &hash_of('a'),
        &ambre_core::Validated::default(),
        size(10.0, 10.0),
    );
    assert_eq!(refusal(&outcome), ProseRefusal::NestingRefused);
    assert!(
        !state
            .root_blocks()
            .into_iter()
            .any(|id| state.block_type_of(&id) == Some(BlockType::Image))
    );
}

/// `PROSE-FEAT-212`: inserting a picture changes no text, no order of
/// the blocks around it, and nothing the cache holds.
#[test]
fn inserting_a_picture_changes_no_text_and_no_order() {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document");
    let first = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: first,
        pos: ambre_core::index::Pos::<crate::message::DocChar>::new(0),
        text: "one".to_owned(),
    });
    state.handle_command(ProseCommand::SplitBlock {
        block_id: first,
        pos: ambre_core::index::Pos::<crate::message::DocChar>::new(3),
    });
    let before: Vec<_> = state.root_blocks();
    let texts: Vec<_> = before.iter().map(|id| state.text_of(id)).collect();
    let held = state.pictures.held();
    state.insert_picture(
        None,
        Some(first),
        &hash_of('b'),
        &ambre_core::Validated::default(),
        size(10.0, 10.0),
    );
    let after: Vec<_> = state
        .root_blocks()
        .into_iter()
        .filter(|id| state.block_type_of(id) != Some(BlockType::Image))
        .collect();
    assert_eq!(after, before);
    let texts_after: Vec<_> = after.iter().map(|id| state.text_of(id)).collect();
    assert_eq!(texts_after, texts);
    assert_eq!(state.pictures.held(), held);
}

/// `PROSE-FEAT-058`, `PROSE-FEAT-059`, `PROSE-FEAT-213`: a resize to zero
/// is refused, and a huge one stores the clamped value.
#[test]
fn a_resize_to_zero_is_refused_and_a_huge_one_stored_clamped() {
    let (mut state, image) = with_picture(1, &hash_of('a'));
    let outcome = state.handle_command(ProseCommand::ResizeImage {
        block_id: image,
        size: size(0.0, 50.0),
        lock_aspect: AspectLock::Free,
    });
    assert_eq!(refusal(&outcome), ProseRefusal::PictureWithoutArea);
    assert_eq!(record(&state, image).size, size(200.0, 100.0));
    state.handle_command(ProseCommand::ResizeImage {
        block_id: image,
        size: size(90_000.0, 50.0),
        lock_aspect: AspectLock::Free,
    });
    assert_eq!(record(&state, image).size, size(4096.0, 50.0));
}

/// `PROSE-FEAT-214`, `PROSE-FEAT-215`, `PROSE-FEAT-216`: with the aspect
/// locked, the side that moved most drives and the other follows the
/// decoded ratio. Nothing but the size moves.
#[test]
fn a_locked_resize_takes_the_decoded_ratio_and_touches_nothing_else() {
    let (mut state, image) = with_picture(1, &hash_of('a'));
    state.handle_command(ProseCommand::SetImageCaption {
        block_id: image,
        caption: ambre_core::Validated::new("the caption"),
    });
    state.handle_command(ProseCommand::SetImageAlign {
        block_id: image,
        align: ImageAlign::Center,
    });
    // The file is four times as wide as tall; the stored size is two.
    arrive_decoded(&mut state, &hash_of('a'), png(40, 10));
    state.handle_command(ProseCommand::ResizeImage {
        block_id: image,
        size: size(400.0, 110.0),
        lock_aspect: AspectLock::Locked,
    });
    let held = record(&state, image);
    assert_eq!(held.size, size(400.0, 100.0));
    assert_eq!(held.address, Some(hash_of('a')));
    assert_eq!(held.alt.as_str(), "a red square");
    assert_eq!(held.caption.as_str(), "the caption");
    assert_eq!(held.align, ImageAlign::Center);
}

/// `PROSE-FEAT-217`, `PROSE-FEAT-218`: aligning stores the alignment
/// named, the two the layout does not honour included, and nothing else.
#[test]
fn aligning_stores_the_alignment_and_nothing_else() {
    let (mut state, image) = with_picture(1, &hash_of('a'));
    for align in [
        ImageAlign::Left,
        ImageAlign::Right,
        ImageAlign::Center,
        ImageAlign::Block,
    ] {
        state.handle_command(ProseCommand::SetImageAlign {
            block_id: image,
            align,
        });
        let held = record(&state, image);
        assert_eq!(held.align, align);
        assert_eq!(held.size, size(200.0, 100.0));
        assert_eq!(held.address, Some(hash_of('a')));
    }
    assert_eq!(state.root_blocks().len(), 2);
}

/// `PROSE-FEAT-219`, `PROSE-FEAT-220`: a text lands on the field it
/// names, on that block alone, and moves no other field.
#[test]
fn a_text_lands_on_its_field_alone() {
    let (mut state, image) = with_picture(1, &hash_of('a'));
    let first = state.root_blocks()[0];
    let other = state.insert_picture(
        None,
        Some(first),
        &hash_of('b'),
        &ambre_core::Validated::new("other"),
        size(5.0, 5.0),
    );
    assert!(other.update.is_some());
    state.handle_command(ProseCommand::SetImageAlt {
        block_id: image,
        alt: ambre_core::Validated::new("a blue square"),
    });
    state.handle_command(ProseCommand::SetImageCaption {
        block_id: image,
        caption: ambre_core::Validated::new("Figure 1"),
    });
    let held = record(&state, image);
    assert_eq!(
        (held.alt.as_str(), held.caption.as_str()),
        ("a blue square", "Figure 1")
    );
    assert_eq!(held.size, size(200.0, 100.0));
    assert_eq!(held.align, ImageAlign::Block);
    assert_eq!(held.address, Some(hash_of('a')));
    let untouched = state
        .root_blocks()
        .into_iter()
        .filter(|id| *id != image)
        .find_map(|id| state.image_record(&crate::logic::outcome::tree_id(id)))
        .expect("the other picture");
    assert_eq!(
        (untouched.alt.as_str(), untouched.caption.as_str()),
        ("other", "")
    );
    let refused = state.handle_command(ProseCommand::SetImageAlt {
        block_id: first,
        alt: ambre_core::Validated::new("x"),
    });
    assert_eq!(refusal(&refused), ProseRefusal::NotAPicture(first));
}

/// The download the last drain asked for `address`, if any.
fn download_of(state: &mut ProseState, address: &Validated<ContentHash>) -> Vec<Seq<Request>> {
    state
        .take_media_requests()
        .into_iter()
        .filter_map(|request| match request {
            MediaRequest::Download { id, content_hash } if content_hash == *address => Some(id),
            _ => None,
        })
        .collect()
}

/// `PROSE-FEAT-320`: a layout that carries a picture asks for it once,
/// and a second layout asks nothing.
#[test]
fn a_layout_asks_once_for_each_picture_it_carries() {
    let (mut state, _) = with_picture(1, &hash_of('a'));
    let before = state.export_snapshot();
    state.layout_event();
    assert_eq!(download_of(&mut state, &hash_of('a')).len(), 1);
    assert_eq!(state.export_snapshot(), before, "asking writes nothing");
    state.handle_command(ProseCommand::InsertText {
        block_id: state.root_blocks()[0],
        pos: ambre_core::index::Pos::<crate::message::DocChar>::new(0),
        text: "x".to_owned(),
    });
    state.layout_event();
    assert!(download_of(&mut state, &hash_of('a')).is_empty());
}

/// `PROSE-FEAT-057`, `PROSE-FEAT-207`: a download that fails shows the
/// failure, writes nothing, and a later layout asks nothing again.
#[test]
fn a_failed_download_writes_nothing_and_is_not_asked_again() {
    let (mut state, image) = with_picture(1, &hash_of('a'));
    state.layout_event();
    let [id] = download_of(&mut state, &hash_of('a'))[..] else {
        panic!("one download");
    };
    let before = state.export_snapshot();
    let outcome = state
        .handle_media_error(id)
        .expect("the request is this document's");
    assert!(outcome.update.is_none());
    assert_eq!(state.export_snapshot(), before);
    assert!(outcome.display.iter().any(|event| matches!(
        event,
        ProseEvent::PictureState { shown: PictureShown::Failed(MediaFailure::Unavailable), blocks, .. }
            if blocks == &[image]
    )));
    state.handle_command(ProseCommand::InsertText {
        block_id: state.root_blocks()[0],
        pos: ambre_core::index::Pos::<crate::message::DocChar>::new(0),
        text: "x".to_owned(),
    });
    state.layout_event();
    assert!(download_of(&mut state, &hash_of('a')).is_empty());
    // Bytes that do not decode fail for good as well.
    let outcome = arrive(&mut state, &hash_of('c'), b"not a picture".to_vec());
    assert!(outcome.display.iter().any(|event| matches!(
        event,
        ProseEvent::PictureState {
            shown: PictureShown::Failed(MediaFailure::Undecodable),
            ..
        }
    )));
}

/// `PROSE-FEAT-221`, `PROSE-FEAT-222`: asking again puts the address
/// back to waiting and downloads it once more. The document is not
/// written, and another address keeps its state.
#[test]
fn asking_again_puts_the_picture_back_and_downloads_it_once_more() {
    let (mut state, image) = with_picture(1, &hash_of('a'));
    arrive_decoded(&mut state, &hash_of('b'), png(2, 2));
    state.layout_event();
    let [id] = download_of(&mut state, &hash_of('a'))[..] else {
        panic!("one download");
    };
    state.handle_media_error(id);
    let before = state.export_snapshot();
    let outcome = state.handle_command(ProseCommand::RetryImageLoad { block_id: image });
    assert!(outcome.update.is_none());
    assert_eq!(state.export_snapshot(), before);
    assert_eq!(state.shown(&hash_of('a')), PictureShown::Waiting);
    assert_eq!(download_of(&mut state, &hash_of('a')).len(), 1);
    assert!(matches!(state.shown(&hash_of('b')), PictureShown::Ready(_)));
}

/// A JPEG of `width` by `height`, written by the encoder of the `image`
/// crate at test time.
fn jpeg(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new(&mut bytes)
        .encode_image(&image::RgbImage::from_pixel(
            width,
            height,
            image::Rgb([200, 10, 10]),
        ))
        .expect("a JPEG encodes");
    bytes
}

/// `PROSE-FEAT-330`: a JPEG that arrives is no decode of the Logic
/// thread. The picture waits, one decode leaves for the converter thread
/// at the cache edge and upright, and its answer makes the picture ready.
#[test]
fn a_jpeg_that_arrives_waits_for_the_converter_thread_then_shows() {
    let (mut state, _) = with_picture(1, &hash_of('a'));
    let outcome = arrive(&mut state, &hash_of('a'), jpeg(4096, 1024));
    assert!(outcome.display.is_empty(), "nothing is shown yet");
    assert_eq!(state.shown(&hash_of('a')), PictureShown::Waiting);
    let requests = state.take_decode_requests();
    let [(id, request)] = &requests[..] else {
        panic!("one decode leaves: {}", requests.len());
    };
    let ambre_convert::Conversion::DecodeJpeg(asked) = request else {
        panic!("a JPEG decode leaves");
    };
    assert_eq!(asked.size, Size::new(Px::new(2048), Px::new(512)));
    assert_eq!(asked.turn, ambre_convert::jpeg::JpegTurn::Upright);
    assert_eq!(
        asked.bound,
        Size::new(picture::MAX_SOURCE_EDGE, picture::MAX_SOURCE_EDGE)
    );
    state.decode_outbox.push((*id, request.clone()));
    let answers = serve_decodes(&mut state);
    assert_eq!(answers.len(), 1);
    let PictureShown::Ready(decoded) = state.shown(&hash_of('a')) else {
        panic!("the picture is ready once decoded");
    };
    assert_eq!(decoded.size, Size::new(Px::new(2048), Px::new(512)));
    // A header past the source bound leaves no decode at all.
    let mut wide = jpeg(8, 8);
    let sof = wide
        .windows(2)
        .position(|w| w == [0xFF, 0xC0])
        .expect("a baseline frame");
    wide[sof + 7..sof + 9].copy_from_slice(&8193u16.to_be_bytes());
    arrive(&mut state, &hash_of('b'), wide);
    assert!(state.take_decode_requests().is_empty());
    assert_eq!(
        state.shown(&hash_of('b')),
        PictureShown::Failed(MediaFailure::Undecodable)
    );
}

/// A GIF of two frames of `width` by `height`, written by the encoder
/// of the `image` crate at test time.
fn gif(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    {
        let mut encoder = image::codecs::gif::GifEncoder::new(&mut bytes);
        for shade in [200, 40] {
            let frame =
                image::RgbaImage::from_pixel(width, height, image::Rgba([shade, 0, 0, 255]));
            encoder
                .encode_frame(image::Frame::new(frame))
                .expect("a GIF frame encodes");
        }
    }
    bytes
}

/// `PROSE-FEAT-332`: a PNG or a GIF that arrives is no decode of the
/// Logic thread either. The picture waits, and one decode leaves for the
/// converter thread at the cache edge. Its answer makes the picture
/// ready, and a GIF shows its first frame.
#[test]
fn a_png_or_a_gif_that_arrives_waits_for_the_converter_thread_then_shows() {
    let (mut state, _) = with_picture(1, &hash_of('a'));
    let outcome = arrive(&mut state, &hash_of('a'), png(4096, 1024));
    assert!(outcome.display.is_empty(), "nothing is shown yet");
    assert_eq!(state.shown(&hash_of('a')), PictureShown::Waiting);
    let requests = state.take_decode_requests();
    let [(id, request)] = &requests[..] else {
        panic!("one decode leaves: {}", requests.len());
    };
    let ambre_convert::Conversion::DecodePng(asked) = request else {
        panic!("a PNG decode leaves");
    };
    assert_eq!(asked.size, Size::new(Px::new(2048), Px::new(512)));
    assert_eq!(asked.turn, ambre_convert::jpeg::JpegTurn::Upright);
    state.decode_outbox.push((*id, request.clone()));
    assert_eq!(serve_decodes(&mut state).len(), 1);
    let PictureShown::Ready(decoded) = state.shown(&hash_of('a')) else {
        panic!("the PNG is ready once decoded");
    };
    assert_eq!(decoded.size, Size::new(Px::new(2048), Px::new(512)));

    arrive(&mut state, &hash_of('b'), gif(30, 20));
    assert_eq!(state.shown(&hash_of('b')), PictureShown::Waiting);
    let requests = state.take_decode_requests();
    let [(id, request)] = &requests[..] else {
        panic!("one decode leaves: {}", requests.len());
    };
    let ambre_convert::Conversion::DecodeGif(asked) = request else {
        panic!("a GIF decode leaves");
    };
    assert_eq!(
        asked.budget,
        ambre_core::Count::new(0),
        "the first frame alone"
    );
    state.decode_outbox.push((*id, request.clone()));
    assert_eq!(serve_decodes(&mut state).len(), 1);
    let PictureShown::Ready(decoded) = state.shown(&hash_of('b')) else {
        panic!("the GIF is ready once decoded");
    };
    assert_eq!(decoded.size, Size::new(Px::new(30), Px::new(20)));
    assert_eq!(
        decoded.pixels.as_bytes().get(..4),
        Some([200, 0, 0, 255].as_slice())
    );
}

/// `PROSE-FEAT-331`: offline on a first use, the images module does not
/// load. The picture fails as unavailable, and asking again downloads it
/// and leaves one more decode, which the module now serves.
#[test]
fn a_jpeg_whose_module_did_not_load_fails_and_asking_again_decodes_it() {
    let (mut state, image) = with_picture(1, &hash_of('a'));
    arrive(&mut state, &hash_of('a'), jpeg(16, 8));
    let [(id, _)] = state.take_decode_requests()[..] else {
        panic!("one decode leaves");
    };
    let outcome = state
        .handle_decoded(id, Err(MediaFailure::Unavailable))
        .expect("the ticket is the document's");
    assert!(outcome.update.is_none());
    assert_eq!(
        state.shown(&hash_of('a')),
        PictureShown::Failed(MediaFailure::Unavailable)
    );
    state.handle_command(ProseCommand::RetryImageLoad { block_id: image });
    assert_eq!(state.shown(&hash_of('a')), PictureShown::Waiting);
    let [id] = download_of(&mut state, &hash_of('a'))[..] else {
        panic!("one download");
    };
    state.handle_media_event(
        id,
        ambre_bus::RestEvent::MediaDownloaded {
            document_id: ambre_core::id::Id::from_bytes([1; 16]),
            content_hash: hash_of('a'),
            data: ambre_core::Payload::new(jpeg(16, 8)),
        },
    );
    assert_eq!(serve_decodes(&mut state).len(), 1);
    assert!(matches!(state.shown(&hash_of('a')), PictureShown::Ready(_)));
}

/// `PROSE-FEAT-330`: a JPEG chosen from a file is checked and stored at
/// once, and its decode leaves once the address comes back. The block
/// shows the placeholder until the answer.
#[test]
fn a_jpeg_from_a_file_is_written_then_decoded_off_the_logic_thread() {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    let outcome = state.handle_command(ProseCommand::InsertImageFile {
        parent_id: None,
        after_id: None,
        data: ambre_core::Payload::new(jpeg(32, 16)),
        alt: ambre_core::Validated::default(),
    });
    assert!(outcome.update.is_none());
    assert!(
        state.take_decode_requests().is_empty(),
        "no decode before the address"
    );
    let id = state
        .take_media_requests()
        .into_iter()
        .find_map(|request| match request {
            crate::message::MediaRequest::Upload { id, .. } => Some(id),
            crate::message::MediaRequest::Download { .. } => None,
        })
        .expect("the file is stored");
    let outcome = state
        .handle_media_event(
            id,
            ambre_bus::RestEvent::MediaUploaded {
                document_id: ambre_core::id::Id::from_bytes([1; 16]),
                content_hash: hash_of('c'),
            },
        )
        .expect("the upload is the document's");
    assert!(outcome.update.is_some(), "the block is written");
    assert_eq!(state.shown(&hash_of('c')), PictureShown::Waiting);
    assert_eq!(serve_decodes(&mut state).len(), 1);
    let PictureShown::Ready(decoded) = state.shown(&hash_of('c')) else {
        panic!("the picture is ready once decoded");
    };
    assert_eq!(decoded.size, Size::new(Px::new(32), Px::new(16)));
}

/// `PROSE-FEAT-056`: an eviction frees the samples and never the
/// address: the block keeps it, and the document is not written.
#[test]
fn an_eviction_writes_nothing_to_the_document() {
    let (mut state, image) = with_picture(1, &hash_of('a'));
    // 2048 by 2048 pixels is 16 MiB of samples: five of them pass the cap.
    let large = png(2048, 2048);
    arrive_decoded(&mut state, &hash_of('a'), large.clone());
    let before = state.export_snapshot();
    let mut evicted = false;
    for digit in ['b', 'c', 'd', 'e'] {
        let outcome = arrive_decoded(&mut state, &hash_of(digit), large.clone());
        evicted |= outcome.display.iter().any(|event| {
            matches!(
                event,
                ProseEvent::PictureState { content_hash, shown: PictureShown::Waiting, .. }
                    if *content_hash == hash_of('a')
            )
        });
        assert!(outcome.update.is_none());
    }
    assert!(evicted, "the oldest picture left the cache");
    assert_eq!(state.export_snapshot(), before);
    assert_eq!(record(&state, image).address, Some(hash_of('a')));
}

/// `PROSE-FEAT-208`: two peers resizing one picture at once converge on
/// one size, both sides of it from one peer.
#[test]
fn two_peers_resizing_one_picture_converge() {
    let (mut alice, image) = with_picture(1, &hash_of('a'));
    let mut bob = ProseState::with_peer(ambre_core::PeerId::new(2)).expect("a document");
    bob.import_snapshot(&alice.export_snapshot())
        .expect("the seed imports");
    // Bob writes more before, so his clock runs ahead of Alice's.
    let earlier = bob
        .handle_command(ProseCommand::SetImageAlt {
            block_id: image,
            alt: ambre_core::Validated::new("x"),
        })
        .update
        .expect("a delta");
    let from_alice = alice
        .handle_command(ProseCommand::ResizeImage {
            block_id: image,
            size: size(300.0, 30.0),
            lock_aspect: AspectLock::Free,
        })
        .update
        .expect("a delta");
    let from_bob = bob
        .handle_command(ProseCommand::ResizeImage {
            block_id: image,
            size: size(50.0, 500.0),
            lock_aspect: AspectLock::Free,
        })
        .update
        .expect("a delta");
    bob.apply_remote(&from_alice);
    alice.apply_remote(&earlier);
    alice.apply_remote(&from_bob);
    let (a, b) = (record(&alice, image).size, record(&bob, image).size);
    assert_eq!(a, b);
    assert!(a == size(300.0, 30.0) || a == size(50.0, 500.0), "{a:?}");
}

/// `PROSE-FEAT-209`: every alignment comes back from a round trip of the
/// document's bytes as it was written, the two the layout does not
/// honour included.
#[test]
fn every_alignment_survives_a_round_trip() {
    for align in [
        ImageAlign::Block,
        ImageAlign::Left,
        ImageAlign::Right,
        ImageAlign::Center,
    ] {
        let (mut state, image) = with_picture(1, &hash_of('a'));
        state.handle_command(ProseCommand::SetImageAlign {
            block_id: image,
            align,
        });
        let mut reader = ProseState::with_peer(ambre_core::PeerId::new(2)).expect("a document");
        reader
            .import_snapshot(&state.export_snapshot())
            .expect("it imports");
        assert_eq!(record(&reader, image).align, align);
    }
}

/// The upload the last drain asked for, with its bytes.
pub(crate) fn uploads(state: &mut ProseState) -> Vec<(Seq<Request>, Payload<MediaBytes>)> {
    state
        .take_media_requests()
        .into_iter()
        .filter_map(|request| match request {
            MediaRequest::Upload { id, data } => Some((id, data)),
            MediaRequest::Download { .. } => None,
        })
        .collect()
}

pub(crate) fn uploaded(address: &Validated<ContentHash>) -> RestEvent {
    RestEvent::MediaUploaded {
        document_id: ambre_core::id::Id::from_bytes([1; 16]),
        content_hash: address.clone(),
    }
}

/// `PROSE-FEAT-316`, `PROSE-FEAT-324`: a picture from a file is stored
/// first. Its block is written once the address comes back, and it shows
/// once the converter thread answers its decode.
#[test]
fn a_picture_from_a_file_is_written_once_its_address_comes_back() {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document");
    let first = state.root_blocks()[0];
    let outcome = state.handle_command(ProseCommand::InsertImageFile {
        parent_id: None,
        after_id: Some(first),
        data: Payload::new(png(30, 20)),
        alt: ambre_core::Validated::new("chosen"),
    });
    assert!(
        outcome.update.is_none(),
        "nothing is written before the address"
    );
    let [(id, data)] = &uploads(&mut state)[..] else {
        panic!("one upload");
    };
    assert_eq!(data.as_bytes(), png(30, 20).as_slice());
    assert_eq!(state.root_blocks().len(), 1);
    let outcome = state
        .handle_media_event(*id, uploaded(&hash_of('f')))
        .expect("the answer is this document's");
    assert!(outcome.update.is_some());
    let image = state.root_blocks()[1];
    let held = record(&state, image);
    assert_eq!(held.address, Some(hash_of('f')));
    assert_eq!(held.size, size(30.0, 20.0));
    assert_eq!(held.alt.as_str(), "chosen");
    // The PNG decodes on the converter thread too (`PROSE-FEAT-330`).
    assert_eq!(state.shown(&hash_of('f')), PictureShown::Waiting);
    assert_eq!(serve_decodes(&mut state).len(), 1);
    assert!(matches!(state.shown(&hash_of('f')), PictureShown::Ready(_)));
}

/// `CHROME-173`: the block a picture from a file writes, once its address
/// comes back, is one undo item. The undo takes the whole block back: it
/// reads as gone, as an undone block does.
#[test]
fn a_picture_from_a_file_is_one_undo_item() {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document");
    let first = state.root_blocks()[0];
    let _ = state.handle_command(ProseCommand::InsertImageFile {
        parent_id: None,
        after_id: Some(first),
        data: Payload::new(png(30, 20)),
        alt: ambre_core::Validated::new("chosen"),
    });
    let [(id, _)] = &uploads(&mut state)[..] else {
        panic!("one upload");
    };
    let _ = state.handle_media_event(*id, uploaded(&hash_of('f')));
    assert_eq!(state.root_blocks().len(), 2, "the picture is written");
    state.handle_command(ProseCommand::Undo);
    assert_eq!(state.root_blocks(), vec![first]);
    state.handle_command(ProseCommand::Redo);
    assert_eq!(state.root_blocks().len(), 2, "one redo writes it back");
}

/// `PROSE-FEAT-314`, `PROSE-FEAT-318`: a file this build cannot read is
/// refused before any byte leaves. One the media flow did not store is
/// named to the author and writes nothing.
#[test]
fn a_file_the_media_flow_did_not_store_writes_nothing_and_is_named() {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document");
    let refused = state.handle_command(ProseCommand::InsertImageFile {
        parent_id: None,
        after_id: None,
        data: Payload::new(b"not a picture".to_vec()),
        alt: ambre_core::Validated::default(),
    });
    assert_eq!(refusal(&refused), ProseRefusal::PictureUnreadable);
    assert!(uploads(&mut state).is_empty());
    state.handle_command(ProseCommand::InsertImageFile {
        parent_id: None,
        after_id: None,
        data: Payload::new(png(3, 3)),
        alt: ambre_core::Validated::default(),
    });
    let [(id, _)] = &uploads(&mut state)[..] else {
        panic!("one upload");
    };
    let before = state.export_snapshot();
    let outcome = state
        .handle_media_error(*id)
        .expect("the answer is this document's");
    assert_eq!(refusal(&outcome), ProseRefusal::PictureNotStored);
    assert!(outcome.update.is_none());
    assert_eq!(state.export_snapshot(), before);
}

/// `PROSE-IO-106`: the export holds its picture bytes under its cap. A
/// picture that would pass it is let go, and a smaller one after it is
/// still held.
#[test]
fn a_picture_past_the_export_cap_is_let_go() {
    let half = EXPORT_BYTES_CAP.get() / 2;
    let held = ambre_core::Count::<ambre_core::Octets>::new(half + 1);
    assert!(admits(ambre_core::Count::ZERO, held));
    assert!(!admits(held, held));
    assert!(admits(held, ambre_core::Count::new(half - 1)));
}

/// `PROSE-FEAT-326`: a picture chosen from a file leaves for the Sync
/// worker without the location, the camera and the comment it held.
#[test]
fn a_picture_from_a_file_is_stored_without_its_metadata() {
    use crate::logic::document::picture::tests::{contains, jpeg_with_metadata};
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document");
    state.handle_command(ProseCommand::InsertImageFile {
        parent_id: None,
        after_id: None,
        data: Payload::new(jpeg_with_metadata()),
        alt: ambre_core::Validated::default(),
    });
    let [(_, data)] = &uploads(&mut state)[..] else {
        panic!("one upload");
    };
    for left_out in [b"ACME".as_slice(), b"secret place", b"a secret comment"] {
        assert!(!contains(data.as_bytes(), left_out), "{left_out:?} left");
    }
}

/// `PROSE-FEAT-485`: a picture chosen before the user placed a caret lands
/// last. The announce of the session places none.
#[test]
fn a_picture_with_no_caret_lands_last() {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document");
    let first = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(first),
        init: crate::message::BlockInit::Paragraph,
        style_id: None,
    });
    let _ = state.announce();
    let _ = state.handle_command(ProseCommand::InsertImageFile {
        parent_id: None,
        after_id: None,
        data: Payload::new(png(3, 3)),
        alt: ambre_core::Validated::default(),
    });
    let [(id, _)] = &uploads(&mut state)[..] else {
        panic!("one upload");
    };
    let _ = state.handle_media_event(*id, uploaded(&hash_of('f')));
    let roots = state.root_blocks();
    assert_eq!(roots.len(), 3);
    assert_eq!(state.block_type_of(&roots[2]), Some(BlockType::Image));
}

/// `PROSE-186`, `PROSE-187`: a picture stands alone until the text runs beside
/// it. A word or a distance this build does not take reads as the default, and
/// the document keeps it.
#[test]
fn an_unknown_wrap_reads_as_alone_and_is_kept() {
    use crate::logic::outcome::tree_id;
    use crate::message::ImageWrap;
    use ambre_core::{PrintLength, Pt};
    let (mut state, block) = with_picture(1, &hash_of('a'));
    let fresh = record(&state, block);
    assert_eq!(fresh.wrap, Some(ImageWrap::Alone));
    assert_eq!(fresh.distance, PrintLength::<Pt>::new(8.5));
    state.handle_command(ProseCommand::SetImageWrap {
        block_id: block,
        wrap: ImageWrap::Side,
    });
    let distance = |state: &mut ProseState, points: f32| {
        state.handle_command(ProseCommand::SetImageDistance {
            block_id: block,
            distance: PrintLength::<Pt>::new(points),
        })
    };
    let _ = distance(&mut state, 12.0);
    for refused in [-1.0, 72.5, f32::NAN] {
        assert!(distance(&mut state, refused).update.is_none());
    }
    let beside = record(&state, block);
    assert_eq!(beside.wrap, Some(ImageWrap::Side));
    assert_eq!(beside.distance, PrintLength::<Pt>::new(12.0));
    let attrs = || {
        document::attrs_read(&document::blocks(&state.doc), &tree_id(block)).expect("the picture")
    };
    attrs().insert(AttrKey::ImageWrap, "tight").expect("a peer");
    attrs()
        .insert(AttrKey::ImageDistance, 1e300)
        .expect("a peer");
    state.doc.commit();
    let read = record(&state, block);
    assert_eq!(read.wrap, None);
    assert_eq!(read.distance, PrintLength::<Pt>::new(8.5));
    let mut copy = ProseState::with_peer(ambre_core::PeerId::new(2)).expect("a document");
    copy.import_snapshot(&state.export_snapshot())
        .expect("the document opens");
    let kept = document::attrs_read(&document::blocks(&copy.doc), &tree_id(block))
        .and_then(|attrs| document::read_string(&attrs, AttrKey::ImageWrap));
    assert_eq!(kept.as_deref(), Some("tight"));
    state.handle_command(ProseCommand::SetImageWrap {
        block_id: block,
        wrap: ImageWrap::Alone,
    });
    assert_eq!(record(&state, block).wrap, Some(ImageWrap::Alone));
}

/// `PROSE-FEAT-542`, `PROSE-FEAT-543`: the text goes beside a centred picture
/// by moving it to the left, and one undo takes both back. A side it stands at
/// already stays, and so does all the rest of the picture.
#[test]
fn the_text_beside_a_centred_picture_moves_it_to_the_left() {
    use crate::message::ImageWrap;
    for (stands, lands) in [
        (ImageAlign::Center, ImageAlign::Left),
        (ImageAlign::Right, ImageAlign::Right),
        (ImageAlign::Block, ImageAlign::Block),
    ] {
        let (mut state, block) = with_picture(1, &hash_of('a'));
        state.handle_command(ProseCommand::SetImageAlign {
            block_id: block,
            align: stands,
        });
        let was = record(&state, block);
        state.handle_command(ProseCommand::SetImageWrap {
            block_id: block,
            wrap: ImageWrap::Side,
        });
        let now = record(&state, block);
        assert_eq!((now.align, now.wrap), (lands, Some(ImageWrap::Side)));
        let rest = |record: ImageRecord| ImageRecord {
            align: ImageAlign::Block,
            wrap: None,
            ..record
        };
        assert_eq!(rest(now), rest(was));
        state.handle_command(ProseCommand::Undo);
        let back = record(&state, block);
        assert_eq!((back.align, back.wrap), (stands, Some(ImageWrap::Alone)));
    }
}
