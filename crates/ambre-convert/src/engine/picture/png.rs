//! The PNG decoder of the images and Office modules: a file to its samples,
//! scaled and turned (`crate::raster`).
//!
//! It runs `png`, the pure-Rust decoder the `image` crate wraps, without that
//! crate. The scale and the turn are those of the JPEG decode, over four
//! bytes a pixel. The GIF decoder shares the bounds of this module.

use std::io::Cursor;

use ambre_core::{Count, Image, Octets, Payload, Px, Size};

use super::pixels::{exif_orientation, scale, turn};
use crate::images::Pixels;
use crate::jpeg::{JpegTurn, Orientation};
use crate::raster::{PngDecode, RasterRefusal};

/// The bytes a decoder may hold past the samples of a picture at the bound:
/// its line buffers and the window of its inflate.
const DECODER_SLACK: Count<Octets> = Count::new(16 * 1024 * 1024);

/// The samples of the PNG decode `request` asks for, four bytes a pixel.
///
/// # Errors
///
/// A [`RasterRefusal`] in these cases:
/// * a file that is no PNG, or a header past the bound;
/// * a size the file cannot give;
/// * a decoder that reads another size than the header;
/// * a file the decoder refuses.
pub(in crate::engine) fn decode_png(request: &PngDecode) -> Result<Pixels, RasterRefusal> {
    let stored = crate::raster::png_size(&request.data).ok_or(RasterRefusal::OtherFormat)?;
    held(stored, request.bound, request.size)?;
    let mut decoder = png::Decoder::new_with_limits(
        Cursor::new(request.data.as_bytes()),
        png::Limits {
            bytes: usize::try_from(alloc_bound(request.bound).get()).unwrap_or(usize::MAX),
        },
    );
    // Every colour type and depth reads as eight-bit samples: a palette
    // expands, sixteen bits strip to eight.
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder
        .read_info()
        .map_err(|_| RasterRefusal::Undecodable)?;
    let (width, height) = reader.info().size();
    if Size::new(Px::new(width), Px::new(height)) != stored {
        return Err(RasterRefusal::FrameMismatch);
    }
    let orientation = match request.turn {
        JpegTurn::Stored => Orientation::Upright,
        JpegTurn::Upright => reader
            .info()
            .exif_metadata
            .as_deref()
            .map_or(Orientation::Upright, exif_orientation),
    };
    let len = reader
        .output_buffer_size()
        .ok_or(RasterRefusal::Undecodable)?;
    let mut samples = vec![0u8; len];
    let frame = reader
        .next_frame(&mut samples)
        .map_err(|_| RasterRefusal::Undecodable)?;
    samples.truncate(frame.buffer_size());
    let rgba = to_rgba(samples, frame.color_type);
    let rgba = if request.size == stored {
        rgba
    } else {
        scale::<4>(&rgba, stored, request.size)
    };
    let (rgba, size) = turn(rgba, request.size, orientation);
    Ok(Pixels {
        size,
        rgba: Payload::new(rgba),
    })
}

/// Eight-bit samples of `color` as four bytes a pixel, an opaque alpha added
/// where the file stores none.
fn to_rgba(samples: Vec<u8>, color: png::ColorType) -> Vec<u8> {
    match color {
        png::ColorType::Rgba => samples,
        png::ColorType::Rgb => samples
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&[r, g, b]| [r, g, b, u8::MAX])
            .collect(),
        png::ColorType::GrayscaleAlpha => samples
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&[l, a]| [l, l, l, a])
            .collect(),
        // A palette expands to RGB or RGBA under the transformation above,
        // so this arm reads grey alone.
        png::ColorType::Grayscale | png::ColorType::Indexed => {
            samples.iter().flat_map(|&l| [l, l, l, u8::MAX]).collect()
        }
    }
}

/// Hold the stored size of a file to the bound of its request, and the size
/// asked to the stored size.
pub(super) fn held(
    stored: Size<Px<Image>>,
    bound: Size<Px<Image>>,
    size: Size<Px<Image>>,
) -> Result<(), RasterRefusal> {
    if stored.width > bound.width || stored.height > bound.height {
        return Err(RasterRefusal::PastBound { stored, bound });
    }
    let zero = Px::<Image>::new(0);
    if size.width == zero
        || size.height == zero
        || size.width > stored.width
        || size.height > stored.height
    {
        return Err(RasterRefusal::SizeUnavailable);
    }
    Ok(())
}

/// The most a decoder may allocate for a picture at `bound`: its samples at
/// four bytes a pixel, and the slack of the decoder.
pub(super) fn alloc_bound(bound: Size<Px<Image>>) -> Count<Octets> {
    Count::new(
        (u64::from(bound.width.get()) * u64::from(bound.height.get()))
            .saturating_mul(4)
            .saturating_add(DECODER_SLACK.get()),
    )
}
