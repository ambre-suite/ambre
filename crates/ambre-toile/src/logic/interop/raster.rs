//! Raster image import (`toile-import-export`).
//!
//! No picture a user brings decodes here: Main links no picture decoder. The
//! header alone is read, and held to [`Limits`]. The images module decodes the
//! thumbnail on the converter thread (`TOILE-IO-131`). This module then emits
//! a single `image` `CreateElement` plus the plaintext [`MediaBlob`] the Sync
//! layer will encrypt/upload. Interop never hashes: the blob is named by its
//! **import slot** until Phase 1 rewrites it to the real blake2b once Sync
//! returns `MediaUploaded { content_hash }`.

use ambre_convert::images::Pixels;
use ambre_core::{Image, Px};
use ambre_draw::EncodedFormat;
use kurbo::{Point, Size};

use super::{ImportBatch, ImportError, Limits, MediaBlob, picture_png};
use crate::logic::command::{InitContent, MediaRef, ToileCommand};
use crate::logic::document::values::ElementKind;

/// The format of a picture a board stores, and the size its header declares.
/// `None` for a file that is neither a PNG nor a JPEG, or whose header does
/// not read. No pixel is expanded (`TOILE-IO-052`).
pub(crate) fn stored_header<K: ambre_core::PayloadKind>(
    file: &ambre_core::Payload<K>,
) -> Option<(EncodedFormat, ambre_core::Size<Px<Image>>)> {
    if ambre_convert::jpeg::is_jpeg(file) {
        return Some((EncodedFormat::Jpeg, ambre_convert::jpeg::stored_size(file)?));
    }
    Some((EncodedFormat::Png, ambre_convert::raster::png_size(file)?))
}

/// The decode the images module runs for `file`, a picture of `size` by its
/// header, scaled to `to`.
pub(crate) fn decode_request(
    file: ambre_core::Payload<ambre_client_core::FileBytes>,
    format: EncodedFormat,
    to: ambre_core::Size<Px<Image>>,
    limits: &Limits,
) -> ambre_convert::Conversion {
    let turn = ambre_convert::jpeg::JpegTurn::Stored;
    let bound = limits.max_image;
    match format {
        EncodedFormat::Jpeg => {
            ambre_convert::Conversion::DecodeJpeg(ambre_convert::jpeg::JpegDecode {
                data: file,
                bound,
                size: to,
                turn,
            })
        }
        EncodedFormat::Png => {
            ambre_convert::Conversion::DecodePng(ambre_convert::raster::PngDecode {
                data: file,
                bound,
                size: to,
                turn,
            })
        }
    }
}

/// The batch of one picture: one `image` element at the origin, sized to the
/// native resolution, and its blob. The element names the blob by its slot.
pub fn raster_batch(blob: MediaBlob) -> ImportBatch {
    let mut batch = ImportBatch::new(ambre_bus::interop::FileFormat::Image);
    let media = blob.media.clone();
    let size = Size::new(
        f64::from(blob.size.width.get()),
        f64::from(blob.size.height.get()),
    );
    batch.commands.push(ToileCommand::CreateElement {
        kind: ElementKind::Image,
        at: Point::ZERO,
        size,
        content: InitContent::Image(media),
        fill: None,
        correlate: None,
    });
    batch.media.push(blob);
    batch
}

/// The blob of a PNG or a JPEG picture: the file and the size its header
/// declares. The thumbnail the images module decoded joins it as PNG. A
/// JPEG leaves its camera blocks behind, the place of the photograph among
/// them (`TOILE-IO-206`).
///
/// # Errors
///
/// [`ImportError::ImageTooLarge`] when the header exceeds `limits`.
/// [`ImportError::Decode`] when the thumbnail samples do not encode, or when
/// the file is neither a PNG nor a JPEG.
pub fn picture_blob(
    file: &ambre_core::Payload<ambre_client_core::FileBytes>,
    thumb: &Pixels,
    limits: &Limits,
    media: MediaRef,
) -> Result<MediaBlob, ImportError> {
    let (format, size) = stored_header(file)
        .ok_or_else(|| ImportError::Decode("the file is no PNG and no JPEG".to_owned()))?;
    limits.check_image_dims(size)?;
    Ok(MediaBlob {
        media,
        plaintext: without_metadata(file, format),
        mime: mime_of(format),
        size,
        thumb: png_of(thumb)?.into_role(),
    })
}

/// The PNG file of the pixels the images module decoded: a thumbnail, or a
/// whole WebP picture. The board stores PNG and JPEG alone, so a WebP picture
/// reaches the board, the store and the renderer as PNG, lossless.
///
/// # Errors
///
/// [`ImportError::Decode`] when the samples do not fill the size the module
/// gave.
pub fn png_of(
    pixels: &Pixels,
) -> Result<ambre_core::Payload<ambre_client_core::FileBytes>, ImportError> {
    picture_png::encode(pixels).ok_or_else(|| {
        ImportError::Decode("the decoded samples do not fill the picture".to_owned())
    })
}

/// The MIME type of a stored picture, for its media entry.
fn mime_of(format: EncodedFormat) -> ambre_core::MediaType {
    ambre_core::MediaType::from(match format {
        EncodedFormat::Png => "image/png",
        EncodedFormat::Jpeg => "image/jpeg",
    })
}

/// The file a board stores for `file`: a JPEG loses its metadata blocks.
fn without_metadata(
    file: &ambre_core::Payload<ambre_client_core::FileBytes>,
    format: EncodedFormat,
) -> ambre_core::Payload<ambre_core::MediaBytes> {
    match format {
        EncodedFormat::Png => file.clone().into_role(),
        EncodedFormat::Jpeg => jpeg_without_metadata(file).into_role(),
    }
}

/// A JPEG file without the blocks a camera or an editor writes beside the
/// picture (`TOILE-IO-206`, audit `W472`). EXIF and XMP go, the place of the
/// photograph among them, and so does every comment. The blocks a decoder reads stay:
/// JFIF (APP0), the colour profile (APP2) and the Adobe transform (APP14).
/// The scan, from its first marker on, is copied as it came. A file whose
/// markers do not read is kept whole: no decoder reads its picture either.
pub(crate) fn jpeg_without_metadata(
    file: &ambre_core::Payload<ambre_client_core::FileBytes>,
) -> ambre_core::Payload<ambre_client_core::FileBytes> {
    let bytes = file.as_bytes();
    let Some(mut rest) = bytes.strip_prefix(&[0xFF, 0xD8]) else {
        return file.clone();
    };
    let mut out = vec![0xFF, 0xD8];
    loop {
        let [0xFF, marker, high, low, ..] = *rest else {
            return file.clone();
        };
        // The start of scan: the entropy-coded data and the end follow.
        if marker == 0xDA {
            out.extend_from_slice(rest);
            return ambre_core::Payload::new(out);
        }
        let length = usize::from(u16::from_be_bytes([high, low]));
        let Some((segment, after)) = rest.split_at_checked(2 + length) else {
            return file.clone();
        };
        let metadata = matches!(marker, 0xE1 | 0xE3..=0xED | 0xEF | 0xFE);
        if !metadata {
            out.extend_from_slice(segment);
        }
        rest = after;
    }
}

/// The pixels of a stored thumbnail, or `None` when its bytes do not decode,
/// or when it is larger than a thumbnail (`TOILE-307`).
pub(crate) fn decode_thumbnail(
    thumb: &ambre_core::Payload<ambre_core::ThumbnailPng>,
) -> Option<crate::ui::walk::DecodedImage> {
    let pixels = picture_png::decode_thumbnail(thumb)?;
    Some(crate::ui::walk::DecodedImage {
        pixels: pixels.rgba,
        size: pixels.size,
    })
}

/// A stored thumbnail encoded again from the pixels it decodes to, or `None`
/// when it decodes to none. No trailing byte and no metadata survives.
pub(crate) fn clean_thumbnail(
    thumb: &ambre_core::Payload<ambre_core::ThumbnailPng>,
) -> Option<ambre_core::Payload<ambre_core::ThumbnailPng>> {
    let pixels = picture_png::decode_thumbnail(thumb)?;
    png_of(&pixels).ok().map(ambre_core::Payload::into_role)
}

/// A picture file ready to be stored: what its own header says of it.
pub(crate) struct PastedPicture {
    pub(crate) file: ambre_core::Payload<ambre_core::MediaBytes>,
    pub(crate) size: ambre_core::Size<Px<Image>>,
    pub(crate) mime: ambre_core::MediaType,
}

/// Read a pasted picture file as an import reads one, its pixels aside. It is
/// a PNG or a JPEG, within `limits` by its header. A JPEG loses its metadata
/// (`TOILE-IO-206`). `None` for any other file.
pub(crate) fn pasted_picture(
    file: &ambre_core::Payload<ambre_client_core::FileBytes>,
    limits: &Limits,
) -> Option<PastedPicture> {
    let (format, size) = stored_header(file)?;
    limits.check_image_dims(size).ok()?;
    Some(PastedPicture {
        file: without_metadata(file, format),
        size,
        mime: mime_of(format),
    })
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "raster_tests.rs"]
mod tests;
