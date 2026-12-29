use ambre_core::index::Pos;
use ambre_core::{Count, Elements, Rgba, Validated};
use kurbo::{Point, Size};

use crate::logic::command::{ImportSlot, InitContent, MediaRef, ToileCommand};
use crate::logic::document::values::{ElementKind, ElementStyle, ShapeKind};
use crate::logic::interop::{
    ContentHash, ImportBatch, ImportElement, ImportGroup, ImportGroupRank, ImportRef, MediaBlob,
};
use crate::logic::state::ToileState;

use super::{MediaEntries, PendingImports};
use crate::message::{ToileConstruct, ToileImport, ToileImportFormat};
use ambre_bus::interop::{
    ConversionProgress, InteropAnswer, InteropError, InteropFailure, InteropRequest, Outcome,
};

/// An import of `data` read as `format`, landing at `at`.
fn import_cmd(
    format: ToileImportFormat,
    data: ambre_core::Payload<ambre_client_core::FileBytes>,
    at: Point,
) -> ToileCommand {
    ToileCommand::Interop(InteropRequest::Import(ToileImport { format, data, at }))
}

/// The progress a slice reported, if it reported one.
fn progress_of(out: &crate::logic::command::ToileOutcome) -> Option<ConversionProgress> {
    out.display.iter().find_map(|e| match e {
        ToileEvent::Interop(InteropAnswer::Progress(progress)) => Some(*progress),
        _ => None,
    })
}

/// A `CreateElement` for a plain rect at `x`, used to fill import slots.
fn rect_cmd(x: f64) -> ToileCommand {
    ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Rect),
        at: Point::new(x, 0.0),
        size: Size::new(10.0, 10.0),
        content: InitContent::None,
        fill: None,
        correlate: None,
    }
}

#[test]
fn import_is_one_undo_group() {
    let mut st = ToileState::new();
    let batch = ImportBatch {
        commands: (0..5).map(|i| rect_cmd(i as f64 * 20.0)).collect(),
        styles: vec![None; 5],
        ..ImportBatch::new(ambre_bus::interop::FileFormat::Svg)
    };
    let (report, outcome) = st.apply_import(batch);
    assert_eq!(
        report
            .count(ToileConstruct::Element, Outcome::Carried)
            .get(),
        5
    );
    assert_eq!(st.element_count(), Count::<Elements>::new(5));
    assert!(outcome.update.is_some(), "one CRDT delta is broadcast");
    assert!(
        outcome.requests.is_empty(),
        "no media -> no service request"
    );
    // The single strongest invariant: one Undo empties the whole import.
    st.handle_command(ToileCommand::Undo);
    assert_eq!(st.element_count(), Count::<Elements>::ZERO);
}

#[test]
fn import_applies_styles_per_slot() {
    let mut st = ToileState::new();
    let style = ElementStyle {
        fill: Some(Rgba::from_bits(0x3366_CCFF)),
        ..ElementStyle::default()
    };
    let batch = ImportBatch {
        commands: vec![rect_cmd(0.0)],
        styles: vec![Some(style.clone())],
        ..ImportBatch::new(ambre_bus::interop::FileFormat::Svg)
    };
    let (report, _) = st.apply_import(batch);
    assert_eq!(
        report
            .count(ToileConstruct::Element, Outcome::Carried)
            .get(),
        1
    );
    // The one element carries the imported fill, not the default.
    let vp = st.derive_viewport();
    let fills: Vec<Option<Rgba>> = vp
        .nodes
        .iter()
        .filter_map(|n| match n {
            crate::logic::command::DisplayNode::Element(e) => Some(e.style.fill),
            _ => None,
        })
        .collect();
    assert_eq!(fills, vec![Some(Rgba::from_bits(0x3366_CCFF))]);
}

#[test]
fn import_rebuilds_nested_groups() {
    let mut st = ToileState::new();
    // Slots 0,1,2 are rects; group 0 = {0,1}; group 1 = {2, group 0}.
    let batch = ImportBatch {
        commands: vec![rect_cmd(0.0), rect_cmd(20.0), rect_cmd(40.0)],
        styles: vec![None; 3],
        groups: vec![
            ImportGroup {
                members: vec![
                    ImportRef::Slot(Pos::<ImportElement>::ZERO),
                    ImportRef::Slot(Pos::<ImportElement>::new(1)),
                ],
            },
            ImportGroup {
                members: vec![
                    ImportRef::Slot(Pos::<ImportElement>::new(2)),
                    ImportRef::Group(Pos::<ImportGroupRank>::ZERO),
                ],
            },
        ],
        ..ImportBatch::new(ambre_bus::interop::FileFormat::Svg)
    };
    let (report, _) = st.apply_import(batch);
    assert_eq!(
        report
            .count(ToileConstruct::Element, Outcome::Carried)
            .get(),
        3
    );
    // Three rects plus two group elements.
    assert_eq!(st.element_count(), Count::<Elements>::new(5));
    // Still one undo group: a single Undo removes every element AND group.
    st.handle_command(ToileCommand::Undo);
    assert_eq!(st.element_count(), Count::<Elements>::ZERO);
}

#[test]
fn import_seeds_the_media_map() {
    let mut st = ToileState::new();
    let batch = ImportBatch {
        commands: vec![rect_cmd(0.0)],
        styles: vec![None],
        media: vec![blob("img-hash", 32, 32, "image/png")],
        ..ImportBatch::new(ambre_bus::interop::FileFormat::Svg)
    };
    st.apply_import(batch);
    assert_eq!(st.media_count(), Count::<MediaEntries>::new(1));
    assert_eq!(
        st.media_meta(&hx("img-hash")),
        Some((32, 32, "image/png".to_owned()))
    );
}

/// The address a test names `label`: the hex of its bytes, padded with
/// zeros to sixty-four characters. Two labels give two addresses.
fn hx(label: &str) -> String {
    let hex: String = label.bytes().map(|b| format!("{b:02x}")).collect();
    format!("{hex:0<64}")
}

/// The address `label` names, as Sync hands it back.
fn hash_of(label: &str) -> Validated<ContentHash> {
    Validated::<ContentHash>::parse(hx(label)).expect("a label of at most 32 bytes")
}

fn blob(hash: &str, w: u32, h: u32, mime: &str) -> MediaBlob {
    MediaBlob {
        media: MediaRef::Stored(hash_of(hash)),
        plaintext: ambre_core::Payload::<ambre_core::MediaBytes>::new(vec![0u8; 4]),
        mime: ambre_core::MediaType::from(mime),
        size: ambre_core::Size::new(ambre_core::Px::new(w), ambre_core::Px::new(h)),
        thumb: ambre_core::Payload::<ambre_core::ThumbnailPng>::new(vec![1, 2, 3]),
    }
}

#[test]
fn seed_media_writes_load_info() {
    let mut st = ToileState::new();
    let n = st.seed_media(&[blob("abc", 640, 480, "image/png")]);
    assert_eq!(n, Count::<MediaEntries>::new(1));
    assert_eq!(st.media_count(), Count::<MediaEntries>::new(1));
    assert_eq!(
        st.media_meta(&hx("abc")),
        Some((640, 480, "image/png".to_owned()))
    );
}

#[test]
fn seed_media_dedups_repeated_hashes() {
    let mut st = ToileState::new();
    // Two blobs with the same content hash collapse to one entry (dedup).
    let n = st.seed_media(&[
        blob("dup", 10, 10, "image/png"),
        blob("dup", 10, 10, "image/png"),
    ]);
    assert_eq!(
        n,
        Count::<MediaEntries>::new(1),
        "identical hashes seed exactly one entry"
    );
    assert_eq!(st.media_count(), Count::<MediaEntries>::new(1));
    // A later seed of the same hash is a no-op (already present).
    assert_eq!(
        st.seed_media(&[blob("dup", 10, 10, "image/png")]),
        Count::<MediaEntries>::ZERO
    );
    assert_eq!(st.media_count(), Count::<MediaEntries>::new(1));
}

#[test]
fn seed_media_skips_unresolved_hash() {
    let mut st = ToileState::new();
    // An empty text spells no address, so no blob can carry one as a key.
    // A blob Sync has not answered yet carries its pending slot instead.
    assert_eq!(Validated::<ContentHash>::parse("").ok(), None);
    let pending = MediaBlob {
        media: MediaRef::Pending(Pos::<ImportSlot>::ZERO),
        ..blob("unused", 10, 10, "image/png")
    };
    let n = st.seed_media(&[pending]);
    assert_eq!(n, Count::<MediaEntries>::ZERO);
    assert_eq!(st.media_count(), Count::<MediaEntries>::ZERO);
}

/// `TOILE-IO-059`: the slot an import names a blob by until Sync answers
/// is refused as a key, the very slot the decoder mints included.
#[test]
fn a_placeholder_token_never_becomes_a_key() {
    let mut st = ToileState::new();
    st.command_decoded(import_cmd(
        ToileImportFormat::Image(ambre_core::MediaType::from("image/png")),
        ambre_core::Payload::new(solid_png(4, 4)),
        Point::ZERO,
    ));
    let minted = st.pending_imports[0].batch.media[0].clone();
    assert_eq!(minted.media.stored(), None, "{:?}", minted.media);
    let pending = MediaBlob {
        media: MediaRef::Pending(Pos::<ImportSlot>::ZERO.next()),
        ..blob("unused", 1, 1, "image/png")
    };
    assert_eq!(
        st.seed_media(&[minted, pending]),
        Count::<MediaEntries>::ZERO
    );
    assert_eq!(st.media_count(), Count::<MediaEntries>::ZERO);
    assert_eq!(
        st.seed_media(&[blob("realhash", 1, 1, "image/png")]),
        Count::<MediaEntries>::new(1)
    );
}

// -- command path (fast / async / failure) --------------------------------

use ambre_bus::RestEvent;
use ambre_core::id::{Document, Id};
use std::io::Cursor;

use crate::logic::command::{Request, ToileEvent, ToileOutcome, ToileRequest};
use ambre_core::Seq;

impl ToileState {
    /// Handle `cmd`, then answer the picture decode it asks for, if any.
    pub(crate) fn command_decoded(&mut self, cmd: ToileCommand) -> ToileOutcome {
        let out = self.handle_command(cmd);
        self.answer_decode(out)
    }

    /// Answer the picture decode `out` asks for, if any, with the images
    /// engine the host links (`TOILE-IO-131`).
    pub(crate) fn answer_decode(&mut self, out: ToileOutcome) -> ToileOutcome {
        let [ToileRequest::DecodePicture { id, request }] = &out.requests[..] else {
            return out;
        };
        let converter =
            ambre_convert::Converter::load(request.family(), &ambre_core::Payload::new(Vec::new()))
                .expect("the host links the engine");
        let thumb = match converter.convert(request) {
            Ok(ambre_convert::Converted::Pixels(pixels)) => Ok(pixels),
            _ => Err(ambre_convert::JobFailure::Refused),
        };
        self.handle_decoded(*id, thumb)
    }
}

/// A minimal solid-color PNG produced with the `image` crate (no fixture).
fn solid_png(w: u32, h: u32) -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(w, h, image::Rgba([10, 20, 30, 255]));
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .unwrap();
    bytes
}

fn first_upload_id(out: &ToileOutcome) -> Seq<Request> {
    match out.requests.first().expect("an upload request") {
        ToileRequest::UploadMedia { id, .. } => *id,
        _ => panic!("expected UploadMedia"),
    }
}

fn has_report(out: &ToileOutcome) -> bool {
    out.display.iter().any(|e| {
        matches!(
            e,
            ToileEvent::Interop(InteropAnswer::ImportCompleted { .. })
        )
    })
}

#[test]
fn svg_import_takes_the_fast_path() {
    let mut st = ToileState::new();
    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect x="0" y="0" width="5" height="5" fill="#ff0000"/></svg>"##;
    let out = st.handle_converted(import_cmd(
        ToileImportFormat::Svg,
        ambre_core::Payload::<ambre_client_core::FileBytes>::new(svg.to_vec()),
        Point::ZERO,
    ));
    // No media -> applied synchronously, one CRDT delta, no service request.
    assert!(out.update.is_some());
    assert!(out.requests.is_empty());
    assert!(has_report(&out), "an ImportReport is surfaced");
    assert_eq!(st.element_count(), Count::<Elements>::new(1));
    assert_eq!(st.pending_import_count(), Count::<PendingImports>::ZERO);
}

/// A file lands where the user dropped it, not at the coordinates it carried
/// (`TOILE-IO-023`).
#[test]
fn an_import_lands_on_the_drop_point() {
    let mut st = ToileState::new();
    // The rect sits at (40, 40) inside the drawing; dropped at (300, 200) it
    // must be the batch's top-left corner that moves there.
    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><rect x="40" y="40" width="5" height="5"/></svg>"##;
    st.handle_converted(import_cmd(
        ToileImportFormat::Svg,
        ambre_core::Payload::<ambre_client_core::FileBytes>::new(svg.to_vec()),
        Point::new(300.0, 200.0),
    ));
    let id = st
        .layer_order()
        .iter()
        .find_map(|n| match n {
            crate::logic::document::values::NodeId::Element(e) => Some(e.clone()),
            _ => None,
        })
        .expect("the import created one element");
    let r = st.bounds_of(&id).expect("the element has bounds");
    assert_eq!((r.x0, r.y0), (300.0, 200.0));
}

#[test]
fn a_broken_file_fails_without_touching_the_board() {
    let mut st = ToileState::new();
    let out = st.handle_converted(import_cmd(
        ToileImportFormat::Svg,
        ambre_core::Payload::<ambre_client_core::FileBytes>::new(b"this is not svg".to_vec()),
        Point::ZERO,
    ));
    assert!(
        out.display
            .iter()
            .any(|e| matches!(e, ToileEvent::Interop(InteropAnswer::Failed(_))))
    );
    assert!(out.update.is_none());
    assert_eq!(st.element_count(), Count::<Elements>::ZERO);
}

/// Covers `TOILE-IO-071`: an import onto a populated board leaves each
/// element it found there as it was.
///
/// The file carries a group, so the apply pass regroups and restyles. The
/// stored map of the earlier element is compared whole, before and after.
#[test]
fn an_import_leaves_the_board_it_lands_on_alone() {
    let mut st = ToileState::new();
    let held = st
        .handle_command(ToileCommand::CreateElement {
            kind: crate::logic::document::values::ElementKind::Shape(
                crate::logic::document::values::ShapeKind::Rect,
            ),
            at: Point::new(5.0, 5.0),
            size: kurbo::Size::new(40.0, 40.0),
            content: crate::logic::command::InitContent::None,
            fill: None,
            correlate: None,
        })
        .display
        .into_iter()
        .find_map(|e| match e {
            ToileEvent::ElementCreated { id, .. } => Some(id),
            _ => None,
        })
        .expect("a minted id");
    let before = st.element_map(&held).expect("held").map().get_deep_value();

    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><g><rect x="0" y="0" width="5" height="5" fill="#ff0000"/><rect x="10" y="0" width="5" height="5"/></g></svg>"##;
    st.handle_converted(import_cmd(
        ToileImportFormat::Svg,
        ambre_core::Payload::<ambre_client_core::FileBytes>::new(svg.to_vec()),
        Point::ZERO,
    ));
    assert!(
        st.element_count() > Count::<Elements>::new(1),
        "the file landed"
    );
    assert_eq!(
        st.element_map(&held).expect("held").map().get_deep_value(),
        before
    );
}

/// Covers `TOILE-IO-094`: JSON that is neither a Figma nor a Miro export
/// is refused by name, and the board is left as it was.
#[test]
fn json_of_neither_tool_is_refused_by_name() {
    let mut st = ToileState::new();
    let out = st.handle_converted(import_cmd(
        ToileImportFormat::Board,
        ambre_core::Payload::<ambre_client_core::FileBytes>::new(b"{\"name\":\"x\"}".to_vec()),
        Point::ZERO,
    ));
    assert!(out.update.is_none(), "the refusal wrote to the board");
    assert!(
        out.display.iter().any(|e| matches!(
            e,
            ToileEvent::Interop(InteropAnswer::Failed(InteropFailure {
                error: InteropError::ParseFailed(ambre_core::FileRefusal::OtherDocument),
                ..
            }))
        )),
        "{:?}",
        out.display
    );
    assert_eq!(st.element_count(), Count::<Elements>::ZERO);
}

/// An import of the board fixture `json` through the images engine the
/// host links, and its report.
fn import_board_fixture(st: &mut ToileState, json: &str) -> crate::message::ToileReport {
    let out = st.handle_converted(import_cmd(
        ToileImportFormat::Board,
        ambre_core::Payload::<ambre_client_core::FileBytes>::new(json.as_bytes().to_vec()),
        Point::ZERO,
    ));
    while st.has_pending_work() {
        st.resume();
    }
    out.display
        .iter()
        .find_map(|e| match e {
            ToileEvent::Interop(InteropAnswer::ImportCompleted { report }) => Some(report.clone()),
            _ => None,
        })
        .expect("the board lands in one call")
}

const FIGMA: &str = include_str!("../interop/fixtures/figma_board.json");
const MIRO: &str = include_str!("../interop/fixtures/miro_board.json");

/// Covers `TOILE-IO-140`, `TOILE-IO-015` and `TOILE-IO-143`. A Figma
/// frame lands titled and holding its children. The connector between
/// two mapped nodes lands, and one undo takes the whole file back.
#[test]
fn a_figma_board_lands_with_its_frames_and_connectors_in_one_undo() {
    let mut st = ToileState::new();
    let report = import_board_fixture(&mut st, FIGMA);
    assert_eq!(
        report
            .count(ToileConstruct::Element, Outcome::Carried)
            .get(),
        13,
        "the eleven nodes and the frames of the two pages"
    );
    for page in ["Page 1", "Page 2"] {
        assert!(
            st.frame_ids()
                .iter()
                .any(|f| st.frame_name(f).as_deref() == Some(page)),
            "a frame titled {page}"
        );
    }
    let frames: Vec<_> = st
        .frame_ids()
        .into_iter()
        .filter(|f| st.frame_name(f).as_deref() == Some("Sprint plan"))
        .collect();
    let [frame] = frames.as_slice() else {
        panic!("one frame is titled Sprint plan: {frames:?}");
    };
    assert_eq!(st.children_of(frame).len(), 5, "the five nodes it drew");
    assert_eq!(st.connector_ids().len(), 1);
    st.handle_command(ToileCommand::Undo);
    assert_eq!(st.element_count(), Count::<Elements>::ZERO);
    assert!(st.connector_ids().is_empty());
}

/// Covers `TOILE-IO-144`: a Miro item keeps its rotation, and a child
/// of a frame lands at its parent's corner plus its own offset.
#[test]
fn a_miro_board_keeps_its_rotation_and_its_frame() {
    let mut st = ToileState::new();
    import_board_fixture(&mut st, MIRO);
    let frames = st.frame_ids();
    let [frame] = frames.as_slice() else {
        panic!("one frame: {frames:?}");
    };
    assert_eq!(st.frame_name(frame).as_deref(), Some("Retro"));
    assert_eq!(
        st.children_of(frame).len(),
        2,
        "the sticky and the labelled shape"
    );
    let ids: Vec<_> = st.bounds.keys().cloned().collect();
    let turned = ids
        .into_iter()
        .filter_map(|id| st.element_map(&id))
        .map(|em| super::super::codec::rotation_of(&em).get())
        .filter(|r| (r - std::f64::consts::FRAC_PI_4).abs() < 1e-9)
        .count();
    assert_eq!(
        turned, 1,
        "the shape turns by 45 degrees, its label with it"
    );
    assert_eq!(st.connector_ids().len(), 1);
}

/// A 6 by 4 WebP picture, written by the lossless encoder of
/// `image-webp` at test time: the fixture is generated, never downloaded.
#[cfg(not(target_arch = "wasm32"))]
fn small_webp() -> Vec<u8> {
    let samples: Vec<u8> = [200, 30, 60].repeat(6 * 4);
    let mut bytes = Vec::new();
    image_webp::WebPEncoder::new(&mut bytes)
        .encode(&samples, 6, 4, image_webp::ColorType::Rgb8)
        .unwrap();
    bytes
}

/// A WebP drop waits on the images module, which decodes it. The board
/// uploads the PNG of those pixels, at the picture's own size. A PNG drop
/// waits on its thumbnail alone.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_webp_picture_lands_as_the_png_the_images_module_writes() {
    let webp = || {
        import_cmd(
            ToileImportFormat::Image(ambre_core::MediaType::from("image/webp")),
            ambre_core::Payload::<ambre_client_core::FileBytes>::new(small_webp()),
            Point::ZERO,
        )
    };
    assert_eq!(
        ToileState::conversion_family(&webp()),
        Some(ambre_core::ConverterFamily::Images)
    );
    let png = import_cmd(
        ToileImportFormat::Image(ambre_core::MediaType::from("image/png")),
        ambre_core::Payload::<ambre_client_core::FileBytes>::new(solid_png(2, 2)),
        Point::ZERO,
    );
    assert_eq!(ToileState::conversion_family(&png), None);
    let mut st = ToileState::new();
    let out = st.handle_converted(webp());
    let Some(ToileRequest::UploadMedia { data, .. }) = out.requests.first() else {
        panic!("a picture uploads its blob: {:?}", out.display);
    };
    let back = image::load_from_memory_with_format(data.as_bytes(), image::ImageFormat::Png)
        .expect("the blob is a PNG file");
    assert_eq!((back.width(), back.height()), (6, 4));
}

/// A JPEG of `width` by `height`, written by the encoder of the `image`
/// crate at test time.
#[cfg(not(target_arch = "wasm32"))]
fn small_jpeg(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new(&mut bytes)
        .encode_image(&image::RgbImage::from_pixel(
            width,
            height,
            image::Rgb([9, 99, 199]),
        ))
        .expect("a JPEG encodes");
    bytes
}

/// `TOILE-IO-131`: a JPEG or a PNG dropped on the board asks the converter
/// thread for its thumbnail and applies nothing. The answer lands the picture
/// where it was dropped: its file as it came, at its native size, and
/// the thumbnail as PNG.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_picture_waits_for_its_thumbnail_then_lands_where_it_was_dropped() {
    for (mime, file) in [
        ("image/jpeg", small_jpeg(600, 300)),
        ("image/png", solid_png(600, 300)),
    ] {
        let mut st = ToileState::new();
        let cmd = import_cmd(
            ToileImportFormat::Image(ambre_core::MediaType::from(mime)),
            ambre_core::Payload::<ambre_client_core::FileBytes>::new(file.clone()),
            Point::new(40.0, 50.0),
        );
        assert_eq!(ToileState::conversion_family(&cmd), None);
        let asked = st.handle_command(cmd);
        let [ToileRequest::DecodePicture { id, request }] = &asked.requests[..] else {
            panic!("one decode leaves: {:?}", asked.display);
        };
        let id = *id;
        assert_eq!(request.family(), ambre_core::ConverterFamily::Images);
        assert_eq!(st.element_count(), Count::<Elements>::ZERO);
        let out = st.answer_decode(asked);
        let Some(ToileRequest::UploadMedia { data, .. }) = out.requests.first() else {
            panic!("the picture uploads its blob: {:?}", out.display);
        };
        assert_eq!(
            data.as_bytes(),
            file.as_slice(),
            "the file is stored as it came"
        );
        let pending = st
            .pending_imports
            .first()
            .expect("the import waits on its upload");
        let blob = pending.batch.media.first().expect("one blob");
        assert_eq!(blob.mime, ambre_core::MediaType::from(mime));
        assert_eq!(
            blob.size,
            ambre_core::Size::new(ambre_core::Px::new(600), ambre_core::Px::new(300))
        );
        let back =
            image::load_from_memory_with_format(blob.thumb.as_bytes(), image::ImageFormat::Png)
                .expect("the thumbnail is a PNG file");
        assert_eq!((back.width(), back.height()), (256, 128));
        // A ticket the board does not hold answers nothing.
        assert!(
            st.handle_decoded(id, Err(ambre_convert::JobFailure::Refused))
                .display
                .is_empty()
        );
    }
}

/// `TOILE-IO-132`: offline on a first use, the images module does not
/// load. The insert fails with the reason, and the board is untouched.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_picture_whose_module_did_not_load_fails_and_changes_nothing() {
    for (mime, file) in [
        ("image/jpeg", small_jpeg(8, 8)),
        ("image/png", solid_png(8, 8)),
    ] {
        let mut st = ToileState::new();
        let out = st.handle_command(import_cmd(
            ToileImportFormat::Image(ambre_core::MediaType::from(mime)),
            ambre_core::Payload::<ambre_client_core::FileBytes>::new(file),
            Point::ZERO,
        ));
        let [ToileRequest::DecodePicture { id, .. }] = &out.requests[..] else {
            panic!("one decode leaves");
        };
        let before = st.export_snapshot();
        let out = st.handle_decoded(*id, Err(ambre_convert::JobFailure::Unavailable));
        assert!(out.requests.is_empty());
        assert!(out.update.is_none());
        assert!(
            out.display
                .iter()
                .any(|event| matches!(event, ToileEvent::Interop(InteropAnswer::Failed(_)))),
            "the user is told: {:?}",
            out.display
        );
        assert_eq!(st.element_count(), Count::<Elements>::ZERO);
        assert_eq!(st.export_snapshot(), before);
    }
}

/// A WebP picture whose module did not answer fails by name, and the
/// board stays as it was. The read leaves for the converter thread
/// first, and nothing lands before its answer (`ARCH-129`).
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_webp_picture_without_its_module_fails_and_changes_nothing() {
    let mut st = ToileState::new();
    let out = st.handle_conversion(import_cmd(
        ToileImportFormat::Image(ambre_core::MediaType::from("image/webp")),
        ambre_core::Payload::<ambre_client_core::FileBytes>::new(small_webp()),
        Point::ZERO,
    ));
    assert!(out.requests.is_empty());
    assert!(out.display.is_empty(), "nothing lands before the answer");
    let [(ticket, _)] = st.take_file_requests()[..] else {
        panic!("one read owed to the converter thread");
    };
    let out = st
        .handle_file_converted(ticket, Err(ambre_convert::ConvertError::Absent))
        .expect("the ticket is the board's");
    assert!(out.requests.is_empty());
    assert!(
        out.display
            .iter()
            .any(|event| matches!(event, ToileEvent::Interop(InteropAnswer::Failed(_)))),
        "the user is told: {:?}",
        out.display
    );
    assert_eq!(st.element_count(), Count::<Elements>::ZERO);
}

#[test]
fn image_import_defers_until_media_uploads() {
    let mut st = ToileState::new();
    let out = st.command_decoded(import_cmd(
        ToileImportFormat::Image(ambre_core::MediaType::from("image/png")),
        ambre_core::Payload::<ambre_client_core::FileBytes>::new(solid_png(8, 8)),
        Point::ZERO,
    ));
    // Async: one upload issued, nothing applied yet.
    assert_eq!(out.requests.len(), 1);
    assert!(out.update.is_none(), "board unchanged until media resolves");
    assert_eq!(st.element_count(), Count::<Elements>::ZERO);
    assert_eq!(st.pending_import_count(), Count::<PendingImports>::new(1));

    // Sync returns the real hash: the batch lands with it, no `pending:` left.
    let id = first_upload_id(&out);
    let done = st.handle_service_event(
        id,
        RestEvent::MediaUploaded {
            document_id: Id::<Document>::mint(),
            content_hash: hash_of("realhash"),
        },
    );
    assert!(has_report(&done));
    assert!(
        done.update.is_some(),
        "the applied batch broadcasts a delta"
    );
    assert_eq!(st.element_count(), Count::<Elements>::new(1));
    assert_eq!(st.media_count(), Count::<MediaEntries>::new(1));
    assert!(st.media_meta(&hx("realhash")).is_some());
    assert_eq!(st.pending_import_count(), Count::<PendingImports>::ZERO);
    // No command made this write, and it still offers its undo (`UNDO-006`).
    assert!(matches!(
        done.display.last(),
        Some(ToileEvent::UndoState {
            undo: ambre_core::Availability::Enabled,
            ..
        })
    ));
    // One Undo removes the whole (now-resolved) import.
    st.handle_command(ToileCommand::Undo);
    assert_eq!(st.element_count(), Count::<Elements>::ZERO);
}

/// Covers `TOILE-IO-031`: a picture on the board reaches the page as its
/// pixels.
///
/// The page reads the store the export fills from the board. With that
/// store it draws one 8x8 image; with an empty one it draws none.
#[cfg(feature = "pdf")]
#[test]
fn a_picture_reaches_the_page_as_pixels() {
    use ambre_draw::testing::{DrawOp, RecordingSurface};

    let mut st = ToileState::new();
    let out = st.command_decoded(import_cmd(
        ToileImportFormat::Image(ambre_core::MediaType::from("image/png")),
        ambre_core::Payload::<ambre_client_core::FileBytes>::new(solid_png(8, 8)),
        Point::ZERO,
    ));
    st.handle_service_event(
        first_upload_id(&out),
        RestEvent::MediaUploaded {
            document_id: Id::<Document>::mint(),
            content_hash: hash_of("realhash"),
        },
    );
    let pages = st.pdf_pages(crate::logic::interop::PageSize::default());
    let paint = |images: &ambre_core::hash::HashMap<
        ambre_core::Validated<ambre_core::ContentHash>,
        crate::ui::render::DecodedImage,
    >| {
        let mut s = RecordingSurface::new();
        crate::logic::interop::paint_page(
            &mut s,
            &pages[0],
            ambre_canvas::Theme::Light.palette(),
            &mut ambre_draw::FontContext::default(),
            &mut ambre_canvas::TextCache::new(),
            (images, &crate::ui::walk::StoredPictures::default()),
        );
        s.count(|op| {
            matches!(
                op,
                DrawOp::DrawImage { size, .. }
                    if (size.width.get(), size.height.get()) == (8, 8)
            )
        })
    };
    assert_eq!(paint(&st.decoded_media()).get(), 1, "the picture's pixels");
    assert_eq!(paint(&ambre_core::hash::HashMap::default()).get(), 0);
}

/// Covers `TOILE-IO-031` through the recording the Logic thread runs. The
/// page that draws a picture decodes it from the stored thumbnail, and
/// the file carries its pixels.
#[cfg(feature = "pdf")]
#[test]
fn a_recorded_page_decodes_its_picture() {
    let mut st = ToileState::new();
    let out = st.command_decoded(import_cmd(
        ToileImportFormat::Image(ambre_core::MediaType::from("image/png")),
        ambre_core::Payload::<ambre_client_core::FileBytes>::new(solid_png(8, 8)),
        Point::ZERO,
    ));
    st.handle_service_event(
        first_upload_id(&out),
        RestEvent::MediaUploaded {
            document_id: Id::<Document>::mint(),
            content_hash: hash_of("realhash"),
        },
    );
    let mut recording = st
        .record_deck(crate::logic::interop::PageSize::default())
        .expect("the picture makes a page");
    recording.record_next(&st, &mut ambre_draw::FontContext::default());
    assert!(recording.is_recorded());
    let document = recording.into_document();
    let sizes: Vec<_> = document
        .images
        .iter()
        .map(|image| (image.size.width.get(), image.size.height.get()))
        .collect();
    assert_eq!(sizes, vec![(8, 8)], "the picture's pixels reach the file");
}

/// A board holding one imported `w` x `h` picture, its full file, and a
/// deck recording of it.
#[cfg(feature = "pdf")]
fn a_deck_of_one_picture(
    w: u32,
    h: u32,
) -> (
    ambre_core::Payload<ambre_core::MediaBytes>,
    ToileState,
    crate::logic::interop::DeckRecording,
) {
    let mut st = ToileState::new();
    let file = solid_png(w, h);
    let out = st.command_decoded(import_cmd(
        ToileImportFormat::Image(ambre_core::MediaType::from("image/png")),
        ambre_core::Payload::<ambre_client_core::FileBytes>::new(file.clone()),
        Point::ZERO,
    ));
    st.handle_service_event(
        first_upload_id(&out),
        RestEvent::MediaUploaded {
            document_id: Id::<Document>::mint(),
            content_hash: hash_of("realhash"),
        },
    );
    let recording = st
        .record_deck(crate::logic::interop::PageSize::default())
        .expect("the picture makes a page");
    (ambre_core::Payload::new(file), st, recording)
}

/// The one download a deck recording asks for, by its id.
#[cfg(feature = "pdf")]
fn the_one_download(
    recording: &mut crate::logic::interop::DeckRecording,
) -> Seq<ambre_bus::Request> {
    let requests = recording.fetch_full();
    let [ToileRequest::DownloadMedia { id, content_hash }] = &requests[..] else {
        panic!("one download per picture, got {requests:?}");
    };
    assert_eq!(*content_hash, hash_of("realhash"), "it names the address");
    *id
}

/// Covers `TOILE-IO-100`. A deck recording asks for the stored file of
/// its picture, and records no page before the answer. It then draws that
/// file whole: the PDF carries the 600 x 400 picture, not the thumbnail
/// capped at a 256 px edge. The report counts no approximated picture.
#[cfg(feature = "pdf")]
#[test]
fn a_deck_page_draws_the_stored_file_at_full_resolution() {
    let (file, st, mut recording) = a_deck_of_one_picture(600, 400);
    let id = the_one_download(&mut recording);
    assert_eq!(
        recording.stage(),
        crate::logic::interop::DeckStage::Fetching,
        "no page before the file answered"
    );
    recording.answer(id, Some(file));
    assert_eq!(
        recording.stage(),
        crate::logic::interop::DeckStage::Recording
    );
    recording.record_next(&st, &mut ambre_draw::FontContext::default());
    let report = recording.report();
    let document = recording.into_document();
    let encoded: Vec<_> = document
        .encoded
        .iter()
        .map(|image| {
            (
                image.format,
                image.size.width.get(),
                image.size.height.get(),
            )
        })
        .collect();
    assert_eq!(
        encoded,
        vec![(ambre_draw::EncodedFormat::Png, 600, 400)],
        "the stored file reaches the page at its own size"
    );
    assert!(
        document.images.is_empty(),
        "no thumbnail is drawn beside it"
    );
    assert!(report.is_lossless(), "{report:?}");
}

/// Covers `TOILE-IO-133` while the stored files are fetched. A shape
/// dropped on the page while its stored file is owed reaches the board
/// and no page. The file equals the one recorded once the drop is undone.
#[cfg(feature = "pdf")]
#[test]
fn an_edit_while_the_files_are_fetched_reaches_no_page() {
    let (file, mut st, mut recording) = a_deck_of_one_picture(600, 400);
    let id = the_one_download(&mut recording);
    let out = st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Rect),
        at: Point::ZERO,
        size: kurbo::Size::new(50.0, 50.0),
        content: InitContent::None,
        fill: None,
        correlate: None,
    });
    assert!(out.update.is_some(), "the drop writes the board");
    recording.answer(id, Some(file.clone()));
    recording.record_next(&st, &mut ambre_draw::FontContext::default());
    let mid_fetch = recording.into_document();
    st.handle_command(ToileCommand::Undo);
    let mut again = st
        .record_deck(crate::logic::interop::PageSize::default())
        .expect("the picture makes a page");
    let id = the_one_download(&mut again);
    again.answer(id, Some(file));
    again.record_next(&st, &mut ambre_draw::FontContext::default());
    assert_eq!(
        mid_fetch,
        again.into_document(),
        "the file is the deck as asked"
    );
}

/// Covers `TOILE-IO-100`, the refusal. The Sync worker opens a blob or
/// answers an error: an altered ciphertext and a key that does not open
/// it both end there. Bytes that spell no picture are refused here too.
/// Either way the page never draws a broken file: it draws the
/// thumbnail, and the report names the picture as approximated.
#[cfg(feature = "pdf")]
#[test]
fn a_stored_file_that_did_not_open_falls_back_to_the_thumbnail_and_is_reported() {
    let answers = [
        None,
        Some(ambre_core::Payload::<ambre_core::MediaBytes>::new(
            b"\x89PNG not a picture".to_vec(),
        )),
    ];
    for data in answers {
        let (_, st, mut recording) = a_deck_of_one_picture(600, 400);
        let id = the_one_download(&mut recording);
        recording.answer(id, data);
        recording.record_next(&st, &mut ambre_draw::FontContext::default());
        let report = recording.report();
        assert_eq!(
            report.count(
                crate::message::ToileConstruct::Picture,
                ambre_bus::interop::Outcome::Approximated,
            ),
            Count::new(1),
            "the fallback is reported"
        );
        let document = recording.into_document();
        assert!(
            document.encoded.is_empty(),
            "no broken file reaches the page"
        );
        let sizes: Vec<_> = document
            .images
            .iter()
            .map(|image| (image.size.width.get(), image.size.height.get()))
            .collect();
        assert_eq!(sizes, vec![(256, 171)], "the thumbnail is drawn instead");
    }
}

/// Covers `TOILE-IO-100`: an answer the recording did not ask for is
/// not its own. A second export that settles the first stops the wait,
/// so the file still comes out from the thumbnail.
#[cfg(feature = "pdf")]
#[test]
fn a_deck_recording_takes_only_its_own_answers() {
    let (file, _st, mut recording) = a_deck_of_one_picture(600, 400);
    let id = the_one_download(&mut recording);
    recording.answer(ambre_bus::next_request(), Some(file));
    assert_eq!(recording.owes(id), Some(&hash_of("realhash")), "still owed");
    recording.stop_waiting();
    assert_eq!(
        recording.stage(),
        crate::logic::interop::DeckStage::Recording
    );
    recording.answer(id, None);
    assert_eq!(recording.owes(id), None, "a late answer is dropped");
}

/// `TOILE-IO-036`: the undo of a picture import takes back the entry it
/// seeded with its element, and a redo brings both back.
#[test]
fn undoing_an_image_import_takes_its_media_entry_back() {
    let mut st = ToileState::new();
    let out = st.command_decoded(import_cmd(
        ToileImportFormat::Image(ambre_core::MediaType::from("image/png")),
        ambre_core::Payload::<ambre_client_core::FileBytes>::new(solid_png(8, 8)),
        Point::ZERO,
    ));
    st.handle_service_event(
        first_upload_id(&out),
        RestEvent::MediaUploaded {
            document_id: Id::<Document>::mint(),
            content_hash: hash_of("realhash"),
        },
    );
    assert_eq!(
        (st.element_count(), st.media_count()),
        (Count::<Elements>::new(1), Count::<MediaEntries>::new(1))
    );
    st.handle_command(ToileCommand::Undo);
    assert_eq!(
        (st.element_count(), st.media_count()),
        (Count::<Elements>::ZERO, Count::<MediaEntries>::ZERO)
    );
    st.handle_command(ToileCommand::Redo);
    assert_eq!(
        (st.element_count(), st.media_count()),
        (Count::<Elements>::new(1), Count::<MediaEntries>::new(1))
    );
    assert!(st.media_meta(&hx("realhash")).is_some());
}

#[test]
fn a_failed_upload_aborts_the_pending_import() {
    let mut st = ToileState::new();
    let out = st.command_decoded(import_cmd(
        ToileImportFormat::Image(ambre_core::MediaType::from("image/png")),
        ambre_core::Payload::<ambre_client_core::FileBytes>::new(solid_png(8, 8)),
        Point::ZERO,
    ));
    let id = first_upload_id(&out);
    let failed = st.handle_service_error(
        id,
        ambre_core::ApiFailure::Relay {
            status: ambre_core::HttpStatus::new(500),
            code: None,
        },
    );
    assert!(
        failed
            .display
            .iter()
            .any(|e| matches!(e, ToileEvent::Interop(InteropAnswer::Failed(_))))
    );
    assert_eq!(
        st.element_count(),
        Count::<Elements>::ZERO,
        "board untouched (atomicity)"
    );
    assert_eq!(
        st.pending_import_count(),
        Count::<PendingImports>::ZERO,
        "the registry is drained"
    );
}

#[test]
fn a_stale_service_response_is_dropped() {
    let mut st = ToileState::new();
    // No pending import: a late MediaUploaded (import undone / doc reopened)
    // is dropped without panic and changes nothing.
    let out = st.handle_service_event(
        ambre_bus::next_request(),
        RestEvent::MediaUploaded {
            document_id: Id::<Document>::mint(),
            content_hash: hash_of("orphan"),
        },
    );
    assert!(out.display.is_empty());
    assert!(out.update.is_none());
    assert_eq!(st.element_count(), Count::<Elements>::ZERO);
}

// -- slicing (`TOILE-IO-028`) -------------------------------------------

/// Elements a large import carries: three slices and a bit.
const LARGE: usize = SLICE * 3 + 7;

/// [`IMPORT_SLICE`](super::IMPORT_SLICE) as a loop bound.
const SLICE: usize = super::IMPORT_SLICE.get().get() as usize;

fn large_import() -> ToileCommand {
    let mut svg = String::from(r#"<svg xmlns="http://www.w3.org/2000/svg">"#);
    for i in 0..LARGE {
        svg.push_str(&format!(r#"<rect x="{i}" y="0" width="5" height="5"/>"#));
    }
    svg.push_str("</svg>");
    import_cmd(
        ToileImportFormat::Svg,
        ambre_core::Payload::<ambre_client_core::FileBytes>::new(svg.into_bytes()),
        Point::ZERO,
    )
}

/// A large import applies one slice in the command, and the rest one slice
/// per `resume`. Each slice is a delta of its own, and only the last one
/// reports.
#[test]
fn a_large_import_lands_one_slice_at_a_time() {
    let mut st = ToileState::new();
    let first = st.handle_converted(large_import());
    assert!(first.update.is_some(), "the first slice is broadcast");
    assert!(!has_report(&first), "the import is not over");
    let mut reached = progress_of(&first).expect("the first slice reports its progress");
    assert_eq!(
        st.element_count(),
        Count::<Elements>::new(super::IMPORT_SLICE.get().get())
    );
    assert!(st.has_pending_work());
    let mut resumes = 0;
    let mut last = None;
    while st.has_pending_work() {
        let out = st.resume();
        assert!(out.update.is_some(), "every slice is broadcast");
        // `INTEROP-008`: each slice short of the end reports further on,
        // against the same total, and the last one reports instead.
        if st.has_pending_work() {
            let now = progress_of(&out).expect("a slice reports its progress");
            assert!(now.done() > reached.done(), "{now:?} after {reached:?}");
            assert_eq!(now.total(), reached.total());
            reached = now;
        } else {
            assert_eq!(progress_of(&out), None, "the report closes the import");
        }
        resumes += 1;
        last = Some(out);
    }
    // A unit is a create or a style, and the SVG converter styles every slot.
    assert_eq!(resumes, (2 * LARGE).div_ceil(SLICE) - 1);
    assert!(has_report(&last.expect("a last slice")));
    assert_eq!(st.element_count(), Count::<Elements>::of(LARGE));
    assert!(st.resume().update.is_none(), "nothing left to resume");
}

/// A camera move passes a running import: it reads nothing the import is
/// still writing, and the board stays responsive.
#[test]
fn a_camera_move_does_not_wait_for_the_import() {
    let mut st = ToileState::new();
    st.handle_converted(large_import());
    let out = st.handle_command(ToileCommand::SetViewport(crate::logic::index::Viewport {
        center: Point::ZERO,
        zoom: ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(0.5),
        size: Size::new(800.0, 600.0),
    }));
    assert!(out.update.is_none());
    assert_eq!(
        st.element_count(),
        Count::<Elements>::new(super::IMPORT_SLICE.get().get())
    );
    assert!(st.has_pending_work());
}

/// A command that writes the board lands the import whole first. Its one
/// delta carries the rest of the import and the edit, and a peer that
/// applies the deltas in order holds both.
#[test]
fn an_edit_lands_the_import_first_in_one_delta() {
    let mut st = ToileState::new();
    let mut peer = ToileState::new();
    let first = st.handle_converted(large_import());
    peer.apply_remote(&first.update.expect("first slice"));
    let edit = st.handle_command(rect_cmd(-100.0));
    assert!(!st.has_pending_work(), "the edit finished the import");
    assert!(has_report(&edit), "the edit's answer closes the import");
    peer.apply_remote(&edit.update.expect("one delta"));
    assert_eq!(st.element_count(), Count::<Elements>::of(LARGE + 1));
    assert_eq!(peer.element_count(), Count::<Elements>::of(LARGE + 1));
}

/// One Undo removes a sliced import whole: every slice shares one undo
/// group (`TOILE-IO-001`).
#[test]
fn undo_removes_a_sliced_import_whole() {
    let mut st = ToileState::new();
    st.handle_command(rect_cmd(-100.0));
    st.handle_converted(large_import());
    while st.has_pending_work() {
        st.resume();
    }
    assert_eq!(st.element_count(), Count::<Elements>::of(LARGE + 1));
    st.handle_command(ToileCommand::Undo);
    assert_eq!(
        st.element_count(),
        Count::<Elements>::new(1),
        "the earlier rect stays"
    );
}

/// An Undo that arrives mid-import lands the import first, then removes
/// it whole, never half of it.
#[test]
fn undo_mid_import_removes_it_whole() {
    let mut st = ToileState::new();
    st.handle_command(rect_cmd(-100.0));
    st.handle_converted(large_import());
    st.handle_command(ToileCommand::Undo);
    assert!(!st.has_pending_work());
    assert_eq!(st.element_count(), Count::<Elements>::new(1));
}

/// `TOILE-323`, audit `W467`: each group an import builds seeds its own box
/// alone, and the nested group built from it finds it. Two thousand groups
/// of two rects, then one group over the first two of them, each land with
/// a box.
#[test]
fn an_import_of_many_groups_seeds_each_box_once() {
    let mut st = ToileState::new();
    let pairs = 2_000;
    let slot = |at: usize| ImportRef::Slot(Pos::<ImportElement>::from_usize(at));
    let mut groups: Vec<ImportGroup> = (0..pairs)
        .map(|pair| ImportGroup {
            members: vec![slot(2 * pair), slot(2 * pair + 1)],
        })
        .collect();
    groups.push(ImportGroup {
        members: vec![
            ImportRef::Group(Pos::<ImportGroupRank>::ZERO),
            ImportRef::Group(Pos::<ImportGroupRank>::new(1)),
        ],
    });
    let batch = ImportBatch {
        commands: (0..2 * pairs)
            .map(|at| rect_cmd(at as f64 * 20.0))
            .collect(),
        styles: vec![None; 2 * pairs],
        groups,
        ..ImportBatch::new(ambre_bus::interop::FileFormat::Svg)
    };
    st.apply_import(batch);
    // The rects, a group per pair, and the group over two pairs.
    assert_eq!(
        st.element_count(),
        Count::<Elements>::of(2 * pairs + pairs + 1)
    );
}

/// `INTEROP-029`: a file past the bound, in any format, loads no module and
/// owes the converter nothing. It fails as too large and leaves the board as
/// it was.
#[test]
fn a_file_past_the_file_bound_is_refused_before_any_work() {
    let bound = usize::try_from(ambre_convert::FILE_MAX_SIZE.get()).expect("the bound fits");
    let data = ambre_core::Payload::<ambre_client_core::FileBytes>::new(vec![0; bound + 1]);
    let mut st = ToileState::new();
    for format in [
        ToileImportFormat::Svg,
        ToileImportFormat::Image(ambre_core::MediaType::from("image/webp")),
        ToileImportFormat::Board,
        ToileImportFormat::Pptx,
        ToileImportFormat::Odp,
    ] {
        let cmd = import_cmd(format, data.clone(), Point::ZERO);
        assert_eq!(ToileState::conversion_family(&cmd), None);
        let out = st.handle_conversion(cmd);
        assert!(out.update.is_none(), "{:?}", out.display);
        assert!(
            matches!(
                out.display.as_slice(),
                [ToileEvent::Interop(InteropAnswer::Failed(InteropFailure {
                    error: InteropError::TooLarge(size),
                    ..
                }))] if *size > ambre_convert::FILE_MAX_SIZE
            ),
            "{:?}",
            out.display
        );
        assert!(st.take_file_requests().is_empty());
    }
}
