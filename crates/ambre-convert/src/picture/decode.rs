//! The bounds of a picture file, its decode and its size.

use ambre_core::{Count, Image, MediaBytes, Payload, Px, Size};

use super::metadata::{JPEG_SOI, PNG_SIGNATURE, orientation_of};
use super::shown::{DecodedPicture, MediaFailure, PrintedPicture};

/// The largest edge a source file may declare, each edge apart. A decode
/// expands the file before it scales it down, so the header is held to this
/// first (`ambre-spec-budgets.md section 6`).
pub const MAX_SOURCE_EDGE: Px<Image> = Px::new(8192);

/// The largest edge of a decoded picture the cache holds.
/// A full-width picture of a printed page is about 300 dots an inch at it.
pub const CACHE_EDGE: Px<Image> = Px::new(2048);

/// Say which decode the images module runs for `bytes`, at most
/// [`CACHE_EDGE`] a side, upright.
///
/// The header is read here and held to [`MAX_SOURCE_EDGE`], so a file that
/// declares a huge size costs its header alone. The module holds the header
/// and its decoder to the same bound, so a header that lies is refused too.
/// The Logic thread never decodes a picture, and never waits for one.
///
/// # Errors
///
/// [`MediaFailure::Undecodable`] for a format this build does not decode, or
/// a header past the bound or broken.
///
/// The bytes are taken whole: they move on to the request with no copy.
pub fn decode(bytes: Payload<MediaBytes>) -> Result<crate::Conversion, MediaFailure> {
    native_size(&bytes)?;
    let raw = stored_size(&bytes).ok_or(MediaFailure::Undecodable)?;
    let bound = Size::new(MAX_SOURCE_EDGE, MAX_SOURCE_EDGE);
    let size = cache_size(raw);
    if crate::jpeg::is_jpeg(&bytes) {
        return Ok(crate::Conversion::DecodeJpeg(crate::jpeg::JpegDecode {
            data: bytes.into_role(),
            bound,
            size,
            turn: crate::jpeg::JpegTurn::Upright,
        }));
    }
    if crate::raster::is_png(&bytes) {
        return Ok(crate::Conversion::DecodePng(crate::raster::PngDecode {
            data: bytes.into_role(),
            bound,
            size,
            turn: crate::jpeg::JpegTurn::Upright,
        }));
    }
    // A GIF shows its first frame: a page holds a still picture.
    Ok(crate::Conversion::DecodeGif(crate::raster::GifDecode {
        data: bytes.into_role(),
        bound,
        size,
        budget: Count::new(0),
    }))
}

/// The picture the images module answered for a [`decode`]: the pixels of a
/// JPEG or a PNG, or the first frame of a GIF. `None` for an answer of
/// another kind.
#[must_use]
pub fn from_converted(converted: crate::Converted) -> Option<DecodedPicture> {
    let pixels = match converted {
        crate::Converted::Pixels(pixels) => pixels,
        crate::Converted::Frames(frames) => frames.into_first()?,
        _ => return None,
    };
    Some(DecodedPicture {
        pixels: pixels.rgba,
        size: pixels.size,
    })
}

/// The size a source file declares, held to [`MAX_SOURCE_EDGE`].
///
/// # Errors
///
/// [`MediaFailure::Undecodable`] for a header this build cannot read, or one
/// past the bound.
pub fn native_size(bytes: &Payload<MediaBytes>) -> Result<Size<Px<Image>>, MediaFailure> {
    let raw = stored_size(bytes).ok_or(MediaFailure::Undecodable)?;
    let zero = Px::<Image>::new(0);
    if raw.width == zero
        || raw.height == zero
        || raw.width > MAX_SOURCE_EDGE
        || raw.height > MAX_SOURCE_EDGE
    {
        return Err(MediaFailure::Undecodable);
    }
    // The size the picture shows at, its orientation applied.
    Ok(if orientation_of(bytes).swaps_sides() {
        Size::new(raw.height, raw.width)
    } else {
        raw
    })
}

/// The size a file's header declares, its orientation not applied. The
/// header of a PNG, a JPEG or a GIF is walked here. Main links no JPEG or GIF
/// decoder (`ARCH-078`), and a PNG decodes in the images module.
fn stored_size(bytes: &Payload<MediaBytes>) -> Option<Size<Px<Image>>> {
    crate::jpeg::stored_size(bytes)
        .or_else(|| crate::raster::png_size(bytes))
        .or_else(|| crate::raster::gif_size(bytes))
}

/// A stored picture as a print draws it: its file, never decoded here.
/// `None` for a file that is neither a PNG nor a JPEG.
#[must_use]
pub fn printed(bytes: &Payload<MediaBytes>) -> Option<PrintedPicture> {
    let format = if bytes.as_bytes().starts_with(&PNG_SIGNATURE) {
        ambre_draw::EncodedFormat::Png
    } else if bytes.as_bytes().starts_with(&JPEG_SOI) {
        ambre_draw::EncodedFormat::Jpeg
    } else {
        return None;
    };
    Some(PrintedPicture {
        format,
        bytes: bytes.clone(),
        size: stored_size(bytes)?,
        orientation: orientation_of(bytes),
    })
}

/// The size `native` is decoded at: itself within [`CACHE_EDGE`], else
/// scaled down to it on its longer edge, its ratio kept.
#[must_use]
pub fn cache_size(native: Size<Px<Image>>) -> Size<Px<Image>> {
    let longer = native.width.max(native.height);
    if longer <= CACHE_EDGE {
        return native;
    }
    let scale = f64::from(CACHE_EDGE.get()) / f64::from(longer.get());
    let fit = |side: Px<Image>| {
        // The result fits the cache edge, so the cast cannot truncate.
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a side scaled under the cache edge"
        )]
        let scaled = (f64::from(side.get()) * scale).round() as u32;
        Px::<Image>::new(scaled.max(1))
    };
    Size::new(fit(native.width), fit(native.height))
}
