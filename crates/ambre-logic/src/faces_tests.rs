use super::*;
use image::{ImageFormat, Rgb, RgbImage};
use std::io::Cursor;

fn jpeg((width, height): (u32, u32)) -> Payload<AvatarJpeg> {
    let mut bytes = Vec::new();
    RgbImage::from_pixel(width, height, Rgb([200, 40, 40]))
        .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Jpeg)
        .expect("jpeg");
    Payload::new(bytes)
}

/// The face of `picture`, its decode run through the images engine the host
/// links, as the converter thread runs it, then masked. `None` where no job
/// leaves or the module refuses the file.
fn face(picture: Payload<AvatarJpeg>) -> Option<(Size<Px<Image>>, Payload<RgbaPixels>)> {
    let conversion = face_decode(picture)?;
    let converter = ambre_convert::Converter::load(
        ambre_core::ConverterFamily::Images,
        &Payload::new(Vec::new()),
    )
    .expect("the host links the images engine");
    match converter.convert(&conversion).ok()? {
        ambre_convert::Converted::Pixels(pixels) => {
            let size = pixels.size;
            masked(size, pixels.rgba).map(|masked| (size, masked))
        }
        _ => None,
    }
}

fn alpha(pixels: &Payload<RgbaPixels>, side: usize, (column, row): (usize, usize)) -> u8 {
    pixels.as_bytes()[(row * side + column) * 4 + 3]
}

/// The picture of an avatar decodes into a square of `FACE_EDGE` samples.
/// It is opaque in the middle and clear in the corners: the circle of an
/// avatar (`PROFILE-003`).
#[test]
fn an_avatar_decodes_into_a_face_masked_to_a_circle() {
    let (size, pixels) = face(jpeg((256, 256))).expect("a face");
    assert_eq!(size, Size::new(FACE_EDGE, FACE_EDGE));
    let side = FACE_EDGE.get() as usize;
    assert_eq!(pixels.as_bytes().len(), side * side * 4);
    assert_eq!(alpha(&pixels, side, (side / 2, side / 2)), 255);
    assert_eq!(alpha(&pixels, side, (0, 0)), 0);
    assert_eq!(alpha(&pixels, side, (side - 1, side - 1)), 0);
    assert_eq!(alpha(&pixels, side, (side / 2, 1)), 255);
}

/// A file that is no square JPEG within the side of an avatar leaves no job:
/// the view draws the initials.
#[test]
fn a_file_that_is_no_square_avatar_leaves_no_face() {
    assert!(face(jpeg((256, 128))).is_none());
    assert!(face(jpeg((512, 512))).is_none());
    assert!(face(Payload::new(b"no picture".to_vec())).is_none());
}

/// A small square keeps its side, and the mask refuses samples that are no
/// square of the size they name.
#[test]
fn a_small_avatar_keeps_its_side_and_the_mask_holds_its_size() {
    let (size, _) = face(jpeg((64, 64))).expect("a face");
    assert_eq!(size, Size::new(Px::new(64), Px::new(64)));
    let wrong = Payload::new(vec![255; 10 * 10 * 4]);
    assert!(masked(Size::new(Px::new(10), Px::new(12)), wrong).is_none());
    let short = Payload::new(vec![255; 4]);
    assert!(masked(Size::new(Px::new(10), Px::new(10)), short).is_none());
}
