//! The views a surface draws a picture from: decoded samples, or the bytes
//! of the file still encoded, each under the key its caller minted.

use ambre_core::{Image, Payload, Px, RgbaPixels};

/// A borrowed view over already-decoded raster pixels, passed to
/// [`DrawSurface::draw_image`](crate::DrawSurface::draw_image). RGBA8, row-major, no stride padding: `pixels` is
/// exactly `width * height * 4` bytes.
///
/// It never owns or decodes pixels. Decoding is the caller's job: Toile interop
/// decodes on import, and the screen renderer decodes from its media cache. That
/// keeps `ambre-draw` codec-free (kurbo / peniko / parley only).
#[derive(Clone, Copy, Debug)]
pub struct ImageSource<'a> {
    /// A stable identity for *these* pixels. A back end that uploads them can
    /// recognise the same image on a later frame rather than hashing the buffer
    /// on every draw.
    ///
    /// The caller mints it from whatever already identifies the image -- Toile
    /// folds the leading bytes of the blake2b address it stores in the document.
    /// Two sources sharing a key MUST carry the same pixels. A back end is free
    /// to serve the first upload for both, and a key reused for different
    /// content shows the wrong picture. Distinct content that happens to share a
    /// key is the caller's bug, not the surface's.
    pub key: ImageKey,
    /// Non-premultiplied RGBA8 samples, row-major, `width * height * 4` bytes.
    pub pixels: &'a Payload<RgbaPixels>,
    /// Native pixel size of the image.
    pub size: ambre_core::Size<Px<Image>>,
}

/// The encoding of the bytes of an [`EncodedImage`]: the two a print back end
/// embeds without a decode on the caller's side.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum EncodedFormat {
    Png,
    Jpeg,
}

/// A borrowed view over a picture still in its file's encoding, passed to
/// [`DrawSurface::draw_encoded_image`](crate::DrawSurface::draw_encoded_image).
///
/// A print back end embeds the bytes at full resolution, and the caller
/// never decodes them. A screen back end draws nothing for it: the screen
/// paints decoded samples through [`DrawSurface::draw_image`](crate::DrawSurface::draw_image). Prose prints
/// its pictures this way, and a Toile export at full resolution can reuse it
/// (`ambre-spec-drawing-surface.md section 2`).
#[derive(Clone, Copy, Debug)]
pub struct EncodedImage<'a> {
    /// The identity of these bytes, as [`ImageSource::key`] states it.
    pub key: ImageKey,
    pub format: EncodedFormat,
    /// The whole file, as stored.
    pub bytes: &'a Payload<ambre_core::MediaBytes>,
    /// The pixel size its header declares.
    pub size: ambre_core::Size<Px<Image>>,
}

/// The identity of a decoded image, as its caller knows it (`ImageSource::key`).
///
/// It is deliberately not a hash of the pixels: hashing megabytes per frame is
/// the cost this type exists to avoid. It carries no meaning of its own -- only
/// equality -- so any stable derivation the caller already has will do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ImageKey(u64);

impl ImageKey {
    /// Wraps a raw value. The constructor checks nothing.
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// Returns the raw value.
    pub const fn get(self) -> u64 {
        self.0
    }

    /// Fold the leading bytes of a content address, its hex digest, into a
    /// key. Two different addresses collide only if their first bytes do.
    pub fn from_address(address: &ambre_core::Validated<ambre_core::ContentHash>) -> Self {
        let mut acc = 0u64;
        for b in address.as_str().as_bytes().iter().take(16) {
            acc = acc.rotate_left(8) ^ u64::from(*b);
        }
        Self(acc)
    }
}
