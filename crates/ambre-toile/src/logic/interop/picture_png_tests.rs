use super::*;
use std::io::Cursor;

/// Pixels of `width` by `height` where every sample differs from its
/// neighbours, so each filter of a line has work.
fn mixed(width: u32, height: u32) -> Pixels {
    let rgba = (0..width * height * 4)
        .map(|i| (i.wrapping_mul(i).wrapping_mul(2_654_435_761) >> 24) as u8)
        .collect::<Vec<_>>();
    Pixels {
        size: Size::new(Px::new(width), Px::new(height)),
        rgba: Payload::new(rgba),
    }
}

/// A smooth picture, whose lines the filters pack to almost nothing.
fn smooth(width: u32, height: u32) -> Pixels {
    let rgba = (0..height)
        .flat_map(|y| (0..width).flat_map(move |x| [x as u8, y as u8, (x + y) as u8, 255]))
        .collect::<Vec<_>>();
    Pixels {
        size: Size::new(Px::new(width), Px::new(height)),
        rgba: Payload::new(rgba),
    }
}

/// `picture` as the `image` crate writes it.
fn written(picture: &image::DynamicImage) -> Payload<ThumbnailPng> {
    let mut out = Vec::new();
    picture
        .write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
        .expect("the encoder writes a picture");
    Payload::new(out)
}

/// A file this module writes reads back whole, here and in the `png` crate,
/// which the images module runs over a stored file.
#[test]
fn a_written_picture_reads_back_whole() {
    for pixels in [mixed(1, 1), mixed(7, 5), mixed(256, 3), smooth(256, 256)] {
        let file = encode(&pixels).expect("the samples fill the size");
        let theirs = image::load_from_memory_with_format(file.as_bytes(), image::ImageFormat::Png)
            .expect("a decoder of another hand reads the file");
        assert_eq!(theirs.to_rgba8().as_raw(), pixels.rgba.as_bytes());
        assert_eq!(decode_thumbnail(&file.into_role()), Some(pixels));
    }
    // A thumbnail lies in the document, so it packs as it did before.
    let pixels = smooth(256, 256);
    let file = encode(&pixels).expect("the samples fill the size");
    let picture = image::RgbaImage::from_raw(256, 256, pixels.rgba.as_bytes().to_vec())
        .expect("the samples fill the size");
    let theirs = written(&image::DynamicImage::ImageRgba8(picture));
    let (ours, theirs) = (file.as_bytes().len(), theirs.as_bytes().len());
    assert!(ours <= theirs + 64, "{ours} bytes against {theirs}");
}

/// The thumbnails of the boards written before this module: the encoder of
/// the `image` crate, in each colour type it was handed.
#[test]
fn a_thumbnail_of_an_older_build_reads() {
    let pixels = mixed(31, 17);
    let rgba = image::RgbaImage::from_raw(31, 17, pixels.rgba.as_bytes().to_vec())
        .expect("the samples fill the size");
    let rgba = image::DynamicImage::ImageRgba8(rgba);
    let shapes = [
        image::DynamicImage::ImageRgb8(rgba.to_rgb8()),
        image::DynamicImage::ImageLuma8(rgba.to_luma8()),
        image::DynamicImage::ImageLumaA8(rgba.to_luma_alpha8()),
        rgba,
    ];
    for picture in shapes {
        let read = decode_thumbnail(&written(&picture)).expect("the thumbnail reads");
        assert_eq!(read.size, pixels.size);
        assert_eq!(read.rgba.as_bytes(), picture.to_rgba8().as_raw());
    }
}

/// `TOILE-307`: a peer writes the thumbnail. A cut file, a header past the
/// edge and a stream longer than its header declares answer nothing.
#[test]
fn a_damaged_or_an_oversized_thumbnail_answers_nothing() {
    let file: Payload<ThumbnailPng> = encode(&smooth(8, 8)).expect("a file").into_role();
    let whole = file.as_bytes();
    for cut in 0..whole.len() {
        let part = whole.get(..cut).unwrap_or_default().to_vec();
        assert_eq!(decode_thumbnail(&Payload::new(part)), None, "cut at {cut}");
    }
    for at in 0..whole.len() {
        let mut turned = whole.to_vec();
        if let Some(byte) = turned.get_mut(at) {
            *byte ^= 0x41;
        }
        // Nothing to assert on the pixels: the read must end and stay within
        // the edge.
        if let Some(read) = decode_thumbnail(&Payload::new(turned)) {
            assert!(read.size.width <= THUMB_EDGE && read.size.height <= THUMB_EDGE);
        }
    }
    let past = encode(&smooth(257, 1)).expect("a file").into_role();
    assert_eq!(decode_thumbnail(&past), None);
    // A header of one line over a stream of eight.
    let mut short = whole.to_vec();
    if let Some(height) = short.get_mut(23) {
        *height = 1;
    }
    assert_eq!(decode_thumbnail(&Payload::new(short)), None);
}

/// Samples that do not fill the size, and an empty picture, make no file.
#[test]
fn samples_that_do_not_fill_the_size_make_no_file() {
    let mut pixels = mixed(4, 4);
    pixels.size = Size::new(Px::new(4), Px::new(5));
    assert_eq!(encode(&pixels), None);
    pixels.size = Size::new(Px::new(0), Px::new(0));
    pixels.rgba = Payload::new(Vec::new());
    assert_eq!(encode(&pixels), None);
}
