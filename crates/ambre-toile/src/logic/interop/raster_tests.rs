use super::*;
use ambre_convert::Converted;
use ambre_core::Payload;
use ambre_core::index::Pos;
use image::ImageFormat;
use std::io::Cursor;

use crate::logic::command::ImportSlot;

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

/// The blob of `file` as a drop makes it: the header read here, the thumbnail
/// decoded by the images module.
fn blob_of(file: Vec<u8>) -> MediaBlob {
    let file = Payload::new(file);
    let limits = Limits::default();
    let (format, size) = stored_header(&file).expect("the header reads");
    let request = decode_request(
        file.clone(),
        format,
        ambre_convert::images::thumb_size(size),
        &limits,
    );
    let converter = ambre_convert::Converter::load(request.family(), &Payload::new(Vec::new()))
        .expect("the host links the engine");
    let Ok(Converted::Pixels(thumb)) = converter.convert(&request) else {
        panic!("the module decodes the thumbnail");
    };
    picture_blob(
        &file,
        &thumb,
        &limits,
        MediaRef::Pending(Pos::<ImportSlot>::ZERO),
    )
    .expect("the picture is within the bounds")
}

/// One pixel, for a refusal that reads no thumbnail.
fn dot() -> Pixels {
    Pixels {
        size: ambre_core::Size::new(Px::new(1), Px::new(1)),
        rgba: Payload::new(vec![0; 4]),
    }
}

#[test]
fn imports_one_image_with_thumbnail() {
    let png = solid_png(64, 48);
    let batch = raster_batch(blob_of(png.clone()));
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

/// `TOILE-IO-052`: the picture is measured off its header. The bytes here
/// carry a whole header and no pixel, so nothing could have expanded them.
#[test]
fn an_oversized_picture_is_refused_off_its_header() {
    let png = solid_png(300, 20);
    // Everything up to the first pixel chunk: the header is whole, the
    // image data is not there at all.
    let idat = png
        .windows(4)
        .position(|w| w == b"IDAT")
        .expect("a PNG data chunk");
    let header_only = Payload::new(png[..idat + 4].to_vec());
    let limits = Limits {
        max_image: ambre_core::Size::new(Px::new(256), Px::new(256)),
        ..Limits::default()
    };
    let slot = MediaRef::Pending(Pos::<ImportSlot>::ZERO);
    assert_eq!(
        picture_blob(&header_only, &dot(), &limits, slot).unwrap_err(),
        ImportError::ImageTooLarge {
            size: ambre_core::Size::new(Px::new(300), Px::new(20)),
            limit: ambre_core::Size::new(Px::new(256), Px::new(256)),
        }
    );
    assert!(pasted_picture(&header_only, &limits).is_none());
}

#[test]
fn thumbnail_is_bounded() {
    let blob = blob_of(solid_png(1024, 512));
    let thumb = image::load_from_memory(blob.thumb.as_bytes()).unwrap();
    assert_eq!((thumb.width(), thumb.height()), (256, 128));
}

/// `TOILE-IO-102`: a picture smaller than the thumbnail edge keeps its own size: the
/// placeholder never holds more pixels than the picture.
#[test]
fn a_small_picture_is_not_inflated() {
    let blob = blob_of(solid_png(8, 4));
    let thumb = image::load_from_memory(blob.thumb.as_bytes()).unwrap();
    assert_eq!((thumb.width(), thumb.height()), (8, 4));
}

#[test]
fn garbage_bytes_fail_to_decode() {
    let garbage = Payload::new(vec![0u8, 1, 2, 3]);
    let slot = MediaRef::Pending(Pos::<ImportSlot>::ZERO);
    let err = picture_blob(&garbage, &dot(), &Limits::default(), slot).unwrap_err();
    assert!(matches!(err, ImportError::Decode(_)));
}

/// `TOILE-IO-206`, audit `W472`: a JPEG leaves its EXIF block and its
/// comment behind at insert. It keeps JFIF, its orientation and every byte of
/// its picture. A PNG leaves its words. A file whose markers do not read is
/// stored nowhere.
#[test]
fn a_picture_keeps_its_samples_and_drops_its_metadata() {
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
        let kept = without_metadata(&Payload::new(bytes.to_vec()));
        kept.map(|kept| kept.as_bytes().to_vec())
    };
    let kept = strip(&tagged).expect("it reads");
    let holds = |bytes: &[u8], needle: &[u8]| bytes.windows(needle.len()).any(|w| w == needle);
    assert!(!holds(&kept, b"GPS") && !holds(&kept, b"taken at home"));
    assert_eq!(
        Some(&kept),
        strip(&jpeg).as_ref(),
        "the same picture is left"
    );
    assert!(holds(&kept, b"JFIF"), "the JFIF block stays");
    let decoded = |bytes: &[u8]| image::load_from_memory(bytes).expect("a JPEG").to_rgb8();
    assert_eq!(decoded(&kept), decoded(&jpeg));
    assert_eq!(strip(b"\xFF\xD8\xFF"), None);

    let turn = ambre_convert::jpeg::Orientation::Rotate90;
    let mut turned = jpeg[..2].to_vec();
    turned.extend(ambre_convert::picture::orientation_segment(turn));
    turned.extend_from_slice(&tagged[2..]);
    let kept = strip(&turned).expect("it reads");
    let kept = Payload::<ambre_core::MediaBytes>::new(kept);
    assert_eq!(ambre_convert::picture::orientation_of(&kept), turn);

    // The words of a PNG stand after its header, thirty-three bytes in.
    let plain = solid_png(8, 8);
    let words = b"\0\0\0\x0ctEXtAuthor\0Alice0000";
    let mut named = plain[..33].to_vec();
    named.extend_from_slice(words);
    named.extend_from_slice(&plain[33..]);
    assert!(holds(&named, b"Alice"));
    assert_eq!(strip(&named), Some(plain));
}
