use super::*;
use crate::logic::command::{ToileCommand, ToileEvent};
use crate::logic::interop::{ImportBatch, MediaBlob};
use ambre_core::id::{Document, Id};

/// The address of the picture a board of these tests carries.
fn address(digit: char) -> Validated<ContentHash> {
    Validated::<ContentHash>::parse(digit.to_string().repeat(64)).expect("a hash")
}

/// A PNG file of `w` by `h` pixels.
fn png(w: u32, h: u32) -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(w, h, image::Rgba([9, 8, 7, 255]));
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgba8(img)
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .expect("a PNG encodes");
    bytes
}

/// A board that carries one media entry per digit, each with a thumbnail.
fn board(digits: &str) -> ToileState {
    let mut st = ToileState::new();
    st.apply_import(ImportBatch {
        media: digits
            .chars()
            .map(|digit| MediaBlob {
                media: crate::logic::command::MediaRef::Stored(address(digit)),
                plaintext: Payload::<MediaBytes>::new(vec![0u8; 4]),
                mime: ambre_core::MediaType::from("image/png"),
                size: Size::new(Px::new(2048), Px::new(1024)),
                thumb: ambre_core::Payload::<ambre_core::ThumbnailPng>::new(png(256, 128)),
            })
            .collect(),
        ..ImportBatch::new(ambre_bus::interop::FileFormat::Svg)
    });
    st
}

fn ask_full(st: &mut ToileState, digits: &str) -> ToileOutcome {
    st.handle_command(ToileCommand::RequestMedia {
        hashes: digits.chars().map(address).collect(),
        resolution: MediaResolution::Full,
    })
}

/// The ids of the downloads an outcome orders, by address.
fn downloads(out: &ToileOutcome) -> Vec<(Seq<Request>, Validated<ContentHash>)> {
    out.requests
        .iter()
        .filter_map(|r| match r {
            ToileRequest::DownloadMedia { id, content_hash } => Some((*id, content_hash.clone())),
            _ => None,
        })
        .collect()
}

/// The file the Sync worker opened for `hash`.
fn downloaded(hash: &Validated<ContentHash>, data: Vec<u8>) -> RestEvent {
    RestEvent::MediaDownloaded {
        document_id: Id::<Document>::from_bytes([1; 16]),
        content_hash: hash.clone(),
        data: Payload::new(data),
    }
}

/// The full pictures an outcome carries to the view: address and size.
fn full_answers(out: &ToileOutcome) -> Vec<(Validated<ContentHash>, Size<Px<Image>>)> {
    out.display
        .iter()
        .filter_map(|e| match e {
            ToileEvent::MediaDecoded {
                hash,
                size,
                resolution: MediaResolution::Full,
                ..
            } => Some((hash.clone(), *size)),
            _ => None,
        })
        .collect()
}

/// Run a decode through the images engine the host links, as the converter
/// thread runs it.
fn convert(
    request: &ambre_convert::Conversion,
) -> Result<ambre_convert::images::Pixels, ambre_convert::JobFailure> {
    let converter = ambre_convert::Converter::load(
        ambre_core::ConverterFamily::Images,
        &ambre_core::Payload::new(Vec::new()),
    )
    .expect("the host links the images engine");
    match converter.convert(request) {
        Ok(ambre_convert::Converted::Pixels(pixels)) => Ok(pixels),
        _ => Err(ambre_convert::JobFailure::Refused),
    }
}

/// Fetch and decode the picture `digit` of `st` at full resolution, and
/// answer the outcome that carries it to the view.
fn sharpen(st: &mut ToileState, digit: char, file: Vec<u8>) -> ToileOutcome {
    let asked = ask_full(st, &digit.to_string());
    let [(id, hash)] = &downloads(&asked)[..] else {
        panic!("one download leaves");
    };
    let fetched = st.handle_service_event(*id, downloaded(hash, file));
    let [
        ToileRequest::DecodePicture {
            id: ticket,
            request,
        },
    ] = &fetched.requests[..]
    else {
        panic!("one decode leaves");
    };
    st.handle_decoded(*ticket, convert(request))
}

/// `TOILE-IO-035`: a request at full resolution orders the download and
/// answers no pixel yet, so the view keeps painting the thumbnail. A repeat
/// while the download is in flight orders nothing more.
#[test]
fn a_full_request_orders_a_download_and_answers_nothing_yet() {
    let mut st = board("1");
    let out = ask_full(&mut st, "1");
    assert!(out.display.is_empty(), "no pixel before the file lands");
    assert_eq!(
        downloads(&out)
            .into_iter()
            .map(|(_, hash)| hash)
            .collect::<Vec<_>>(),
        vec![address('1')]
    );
    assert!(out.update.is_none(), "a read writes no delta");
    let again = ask_full(&mut st, "1");
    assert!(again.requests.is_empty() && again.display.is_empty());
}

/// `TOILE-IO-103`: an address the board does not carry orders no download.
#[test]
fn an_unknown_address_orders_no_download() {
    let mut st = board("1");
    let out = ask_full(&mut st, "2");
    assert!(out.requests.is_empty() && out.display.is_empty());
}

/// `TOILE-IO-208`: the downloaded file leaves for the converter thread,
/// scaled to the sharp edge with its ratio kept. A file within the edge
/// keeps its size.
#[test]
fn a_downloaded_file_is_decoded_at_the_sharp_edge() {
    for ((w, h), expected) in [((2048, 1024), (1024, 512)), ((600, 300), (600, 300))] {
        let mut st = board("1");
        let asked = ask_full(&mut st, "1");
        let [(id, hash)] = &downloads(&asked)[..] else {
            panic!("one download leaves");
        };
        let out = st.handle_service_event(*id, downloaded(hash, png(w, h)));
        let [
            ToileRequest::DecodePicture {
                request: ambre_convert::Conversion::DecodePng(decode),
                ..
            },
        ] = &out.requests[..]
        else {
            panic!("one PNG decode leaves: {:?}", out.requests);
        };
        assert_eq!(
            decode.size,
            Size::new(Px::new(expected.0), Px::new(expected.1))
        );
        assert!(out.display.is_empty(), "the Logic thread decoded nothing");
    }
}

/// `TOILE-IO-208`: the decoded file reaches the view as a full picture, at
/// the size the converter answered.
#[test]
fn a_decoded_file_reaches_the_view_at_full_resolution() {
    let mut st = board("1");
    let out = sharpen(&mut st, '1', png(2048, 1024));
    assert_eq!(
        full_answers(&out),
        vec![(address('1'), Size::new(Px::new(1024), Px::new(512)))]
    );
}

/// `TOILE-IO-212`: a full picture asked again answers from the cache of the
/// board, and orders no download.
#[test]
fn a_full_picture_asked_again_is_answered_from_the_cache() {
    let mut st = board("1");
    sharpen(&mut st, '1', png(2048, 1024));
    let again = ask_full(&mut st, "1");
    assert!(again.requests.is_empty(), "no second download");
    assert_eq!(
        full_answers(&again),
        vec![(address('1'), Size::new(Px::new(1024), Px::new(512)))]
    );
}

/// `TOILE-IO-211`: a download the relay did not serve leaves the thumbnail,
/// and the address is not asked for again.
#[test]
fn a_file_that_does_not_arrive_is_not_asked_again() {
    let mut st = board("1");
    let asked = ask_full(&mut st, "1");
    let [(id, _)] = &downloads(&asked)[..] else {
        panic!("one download leaves");
    };
    let failed = st.handle_service_error(*id, ambre_core::ApiFailure::NoAnswer);
    assert!(failed.display.is_empty(), "no error reaches the board");
    let again = ask_full(&mut st, "1");
    assert!(again.requests.is_empty() && again.display.is_empty());
}

/// `TOILE-IO-211`: a file that does not decode, here or in the module, leaves
/// the thumbnail, and the address is not asked for again.
#[test]
fn a_file_that_does_not_decode_is_not_asked_again() {
    // Not a picture: no decode leaves.
    let mut st = board("1");
    let asked = ask_full(&mut st, "1");
    let [(id, hash)] = &downloads(&asked)[..] else {
        panic!("one download leaves");
    };
    let out = st.handle_service_event(*id, downloaded(hash, b"not a picture".to_vec()));
    assert!(out.requests.is_empty() && out.display.is_empty());
    let again = ask_full(&mut st, "1");
    assert!(again.requests.is_empty() && again.display.is_empty());

    // A file the module refused.
    let mut st = board("1");
    let asked = ask_full(&mut st, "1");
    let [(id, hash)] = &downloads(&asked)[..] else {
        panic!("one download leaves");
    };
    let fetched = st.handle_service_event(*id, downloaded(hash, png(600, 300)));
    let [ToileRequest::DecodePicture { id: ticket, .. }] = &fetched.requests[..] else {
        panic!("one decode leaves");
    };
    let out = st.handle_decoded(*ticket, Err(ambre_convert::JobFailure::Refused));
    assert!(out.display.is_empty() && out.requests.is_empty());
    let again = ask_full(&mut st, "1");
    assert!(again.requests.is_empty() && again.display.is_empty());
}

/// `TOILE-324`: past the slots of the cache, an address waits, and leaves
/// as soon as a slot frees. The view asks once, and is answered all the same.
#[test]
fn an_address_past_the_slots_waits_for_a_free_one() {
    let digits = "123456789";
    let mut st = board(digits);
    let out = ask_full(&mut st, digits);
    let first = downloads(&out);
    assert_eq!(first.len(), 8, "eight slots, eight downloads");
    let (id, _) = first.first().cloned().expect("a download");
    let freed = st.handle_service_error(id, ambre_core::ApiFailure::NoAnswer);
    assert_eq!(
        downloads(&freed)
            .into_iter()
            .map(|(_, hash)| hash)
            .collect::<Vec<_>>(),
        vec![address('9')]
    );
}

/// A ticket this board does not hold answers nothing, and an import decode
/// still reaches the import path.
#[test]
fn a_stale_ticket_answers_nothing() {
    let mut st = board("1");
    let out = st.full_decoded(
        ambre_bus::next_request(),
        Err(ambre_convert::JobFailure::Refused),
    );
    assert!(out.display.is_empty() && out.requests.is_empty());
}

/// `TOILE-IO-213`: a picture shown at full resolution writes nothing to the
/// document. No step of the fetch and the decode owes a delta, and the
/// snapshot after the answer is the snapshot before it, byte for byte.
#[test]
fn a_full_picture_never_enters_the_document() {
    let mut st = board("1");
    let before = st.export_snapshot();
    let asked = ask_full(&mut st, "1");
    let [(id, hash)] = &downloads(&asked)[..] else {
        panic!("one download leaves");
    };
    let fetched = st.handle_service_event(*id, downloaded(hash, png(2048, 1024)));
    let [
        ToileRequest::DecodePicture {
            id: ticket,
            request,
        },
    ] = &fetched.requests[..]
    else {
        panic!("one decode leaves");
    };
    let answered = st.handle_decoded(*ticket, convert(request));
    assert_eq!(full_answers(&answered).len(), 1, "the picture was shown");
    for out in [&asked, &fetched, &answered] {
        assert!(out.update.is_none(), "a step owes persistence a delta");
    }
    assert_eq!(
        st.export_snapshot(),
        before,
        "the pixels reached the document"
    );
}
