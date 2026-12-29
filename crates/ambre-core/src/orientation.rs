//! How the stored pixels of a picture turn to stand as it was taken.

use serde::{Deserialize, Serialize};

use crate::Size;

/// How a picture's stored pixels turn to stand as it was taken: the eight
/// values of the EXIF orientation tag. The images module turns a decode by
/// it, and a workbook file states it beside the picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Orientation {
    /// Shown as stored.
    #[default]
    Upright,
    FlipHorizontal,
    Rotate180,
    FlipVertical,
    /// A quarter turn clockwise.
    Rotate90,
    /// A quarter turn counter-clockwise.
    Rotate270,
    /// Mirrored across the top-left to bottom-right diagonal.
    Transpose,
    /// Mirrored across the top-right to bottom-left diagonal.
    Transverse,
}

impl Orientation {
    /// The orientation of an EXIF value, upright for a value out of range.
    #[must_use]
    pub const fn of_exif(value: u16) -> Self {
        match value {
            2 => Self::FlipHorizontal,
            3 => Self::Rotate180,
            4 => Self::FlipVertical,
            5 => Self::Transpose,
            6 => Self::Rotate90,
            7 => Self::Transverse,
            8 => Self::Rotate270,
            _ => Self::Upright,
        }
    }

    /// The EXIF value of the orientation, 1 to 8, as a file stores the tag.
    #[must_use]
    pub const fn exif(self) -> u16 {
        match self {
            Self::Upright => 1,
            Self::FlipHorizontal => 2,
            Self::Rotate180 => 3,
            Self::FlipVertical => 4,
            Self::Transpose => 5,
            Self::Rotate90 => 6,
            Self::Transverse => 7,
            Self::Rotate270 => 8,
        }
    }

    /// Whether the shown picture is the stored one on its side: its width
    /// is the stored height.
    #[must_use]
    pub const fn swaps_sides(self) -> bool {
        matches!(
            self,
            Self::Rotate90 | Self::Rotate270 | Self::Transpose | Self::Transverse
        )
    }

    /// `size` once turned: a picture on its side trades its two sides.
    #[must_use]
    pub fn turned<T>(self, size: Size<T>) -> Size<T> {
        if self.swaps_sides() {
            Size::new(size.height, size.width)
        } else {
            size
        }
    }
}
