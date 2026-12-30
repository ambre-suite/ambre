//! What a view and a print hold of a picture.

use std::fmt;
use std::sync::Arc;

use ambre_core::{Count, Image, MediaBytes, Octets, Payload, Px, RgbaPixels, Size};
use ambre_draw::{Affine, Rect};

use crate::jpeg::Orientation;

/// Why a picture failed for good. Neither is asked for again without a
/// reader's gesture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MediaFailure {
    /// The Sync worker answered no plaintext: the relay does not hold the
    /// blob, the blob did not open, or the network failed past its retries.
    Unavailable,
    /// The plaintext is not a picture this build decodes, or its header
    /// declares an edge past the source bound.
    Undecodable,
}

/// The decoded samples of one picture, at most the cache edge on each side.
/// The view paints them and never decodes.
#[derive(Clone, PartialEq)]
pub struct DecodedPicture {
    /// Non-premultiplied RGBA8, row-major, `width * height * 4` bytes.
    pub pixels: Payload<RgbaPixels>,
    pub size: Size<Px<Image>>,
}

impl DecodedPicture {
    /// The bytes the samples hold, the figure the cache cap counts.
    #[must_use]
    pub fn held(&self) -> Count<Octets> {
        self.pixels.len()
    }
}

impl fmt::Debug for DecodedPicture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DecodedPicture")
            .field("size", &self.size)
            .field("pixels", &self.pixels)
            .finish()
    }
}

/// A picture as a print draws it: the stored file, which the PDF module
/// embeds at full resolution, never decoded on the Logic thread.
#[derive(Clone, PartialEq)]
pub struct PrintedPicture {
    pub format: ambre_draw::EncodedFormat,
    pub bytes: Payload<MediaBytes>,
    /// The stored pixel size, before the orientation turns it.
    pub size: Size<Px<Image>>,
    pub orientation: Orientation,
}

impl fmt::Debug for PrintedPicture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PrintedPicture")
            .field("format", &self.format)
            .field("bytes", &self.bytes)
            .field("size", &self.size)
            .field("orientation", &self.orientation)
            .finish()
    }
}

/// What the view shows for one address. A fact of the session, never of the
/// document.
#[derive(Clone, Debug, PartialEq)]
pub enum PictureShown {
    /// Asked for or not yet asked for: the neutral placeholder.
    Waiting,
    /// Decoded, ready to paint.
    Ready(Arc<DecodedPicture>),
    /// Failed for good: the broken mark and the retry.
    Failed(MediaFailure),
    /// The stored file, for a print alone: the screen never holds one.
    Printed(Arc<PrintedPicture>),
}

/// The map from the unit square of a stored picture to `frame`, the picture
/// turned as `turn` states.
#[must_use]
pub fn upright(frame: Rect, turn: Orientation) -> Affine {
    let (x, y, w, h) = (frame.x0, frame.y0, frame.width(), frame.height());
    Affine::new(match turn {
        Orientation::Upright => [w, 0.0, 0.0, h, x, y],
        Orientation::FlipHorizontal => [-w, 0.0, 0.0, h, x + w, y],
        Orientation::Rotate180 => [-w, 0.0, 0.0, -h, x + w, y + h],
        Orientation::FlipVertical => [w, 0.0, 0.0, -h, x, y + h],
        Orientation::Rotate90 => [0.0, h, -w, 0.0, x + w, y],
        Orientation::Rotate270 => [0.0, -h, w, 0.0, x, y + h],
        Orientation::Transpose => [0.0, h, w, 0.0, x, y],
        Orientation::Transverse => [0.0, -h, -w, 0.0, x + w, y + h],
    })
}
