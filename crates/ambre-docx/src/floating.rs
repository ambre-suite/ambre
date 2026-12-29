//! The text beside a floating picture, as Word and OpenDocument state it
//! (`features/ambre-spec-prose-images.md section 3`).

use ambre_core::{PrintLength, Pt};
use serde::{Deserialize, Serialize};

use crate::model::Alignment;

/// How far a frame may stand from a place and still read as standing there.
const AT: PrintLength<Pt> = PrintLength::new(1.0);

/// A picture with the text of the page beside it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Beside {
    /// The side of the column the picture stands on.
    pub side: Side,
    /// The distance from the picture to the text.
    pub distance: PrintLength<Pt>,
}

/// A side of the column of text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    /// The side an alignment names. The middle is none.
    #[must_use]
    pub const fn of(alignment: Alignment) -> Option<Self> {
        match alignment {
            Alignment::Start | Alignment::Justified => Some(Self::Left),
            Alignment::End => Some(Self::Right),
            Alignment::Center => None,
        }
    }

    /// The alignment that puts a picture on this side.
    #[must_use]
    pub const fn alignment(self) -> Alignment {
        match self {
            Self::Left => Alignment::Start,
            Self::Right => Alignment::End,
        }
    }
}

/// How a frame lets the text run around it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrap {
    /// Around its box.
    Box,
    /// Around the outline of the picture, or inside it.
    Outline,
    /// Over it, under it, or on its own lines.
    Apart,
}

/// Where a frame stands across the column.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Across {
    /// On a side, or in the middle.
    Side(Alignment),
    /// Toward a side of the page, not of the column.
    Toward(Alignment),
    /// Its left edge, from the left of the column.
    At(PrintLength<Pt>),
    /// Not said, or from a place that is no column.
    Elsewhere,
}

/// Where the top of a frame stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Down {
    /// At the top of the paragraph that holds it.
    Top,
    Elsewhere,
}

impl Down {
    /// The place of a frame `offset` under the top of its paragraph.
    #[must_use]
    pub fn under(offset: PrintLength<Pt>) -> Self {
        if offset.get().abs() <= AT.get() {
            Self::Top
        } else {
            Self::Elsewhere
        }
    }
}

/// A frame, as a file states it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub wrap: Wrap,
    pub across: Across,
    pub down: Down,
    pub width: PrintLength<Pt>,
    /// The distances the frame keeps at its left and at its right.
    pub distances: (PrintLength<Pt>, PrintLength<Pt>),
    /// The width of the text of the page. `None` when the file states none.
    pub column: Option<PrintLength<Pt>>,
}

/// Whether the reading is what the file states, or the nearest thing to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    Exact,
    Nearest,
}

impl Frame {
    /// The text beside the picture, on the side it is nearest to. `None` for
    /// a frame that no text stands beside, and for one in the middle.
    #[must_use]
    pub fn beside(&self) -> (Option<Beside>, Fit) {
        if self.wrap == Wrap::Apart {
            return (None, Fit::Nearest);
        }
        let column = self.column.unwrap_or(PrintLength::ZERO);
        let (side, fit) = match self.across {
            Across::Side(alignment) => match Side::of(alignment) {
                Some(side) => (side, Fit::Exact),
                None => return (None, Fit::Nearest),
            },
            Across::Toward(alignment) => match Side::of(alignment) {
                Some(side) => (side, Fit::Nearest),
                None => return (None, Fit::Nearest),
            },
            Across::At(left) => {
                let right = column.get() - left.get() - self.width.get();
                let side = if self.column.is_some() && right < left.get() {
                    Side::Right
                } else {
                    Side::Left
                };
                let gap = match side {
                    Side::Left => left.get(),
                    Side::Right => right,
                };
                let stands = gap.abs() <= AT.get();
                (side, if stands { Fit::Exact } else { Fit::Nearest })
            }
            Across::Elsewhere => (Side::Left, Fit::Nearest),
        };
        let distance = match side {
            Side::Left => self.distances.1,
            Side::Right => self.distances.0,
        };
        let exact = fit == Fit::Exact && self.wrap == Wrap::Box && self.down == Down::Top;
        (
            Some(Beside { side, distance }),
            if exact { Fit::Exact } else { Fit::Nearest },
        )
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "floating_tests.rs"]
mod tests;
