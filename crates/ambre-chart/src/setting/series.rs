//! The settings of one series.

use ambre_core::Rgb;
use serde::{Deserialize, Serialize};

use super::Stored;
use super::words::Word;
use crate::look::{AxisSide, MarkerDots, SeriesLook, SeriesShape, Smoothing};

ambre_core::crdt_names! {
    /// The keys of one series of a chart.
    pub enum SeriesKey: FieldKey {
        /// Its colour, the integer `0xRRGGBB`. Absent is a slot of the theme.
        Colour = "colour",
        Shape = "shape",
        Side = "side",
        Markers = "markers",
        Smoothing = "smoothing",
    }
}

/// One setting of a series, with the value the user gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SeriesSetting {
    Colour(Option<Rgb>),
    Shape(Option<SeriesShape>),
    Side(AxisSide),
    Markers(MarkerDots),
    Smoothing(Smoothing),
}

impl SeriesSetting {
    #[must_use]
    pub const fn key(self) -> SeriesKey {
        match self {
            Self::Colour(_) => SeriesKey::Colour,
            Self::Shape(_) => SeriesKey::Shape,
            Self::Side(_) => SeriesKey::Side,
            Self::Markers(_) => SeriesKey::Markers,
            Self::Smoothing(_) => SeriesKey::Smoothing,
        }
    }

    /// What the document holds for it, `None` for the default.
    #[must_use]
    pub fn stored(self) -> Option<Stored> {
        match self {
            Self::Colour(colour) => colour.map(|c| Stored::Number(f64::from(c.bits()))),
            Self::Shape(shape) => shape.map(Word::stored),
            Self::Side(side) => (side != AxisSide::default()).then(|| side.stored()),
            Self::Markers(dots) => (dots != MarkerDots::default()).then(|| dots.stored()),
            Self::Smoothing(bend) => (bend != Smoothing::default()).then(|| bend.stored()),
        }
    }

    /// The setting a document holds under `key`, `None` for a value no build
    /// writes.
    #[must_use]
    pub fn read(key: SeriesKey, stored: &Stored) -> Option<Self> {
        Some(match key {
            SeriesKey::Colour => {
                let bits = stored.whole().filter(|bits| *bits <= 0x00FF_FFFF)?;
                Self::Colour(Some(Rgb::from_bits(bits)))
            }
            SeriesKey::Shape => Self::Shape(Some(Word::read(stored)?)),
            SeriesKey::Side => Self::Side(Word::read(stored)?),
            SeriesKey::Markers => Self::Markers(Word::read(stored)?),
            SeriesKey::Smoothing => Self::Smoothing(Word::read(stored)?),
        })
    }

    pub const fn apply(self, look: &mut SeriesLook) {
        match self {
            Self::Colour(colour) => look.colour = colour,
            Self::Shape(shape) => look.shape = shape,
            Self::Side(side) => look.side = side,
            Self::Markers(dots) => look.markers = dots,
            Self::Smoothing(bend) => look.smoothing = bend,
        }
    }

    /// Every setting of `look`.
    #[must_use]
    pub const fn all(look: &SeriesLook) -> [Self; 5] {
        [
            Self::Colour(look.colour),
            Self::Shape(look.shape),
            Self::Side(look.side),
            Self::Markers(look.markers),
            Self::Smoothing(look.smoothing),
        ]
    }
}
