use super::*;
use ambre_core::Payload;

/// A minimal in-memory PNG of the given solid size, encoded with `image` so
/// the test never reads a fixture file for the decode path.
fn solid_png(w: u32, h: u32) -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(w, h, image::Rgba([10, 20, 30, 255]));
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
        .unwrap();
    bytes
}

#[test]
fn imports_one_image_with_thumbnail() {
    let png = solid_png(64, 48);
    let batch = import_raster(&Payload::new(png.clone()), &Limits::default()).unwrap();
    assert_eq!(batch.commands.len(), 1);
    assert_eq!(batch.media.len(), 1);

    let blob = &batch.media[0];
    assert_eq!(blob.size, ambre_core::Size::new(Px::new(64), Px::new(48)));
    assert_eq!(blob.mime.as_str(), "image/png");
    assert!(
        !blob.thumb.is_empty(),
        "a placeholder thumbnail is produced"
    );
    assert_eq!(
        blob.plaintext.as_bytes(),
        png,
        "full-res plaintext is preserved"
    );

    match &batch.commands[0] {
        ToileCommand::CreateElement {
            kind: ElementKind::Image,
            size,
            content: InitContent::Image(h),
            ..
        } => {
            assert_eq!(*size, Size::new(64.0, 48.0));
            assert_eq!(h, &blob.media, "element references its blob slot");
        }
        other => panic!("expected an image CreateElement, got {other:?}"),
    }
}

#[test]
fn oversized_image_aborts_atomically() {
    let png = solid_png(300, 20);
    let limits = Limits {
        max_image: ambre_core::Size::new(Px::new(256), Px::new(256)),
        ..Limits::default()
    };
    let err = import_raster(&Payload::new(png), &limits).unwrap_err();
    assert!(matches!(
        err,
        ImportError::ImageTooLarge { limit, .. } if limit == ambre_core::Size::new(Px::new(256), Px::new(256))
    ));
}

/// `TOILE-IO-052`: the picture is measured before it is expanded. The
/// bytes here carry a whole header and a truncated body, so a decoder that
/// expanded first would answer with a decode failure. Measured first, the
/// size is read off the header and the refusal names the bound.
#[test]
fn an_oversized_picture_is_refused_off_its_header() {
    let png = solid_png(300, 20);
    // Everything up to the first pixel chunk: the header is whole, the
    // image data is not there at all.
    let idat = png
        .windows(4)
        .position(|w| w == b"IDAT")
        .expect("a PNG data chunk");
    let header_only = png[..idat + 4].to_vec();
    let limits = Limits {
        max_image: ambre_core::Size::new(Px::new(256), Px::new(256)),
        ..Limits::default()
    };
    assert_eq!(
        import_raster(&Payload::new(header_only), &limits).unwrap_err(),
        ImportError::ImageTooLarge {
            size: ambre_core::Size::new(Px::new(300), Px::new(20)),
            limit: ambre_core::Size::new(Px::new(256), Px::new(256)),
        },
        "the picture was expanded before it was measured"
    );
}

#[test]
fn thumbnail_is_bounded() {
    let png = solid_png(1024, 512);
    let blob = decode_media(
        &Payload::new(png),
        &Limits::default(),
        MediaRef::Pending(Pos::<ImportSlot>::ZERO),
    )
    .unwrap();
    // The thumbnail decodes back to something within the max edge.
    let thumb = image::load_from_memory(blob.thumb.as_bytes()).unwrap();
    let edge = THUMB_MAX_EDGE.get();
    assert!(thumb.width() <= edge && thumb.height() <= edge);
}

/// `TOILE-IO-102`: a picture smaller than the thumbnail edge keeps its own size: the
/// placeholder never holds more pixels than the picture.
#[test]
fn a_small_picture_is_not_inflated() {
    let blob = decode_media(
        &Payload::new(solid_png(8, 4)),
        &Limits::default(),
        MediaRef::Pending(Pos::<ImportSlot>::ZERO),
    )
    .unwrap();
    let thumb = image::load_from_memory(blob.thumb.as_bytes()).unwrap();
    assert_eq!((thumb.width(), thumb.height()), (8, 4));
}

#[test]
fn garbage_bytes_fail_to_decode() {
    let err = import_raster(&Payload::new(vec![0u8, 1, 2, 3]), &Limits::default()).unwrap_err();
    assert!(matches!(err, ImportError::Decode(_)));
}

/// `TOILE-IO-206`, audit `W472`: a JPEG leaves its EXIF block and its
/// comment behind at insert, and keeps JFIF and every byte of its picture.
/// A file whose markers do not read is kept whole.
#[test]
fn a_jpeg_keeps_its_picture_and_drops_its_camera_blocks() {
    let picture = image::RgbImage::from_pixel(8, 8, image::Rgb([200, 40, 10]));
    let mut jpeg = Vec::new();
    image::DynamicImage::ImageRgb8(picture)
        .write_to(&mut Cursor::new(&mut jpeg), ImageFormat::Jpeg)
        .expect("a JPEG");
    let segment = |marker: u8, body: &[u8]| {
        let length = u16::try_from(body.len() + 2).expect("a short block");
        let mut out = vec![0xFF, marker];
        out.extend_from_slice(&length.to_be_bytes());
        out.extend_from_slice(body);
        out
    };
    let mut tagged = jpeg[..2].to_vec();
    tagged.extend(segment(0xE1, b"Exif\0\0GPS 48.85N 2.35E"));
    tagged.extend(segment(0xFE, b"taken at home"));
    tagged.extend_from_slice(&jpeg[2..]);

    let strip = |bytes: &[u8]| {
        jpeg_without_metadata(&Payload::new(bytes.to_vec()))
            .as_bytes()
            .to_vec()
    };
    let kept = strip(&tagged);
    let holds = |bytes: &[u8], needle: &[u8]| bytes.windows(needle.len()).any(|w| w == needle);
    assert!(!holds(&kept, b"GPS") && !holds(&kept, b"taken at home"));
    assert_eq!(kept, strip(&jpeg), "the same picture is left");
    assert!(holds(&kept, b"JFIF"), "the JFIF block stays");
    let decoded = |bytes: &[u8]| image::load_from_memory(bytes).expect("a JPEG").to_rgb8();
    assert_eq!(decoded(&kept), decoded(&jpeg));
    assert_eq!(strip(b"\xFF\xD8\xFF"), b"\xFF\xD8\xFF".to_vec());
}

/// `TOILE-325`, audit `W468`: once the pictures of one import take the
/// decode budget, no further picture decodes. Three pictures at the edge
/// bound leave room, and a fourth spends it.
#[test]
fn an_import_stops_decoding_at_its_budget() {
    let edge = Px::<Image>::new(8_192);
    let blob = || MediaBlob {
        media: MediaRef::Pending(ambre_core::index::Pos::ZERO),
        plaintext: Payload::new(Vec::new()),
        mime: ambre_core::MediaType::from("image/png"),
        size: ambre_core::Size::new(edge, edge),
        thumb: Payload::new(Vec::new()),
    };
    let three: Vec<MediaBlob> = (0..3).map(|_| blob()).collect();
    assert!(within_decode_budget(&three).is_ok());
    let four: Vec<MediaBlob> = (0..4).map(|_| blob()).collect();
    assert!(matches!(
        within_decode_budget(&four),
        Err(ImportError::Decode(_))
    ));
}
