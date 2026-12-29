//! The series of a chart as its panel lists and changes them.

use ambre_core::Validated;
use ambre_core::id::{ChartLine, Id};
use ambre_core::index::Pos;
use serde::{Deserialize, Serialize};

use crate::look::{ChartText, SeriesLook, SeriesSlot};
use crate::setting::SeriesSetting;

/// Which lines of its cells are the series of a chart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SeriesIn {
    #[default]
    Columns,
    Rows,
}

impl SeriesIn {
    /// The other lines.
    #[must_use]
    pub const fn switched(self) -> Self {
        match self {
            Self::Columns => Self::Rows,
            Self::Rows => Self::Columns,
        }
    }
}

ambre_core::define_flag! {
    /// Whether a chart shows a line of its range.
    pub enum SeriesShown {
        Hidden,
        Shown,
    }
}

/// One change to a series.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeriesChange {
    Look(SeriesSetting),
    Shown(SeriesShown),
}

/// One series, as the panel lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct SeriesView {
    pub id: Id<ChartLine>,
    pub name: Validated<ChartText>,
    /// Its line in the cells, which picks the colour the theme gives it.
    pub slot: Pos<SeriesSlot>,
    pub look: SeriesLook,
    pub shown: SeriesShown,
}
