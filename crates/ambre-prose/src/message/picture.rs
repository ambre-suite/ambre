//! The vocabulary of a picture in the document
//! (`features/ambre-spec-prose-images.md section 3`).
//!
//! The document holds an address and a display size. The pixels travel apart,
//! through the media flow of the Sync worker, and reach the view as decoded
//! samples on the shared heap. Nothing here names a key or a network call.

use std::fmt;
use std::sync::Arc;

use super::block::BlockId;
use super::paragraph::Align;
use ambre_core::{ContentHash, Doc, Image, Payload, Px, RgbaPixels, Size, Validated};

/// Where a picture sits across its line (`PROSE-FEAT-217`).
///
/// An alignment is a position in the text column, and no text runs beside the
/// box (`PROSE-UI-492`). `Block` and `Left` share the left edge. The document
/// keeps the one it was given (`PROSE-FEAT-209`).
#[repr(u8)]
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum ImageAlign {
    /// A block of its own, at the left edge of the text. The default.
    #[default]
    Block = 0,
    /// The left edge of the text, where `Block` stands too.
    Left = 1,
    /// The right edge of the text.
    Right = 2,
    /// The middle of the text.
    Center = 3,
}

/// Where the text runs around a picture (`PROSE-186`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ImageWrap {
    /// The picture stands alone on its lines.
    #[default]
    Alone,
    /// The text runs beside it, on the side its alignment leaves.
    Side,
}

impl ImageWrap {
    /// The other of the two.
    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::Alone => Self::Side,
            Self::Side => Self::Alone,
        }
    }
}

impl ImageAlign {
    /// The stored byte (`ambre-spec-prose-schema.md section 3`).
    #[must_use]
    pub const fn byte(self) -> u8 {
        self as u8
    }

    /// The alignment a stored byte names. A byte no build knows reads as
    /// `Block`, the alignment a peer that wrote it would see laid out.
    #[must_use]
    pub const fn from_byte(byte: u8) -> Self {
        match byte {
            1 => Self::Left,
            2 => Self::Right,
            3 => Self::Center,
            _ => Self::Block,
        }
    }

    /// The alignment of text that stands where the box does: the caption
    /// takes it, and the alignment controls show it.
    #[must_use]
    pub const fn of_text(self) -> Align {
        match self {
            Self::Block | Self::Left => Align::Left,
            Self::Right => Align::Right,
            Self::Center => Align::Center,
        }
    }

    /// The alignment a paragraph alignment gives a picture, or `None` for a
    /// justified one, which names no place for a box. The left is `Block`,
    /// the alignment every picture starts with.
    #[must_use]
    pub const fn from_text(align: Align) -> Option<Self> {
        match align {
            Align::Left => Some(Self::Block),
            Align::Center => Some(Self::Center),
            Align::Right => Some(Self::Right),
            Align::Justify => None,
        }
    }
}

/// The display size of a picture, in the pixels of the page at zoom one. It
/// is never the native size of the file (`ambre-spec-prose-schema.md section
/// 3`).
pub type DisplaySize = Size<Px<Doc>>;

/// Why a picture failed for good (`PROSE-FEAT-057`). Neither is asked for
/// again without a reader's gesture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MediaFailure {
    /// The Sync worker answered no plaintext: the relay does not hold the
    /// blob, the blob did not open, or the network failed past its retries.
    Unavailable,
    /// The plaintext is not a picture this build decodes, or its header
    /// declares an edge past the source bound (`PROSE-FEAT-314`).
    Undecodable,
}

/// The decoded samples of one picture, at most the cache edge on each side
/// (`PROSE-FEAT-315`). The view paints them and never decodes.
#[derive(Clone, PartialEq)]
pub struct DecodedPicture {
    /// Non-premultiplied RGBA8, row-major, `width * height * 4` bytes.
    pub pixels: Payload<RgbaPixels>,
    pub size: Size<Px<Image>>,
}

impl DecodedPicture {
    /// The bytes the samples hold, the figure the cache cap counts
    /// (`PROSE-FEAT-054`).
    #[must_use]
    pub fn held(&self) -> ambre_core::Count<ambre_core::Octets> {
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

/// How a picture's stored pixels turn to stand as it is shown, as the EXIF
/// orientation of a JPEG states it. The stored file keeps this one tag of its
/// metadata, so it displays as it was taken (`PROSE-FEAT-326`). The images
/// module turns a decode by the same type.
pub use ambre_convert::jpeg::Orientation;

/// A picture as a print draws it: the stored file, which the PDF module
/// embeds at full resolution, never decoded on the Logic thread
/// (`PROSE-IO-107`).
#[derive(Clone, PartialEq)]
pub struct PrintedPicture {
    pub format: ambre_draw::EncodedFormat,
    pub bytes: Payload<ambre_core::MediaBytes>,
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
/// document (`PROSE-FEAT-207`).
#[derive(Clone, Debug, PartialEq)]
pub enum PictureShown {
    /// Asked for or not yet asked for: the neutral placeholder
    /// (`PROSE-UI-146`).
    Waiting,
    /// Decoded, ready to paint.
    Ready(Arc<DecodedPicture>),
    /// Failed for good: the broken mark and the retry (`PROSE-UI-046`,
    /// `PROSE-UI-145`).
    Failed(MediaFailure),
    /// The stored file, for a print alone: the screen never holds one.
    Printed(Arc<PrintedPicture>),
}

/// A request a picture needs from the Sync worker. Prose mints the request
/// id, so it matches the answer back. The Logic dispatcher adds the document
/// and lowers it to a service-plane command: Prose makes no network call and
/// names no key (`PROSE-025`).
#[derive(Debug)]
pub enum MediaRequest {
    /// Store the plaintext of a picture and answer its address.
    Upload {
        id: ambre_core::Seq<ambre_bus::rest::Request>,
        data: Payload<ambre_core::MediaBytes>,
    },
    /// Fetch and open the blob an address names.
    Download {
        id: ambre_core::Seq<ambre_bus::rest::Request>,
        content_hash: Validated<ContentHash>,
    },
}

/// An address a request carries. Read by a test that drives the answer.
impl MediaRequest {
    /// The request id.
    #[must_use]
    pub fn id(&self) -> ambre_core::Seq<ambre_bus::rest::Request> {
        match self {
            Self::Upload { id, .. } | Self::Download { id, .. } => *id,
        }
    }
}

/// Where the pictures of a drop land: on one side of a block of the text
/// (`PROSE-UI-599`). A block nested in a list stands for the whole list item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropPlace {
    Before(BlockId),
    After(BlockId),
}

impl DropPlace {
    /// The block the place is beside.
    #[must_use]
    pub const fn block(self) -> BlockId {
        match self {
            Self::Before(block) | Self::After(block) => block,
        }
    }
}
