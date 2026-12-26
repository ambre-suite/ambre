//! Raster image import (`toile-import-export`).
//!
//! Decodes PNG bytes with the pure-Rust `image` crate, bounds the decoded
//! dimensions against [`Limits`], and builds a small placeholder thumbnail for
//! the first paint. A JPEG picture reaches here decoded: the images module
//! wrote its thumbnail on the converter thread, since Main links no JPEG
//! decoder (`TOILE-IO-131`). It then emits a single `image` `CreateElement` plus the
//! plaintext [`MediaBlob`] the Sync layer will encrypt/upload. Interop never
//! hashes: the blob is named by its **import slot** until Phase 1 rewrites it
//! to the real blake2b once Sync returns `MediaUploaded { content_hash }`.

use ambre_core::index::Pos;
use ambre_core::{Count, Image, Px};
use std::io::Cursor;

use image::{GenericImageView, ImageFormat};
use kurbo::{Point, Size};

use super::{ImportBatch, ImportError, Limits, MediaBlob};
use crate::logic::command::{ImportSlot, InitContent, MediaRef, ToileCommand};
use crate::logic::document::values::ElementKind;

/// Largest edge (px) of the placeholder thumbnail stored inline in the media
/// entry. Small enough to paint instantly, large enough to preview. The images
/// module writes the thumbnail of a JPEG at the same edge.
const THUMB_MAX_EDGE: Px<Image> = ambre_convert::images::THUMB_EDGE;

/// Import a single raster file: decode, bound, thumbnail, and place one
/// `image` element at the origin sized to the native (clamped) resolution. The
/// full-res plaintext rides in the returned [`MediaBlob`]; the element references
/// it by its import slot.
///
/// # Errors
///
/// [`ImportError::Decode`] when the decoder refuses `bytes`, and
/// [`ImportError::ImageTooLarge`] when the decoded image exceeds `limits`.
pub fn import_raster(
    bytes: &ambre_core::Payload<ambre_client_core::FileBytes>,
    limits: &Limits,
) -> Result<ImportBatch, ImportError> {
    let media = MediaRef::Pending(Pos::<ImportSlot>::ZERO);
    let blob = decode_media(bytes, limits, media)?;
    Ok(raster_batch(blob))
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

/// The blob of a JPEG picture. It holds the file without its metadata
/// blocks, and the size its header declares. Its thumbnail is the one the images module decoded,
/// encoded as PNG.
///
/// # Errors
///
/// [`ImportError::ImageTooLarge`] when the header exceeds `limits`, and
/// [`ImportError::Decode`] when the thumbnail samples do not encode.
pub fn jpeg_blob(
    bytes: ambre_core::Payload<ambre_client_core::FileBytes>,
    size: ambre_core::Size<Px<Image>>,
    thumb: &ambre_convert::images::Pixels,
    limits: &Limits,
    media: MediaRef,
) -> Result<MediaBlob, ImportError> {
    limits.check_image_dims(size)?;
    let thumb = png_of(thumb)?;
    Ok(MediaBlob {
        media,
        plaintext: jpeg_without_metadata(&bytes).into_role(),
        mime: mime_of(ImageFormat::Jpeg),
        size,
        thumb: thumb.into_role(),
    })
}

/// The most pixels one import decodes on the Logic thread, over all its
/// pictures: four pictures at the edge bound. A file names any count of
/// pictures, and each decode inflates one whole (`TOILE-325`,
/// `ambre-spec-budgets.md section 6`).
pub(crate) const IMPORT_MAX_DECODED_PIXELS: Count<DecodedPixels> =
    Count::<DecodedPixels>::new(4 * 8_192 * 8_192);

/// The pixels the pictures of one import decode to.
pub(crate) enum DecodedPixels {}

impl ambre_core::NarrowCount for DecodedPixels {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("DecodedPixels");
}

/// Refuse a further decode once the pictures `media` already holds take the
/// decode budget of one import (`TOILE-325`, audit `W468`).
///
/// # Errors
///
/// [`ImportError::Decode`] when the budget is spent.
pub(crate) fn within_decode_budget(media: &[MediaBlob]) -> Result<(), ImportError> {
    let spent = media
        .iter()
        .map(|blob| u64::from(blob.size.width.get()) * u64::from(blob.size.height.get()))
        .fold(0_u64, u64::saturating_add);
    if spent >= u64::from(IMPORT_MAX_DECODED_PIXELS.get()) {
        return Err(ImportError::Decode(
            "the pictures of this file pass the decode budget of one import".to_owned(),
        ));
    }
    Ok(())
}

/// Decode raster bytes into a [`MediaBlob`] named `media`, enforcing the image
/// dimension bound. Shared by [`import_raster`] and the SVG `<image>` path.
pub(super) fn decode_media(
    file: &ambre_core::Payload<ambre_client_core::FileBytes>,
    limits: &Limits,
    media: MediaRef,
) -> Result<MediaBlob, ImportError> {
    let bytes = file.as_bytes();
    let format = image::guess_format(bytes).map_err(|e| ImportError::Decode(e.to_string()))?;
    // The header first (`TOILE-IO-052`). A decoded picture is four bytes per
    // pixel, so measuring one after expanding it bounds the document and not
    // the heap. A file declaring 40 000 squared costs six gigabytes before the
    // bound is read. Reading the dimensions off the header costs the header.
    let reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| ImportError::Decode(e.to_string()))?;
    let (width, height) = reader
        .into_dimensions()
        .map_err(|e| ImportError::Decode(e.to_string()))?;
    limits.check_image_dims(ambre_core::Size::new(Px::new(width), Px::new(height)))?;

    // A header that lies about its size is the second way in, so the decoder
    // carries the same bound and refuses to allocate past it.
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| ImportError::Decode(e.to_string()))?;
    let mut alloc = image::Limits::default();
    alloc.max_image_width = Some(limits.max_image.width.get());
    alloc.max_image_height = Some(limits.max_image.height.get());
    reader.limits(alloc);
    let decoded = reader
        .decode()
        .map_err(|e| ImportError::Decode(e.to_string()))?;
    let (width, height) = decoded.dimensions();
    let size = ambre_core::Size::new(Px::new(width), Px::new(height));
    limits.check_image_dims(size)?;

    // Downscale to a placeholder thumbnail (preserves aspect ratio). PNG-encoded
    // so it round-trips losslessly and the UI can paint it before the full-res
    // blob arrives. A picture already within the edge keeps its size rather
    // than being inflated in the document.
    //
    // The scale and the encoder are those Murmure's preview and the WebP path
    // already run, over RGBA. So the Main instance links one resize path and
    // one PNG encoder: `thumbnail` cost it 18 KB of code
    // (`ambre-spec-budgets.md section 5`).
    let rgba = decoded.to_rgba8();
    let thumb_img = if size.width.max(size.height) > THUMB_MAX_EDGE {
        let edge = f64::from(THUMB_MAX_EDGE.get());
        let scale = (edge / f64::from(width)).min(edge / f64::from(height));
        let fit = |side: u32| ((f64::from(side) * scale).round() as u32).max(1);
        image::imageops::resize(
            &rgba,
            fit(width),
            fit(height),
            image::imageops::FilterType::Triangle,
        )
    } else {
        rgba
    };
    let mut thumb = Vec::new();
    thumb_img
        .write_to(&mut Cursor::new(&mut thumb), ImageFormat::Png)
        .map_err(|e| ImportError::Decode(e.to_string()))?;

    // A JPEG leaves its camera blocks behind: the place of the photograph
    // among them (`TOILE-IO-206`).
    let plaintext = if format == ImageFormat::Jpeg {
        jpeg_without_metadata(file).into_role()
    } else {
        file.clone().into_role()
    };
    Ok(MediaBlob {
        media,
        plaintext,
        mime: mime_of(format),
        size,
        thumb: ambre_core::Payload::<ambre_core::ThumbnailPng>::new(thumb),
    })
}

/// The PNG file of the pixels the images module decoded from a WebP picture.
/// Main decodes PNG and JPEG alone, so the picture reaches the board, the
/// store and the renderer as PNG, lossless.
///
/// # Errors
///
/// [`ImportError::Decode`] when the samples do not fill the size the module
/// gave, or when the encoder refuses them.
pub fn png_of(
    pixels: &ambre_convert::images::Pixels,
) -> Result<ambre_core::Payload<ambre_client_core::FileBytes>, ImportError> {
    let picture = image::RgbaImage::from_raw(
        pixels.size.width.get(),
        pixels.size.height.get(),
        pixels.rgba.as_bytes().to_vec(),
    )
    .ok_or_else(|| ImportError::Decode("the decoded samples do not fill the picture".to_owned()))?;
    let mut png = Vec::new();
    picture
        .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .map_err(|e| ImportError::Decode(e.to_string()))?;
    Ok(ambre_core::Payload::new(png))
}

/// Map a decoded [`ImageFormat`] to its MIME string for the media entry.
fn mime_of(format: ImageFormat) -> ambre_core::MediaType {
    ambre_core::MediaType::from(match format {
        ImageFormat::Png => "image/png",
        ImageFormat::Jpeg => "image/jpeg",
        ImageFormat::Gif => "image/gif",
        ImageFormat::WebP => "image/webp",
        // Only png/jpeg are compiled in (Cargo feature set); anything else that
        // slips through guess_format is labeled generically.
        _ => "application/octet-stream",
    })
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
/// or when it is larger than a thumbnail.
///
/// A peer writes the thumbnail, and a small PNG may declare a huge picture.
/// So the header is read first, and a side past the thumbnail edge decodes
/// nothing. The decoder carries the same bound, against a header that lies
/// (`TOILE-307`, `ambre-spec-budgets.md section 6`).
pub(crate) fn decode_thumbnail(
    thumb: &ambre_core::Payload<ambre_core::ThumbnailPng>,
) -> Option<crate::ui::walk::DecodedImage> {
    let edge = ambre_convert::images::THUMB_EDGE.get();
    let reader = || {
        image::ImageReader::with_format(
            std::io::Cursor::new(thumb.as_bytes()),
            image::ImageFormat::Png,
        )
    };
    let (width, height) = reader().into_dimensions().ok()?;
    if width > edge || height > edge {
        return None;
    }
    let mut bound = image::Limits::default();
    bound.max_image_width = Some(edge);
    bound.max_image_height = Some(edge);
    let mut decoder = reader();
    decoder.limits(bound);
    let rgba = decoder.decode().ok()?.to_rgba8();
    let size = ambre_core::Size::new(
        ambre_core::Px::new(rgba.width()),
        ambre_core::Px::new(rgba.height()),
    );
    Some(crate::ui::walk::DecodedImage {
        pixels: rgba.into_raw().into(),
        size,
    })
}

/// A stored thumbnail encoded again from the pixels it decodes to, or `None`
/// when it decodes to none. No trailing byte and no metadata survives.
pub(crate) fn clean_thumbnail(
    thumb: &ambre_core::Payload<ambre_core::ThumbnailPng>,
) -> Option<ambre_core::Payload<ambre_core::ThumbnailPng>> {
    let decoded = decode_thumbnail(thumb)?;
    let pixels = ambre_convert::images::Pixels {
        size: decoded.size,
        rgba: decoded.pixels,
    };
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
    let (size, format, file) = if ambre_convert::jpeg::is_jpeg(file) {
        let size = ambre_convert::jpeg::stored_size(file)?;
        (size, ImageFormat::Jpeg, jpeg_without_metadata(file))
    } else {
        let bytes = Cursor::new(file.as_bytes());
        let reader = image::ImageReader::with_format(bytes, ImageFormat::Png);
        let (width, height) = reader.into_dimensions().ok()?;
        let size = ambre_core::Size::new(Px::new(width), Px::new(height));
        (size, ImageFormat::Png, file.clone())
    };
    limits.check_image_dims(size).ok()?;
    Some(PastedPicture {
        file: file.into_role(),
        size,
        mime: mime_of(format),
    })
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "raster_tests.rs"]
mod tests;
