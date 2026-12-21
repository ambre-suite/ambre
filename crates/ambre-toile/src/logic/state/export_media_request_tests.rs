use crate::logic::command::{ToileCommand, ToileEvent};
use crate::logic::interop::{ContentHash, ImportBatch, MediaBlob};
use crate::message::MediaResolution;

use super::super::ToileState;
use ambre_core::Validated;

/// A media entry whose thumbnail is a real PNG, so the decode path under
/// test is the one that runs in the application.
/// The address of the one picture these boards carry.
const IMG: &str = "1111111111111111111111111111111111111111111111111111111111111111";

fn entry_with_thumb(hash: &str, w: u32, h: u32) -> MediaBlob {
    let img = image::RgbaImage::from_pixel(w, h, image::Rgba([9, 8, 7, 255]));
    let mut thumb = Vec::new();
    image::DynamicImage::ImageRgba8(img)
        .write_to(
            &mut std::io::Cursor::new(&mut thumb),
            image::ImageFormat::Png,
        )
        .unwrap();
    MediaBlob {
        media: crate::logic::command::MediaRef::Stored(
            Validated::<ContentHash>::parse(hash).expect("a hash"),
        ),
        plaintext: ambre_core::Payload::<ambre_core::MediaBytes>::new(vec![0u8; 4]),
        mime: ambre_core::MediaType::from("image/png"),
        size: ambre_core::Size::new(ambre_core::Px::new(w), ambre_core::Px::new(h)),
        thumb: ambre_core::Payload::<ambre_core::ThumbnailPng>::new(thumb),
    }
}

fn board_with_media(hash: &str, w: u32, h: u32) -> ToileState {
    let mut st = ToileState::new();
    st.apply_import(ImportBatch {
        media: vec![entry_with_thumb(hash, w, h)],
        ..ImportBatch::new(ambre_bus::interop::FileFormat::Svg)
    });
    st
}

/// The board answers a request with the thumbnail's own pixels
/// (`TOILE-IO-034`). This is the crossing the screen path was missing. The
/// pixels live on the Logic thread, and the store the render walk reads
/// lives on the UI one.
#[test]
fn a_media_request_answers_with_decoded_pixels() {
    let mut st = board_with_media(IMG, 4, 2);
    let out = st.handle_command(ToileCommand::RequestMedia {
        hashes: vec![Validated::<ContentHash>::parse(IMG).expect("a hash")],
        resolution: MediaResolution::Thumbnail,
    });
    let answer = out
        .display
        .iter()
        .find_map(|e| match e {
            ToileEvent::MediaDecoded {
                hash,
                size,
                pixels,
                resolution: MediaResolution::Thumbnail,
            } => Some((hash.clone(), *size, pixels.len())),
            _ => None,
        })
        .expect("the request is answered");
    assert_eq!(answer.0.as_str(), IMG);
    assert_eq!(
        answer.1,
        ambre_core::Size::new(ambre_core::Px::new(4), ambre_core::Px::new(2))
    );
    // RGBA8, row-major, no padding: exactly four bytes a texel.
    assert_eq!(
        answer.2,
        ambre_core::Count::<ambre_core::Octets>::new(4 * 2 * 4)
    );
}

/// `TOILE-307`, audit `P37`: a thumbnail past the thumbnail edge decodes
/// nothing, and the request is answered with nothing, so the element keeps
/// its placeholder. One at the edge still decodes.
#[test]
fn a_thumbnail_past_the_edge_decodes_nothing() {
    let edge = ambre_convert::images::THUMB_EDGE.get();
    let ask = |st: &mut ToileState| {
        st.handle_command(ToileCommand::RequestMedia {
            hashes: vec![Validated::<ContentHash>::parse(IMG).expect("a hash")],
            resolution: MediaResolution::Thumbnail,
        })
    };
    let mut over = board_with_media(IMG, edge + 1, 2);
    assert!(
        ask(&mut over).display.is_empty(),
        "a wide thumbnail decoded"
    );
    let mut at = board_with_media(IMG, edge, edge);
    assert!(
        ask(&mut at)
            .display
            .iter()
            .any(|e| matches!(e, ToileEvent::MediaDecoded { .. })),
        "a thumbnail at the edge decodes"
    );
}

/// The CRC-32 of a PNG chunk, over its type and its data.
fn png_crc(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// `TOILE-307`, audit `P37`: a PNG of a few bytes whose header declares
/// 11 000 by 11 000 pixels decodes nothing. A whole decode would ask for
/// some 480 MiB on the Logic thread.
#[test]
fn a_thumbnail_header_declaring_a_huge_picture_decodes_nothing() {
    let img = image::RgbaImage::from_pixel(1, 1, image::Rgba([9, 8, 7, 255]));
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    // The IHDR chunk follows the 8-byte signature: length, type, then the
    // width and the height, then its CRC over the type and the data.
    let side = 11_000_u32.to_be_bytes();
    png[16..20].copy_from_slice(&side);
    png[20..24].copy_from_slice(&side);
    let crc = png_crc(&png[12..29]).to_be_bytes();
    png[29..33].copy_from_slice(&crc);
    let thumb = ambre_core::Payload::<ambre_core::ThumbnailPng>::new(png);
    assert!(crate::logic::interop::decode_thumbnail(&thumb).is_none());
}

/// `TOILE-IO-103`: the board answers an address it does not carry with nothing. The element
/// then keeps the placeholder it was already painting, instead of leaving
/// the view to wait on a reply that never comes.
#[test]
fn an_unknown_address_is_answered_with_nothing() {
    let mut st = board_with_media(IMG, 2, 2);
    let out = st.handle_command(ToileCommand::RequestMedia {
        hashes: vec![Validated::<ContentHash>::parse("2".repeat(64)).expect("a hash")],
        resolution: MediaResolution::Thumbnail,
    });
    assert!(out.display.is_empty());
}

/// Asking for a picture changes no document state (`TOILE-IO-024`). The
/// command only reads, so it emits no CRDT update and nothing to persist.
#[test]
fn a_media_request_writes_nothing() {
    let mut st = board_with_media(IMG, 2, 2);
    let out = st.handle_command(ToileCommand::RequestMedia {
        hashes: vec![Validated::<ContentHash>::parse(IMG).expect("a hash")],
        resolution: MediaResolution::Thumbnail,
    });
    assert!(out.update.is_none(), "a read-only command exports no delta");
    assert!(
        !ToileCommand::RequestMedia {
            hashes: Vec::new(),
            resolution: MediaResolution::Full,
        }
        .is_mutating()
    );
}

/// `TOILE-IO-037`: a decoded picture never enters what local persistence
/// stores. The pixels go to the view, and the snapshot after the answer is
/// the snapshot before it, byte for byte, with no delta owed.
#[test]
fn a_decoded_picture_never_enters_the_persisted_document() {
    let mut st = board_with_media(IMG, 4, 2);
    let before = st.export_snapshot();
    let out = st.handle_command(ToileCommand::RequestMedia {
        hashes: vec![Validated::<ContentHash>::parse(IMG).expect("a hash")],
        resolution: MediaResolution::Thumbnail,
    });
    assert!(
        out.display
            .iter()
            .any(|e| matches!(e, ToileEvent::MediaDecoded { .. })),
        "the picture was decoded"
    );
    assert!(out.update.is_none(), "the answer owes persistence a delta");
    assert_eq!(
        st.export_snapshot(),
        before,
        "the decoded pixels reached the persisted document"
    );
}
