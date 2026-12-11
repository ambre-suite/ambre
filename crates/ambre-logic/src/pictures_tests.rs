use super::*;
use ambre_core::{Ms, TimeSpan};
use image::codecs::gif::{GifEncoder, Repeat};
use image::{Delay, Frame, ImageFormat, Rgba, RgbaImage};
use std::io::Cursor;

fn gif(frames: usize, (width, height): (u32, u32), delay_ms: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    {
        let mut encoder = GifEncoder::new(&mut bytes);
        encoder.set_repeat(Repeat::Infinite).expect("repeat");
        for i in 0..frames {
            let shade = (i * 40) as u8;
            let buffer = RgbaImage::from_pixel(width, height, Rgba([shade, 0, 0, 255]));
            let delay = Delay::from_numer_denom_ms(delay_ms, 1);
            encoder
                .encode_frame(Frame::from_parts(buffer, 0, 0, delay))
                .expect("frame");
        }
    }
    bytes
}

fn png((width, height): (u32, u32)) -> Vec<u8> {
    let mut bytes = Vec::new();
    RgbaImage::from_pixel(width, height, Rgba([1, 2, 3, 255]))
        .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
        .expect("png");
    bytes
}

/// The preview of `file`, its decode run through the images engine the
/// host links, as the converter thread runs it. `None` where no job
/// leaves or the module refuses the file.
fn preview(file: Vec<u8>) -> Option<Preview> {
    let conversion = preview_decode(Payload::new(file))?;
    let converter = ambre_convert::Converter::load(
        ambre_core::ConverterFamily::Images,
        &Payload::new(Vec::new()),
    )
    .expect("the host links the images engine");
    converter.convert(&conversion).ok().and_then(picture_of)
}

/// An animated GIF decodes on the converter thread into its frames, each
/// with its delay, scaled into the preview. A delay of none plays slow.
#[test]
fn an_animated_gif_decodes_into_its_frames_at_the_preview_size() {
    let picture = preview(gif(3, (960, 320), 70)).expect("a GIF");
    assert_eq!(picture.size, Size::new(Px::new(480), Px::new(160)));
    assert_eq!(picture.frames.len(), 3);
    assert!(
        picture
            .frames
            .iter()
            .all(|f| f.delay == TimeSpan::<Ms>::new(70))
    );
    assert!(
        picture
            .frames
            .iter()
            .all(|f| f.pixels.len() == ambre_core::Count::<ambre_core::Octets>::new(480 * 160 * 4))
    );
    assert_ne!(picture.frames[0].pixels, picture.frames[1].pixels);
    let spinning = preview(gif(2, (8, 8), 0)).expect("a GIF");
    assert!(spinning.frames.iter().all(|f| f.delay == SLOW_DELAY));
}

/// A still image is one frame, and a small one keeps its size. A file
/// this client does not preview leaves no job, and a broken one decodes
/// to nothing.
#[test]
fn a_still_image_is_one_frame_and_a_stranger_none() {
    let picture = preview(png((40, 30))).expect("a PNG");
    assert_eq!(picture.size, Size::new(Px::new(40), Px::new(30)));
    assert_eq!(picture.frames.len(), 1);
    assert!(preview_decode(Payload::new(b"%PDF-1.7".to_vec())).is_none());
    assert!(preview(png((40, 30))[..40].to_vec()).is_none());
}

/// The bytes of a JPEG, a PNG or a GIF preview move into its job. The
/// Logic thread copies none of them on the way to the converter thread.
#[test]
fn the_bytes_of_a_preview_move_into_its_job_uncopied() {
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new(&mut jpeg)
        .encode_image(&image::RgbImage::from_pixel(8, 8, image::Rgb([200, 0, 0])))
        .expect("a JPEG encodes");
    for file in [jpeg, png((40, 30)), gif(2, (8, 8), 50)] {
        let media: Payload<MediaBytes> = Payload::new(file);
        let at = media.as_bytes().as_ptr();
        let data = match preview_decode(media).expect("a job leaves") {
            ambre_convert::Conversion::DecodeJpeg(asked) => asked.data,
            ambre_convert::Conversion::DecodePng(asked) => asked.data,
            ambre_convert::Conversion::DecodeGif(asked) => asked.data,
            other => panic!("a picture decode, got {other:?}"),
        };
        assert_eq!(
            data.as_bytes().as_ptr(),
            at,
            "the buffer is the one that arrived"
        );
    }
}

/// A header past the bound leaves no job, so no pixel is allocated.
#[test]
fn a_header_past_the_bound_decodes_nothing() {
    let mut big = png((1, 1));
    // The IHDR width, past `MAX_SIZE`; the CRC no longer matches either.
    big[16..20].copy_from_slice(&(MAX_SIZE.width.get() + 1).to_be_bytes());
    assert!(preview_decode(Payload::new(big)).is_none());
}

/// An animation past the byte bound keeps the frames that fit.
#[test]
fn an_animation_past_the_bound_keeps_the_frames_that_fit() {
    let frame = 480 * 320 * 4;
    let fit = PICTURE_MAX_SIZE.saturating_len().to_usize() / frame;
    let picture = preview(gif(fit + 3, (480, 320), 50)).expect("a GIF");
    assert_eq!(picture.frames.len(), fit);
    assert!(picture.bytes() <= PICTURE_MAX_SIZE);
}
