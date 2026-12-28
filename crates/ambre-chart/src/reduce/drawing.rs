//! A chart ready for the painter: what the Logic thread sends to the UI thread.

use ambre_client_core::CellFloat;
use ambre_core::index::{Len, Pos};
use ambre_core::{Bounded, Validated};
use serde::{Deserialize, Serialize};

use crate::look::{ChartLook, ChartText, SeriesLook, SeriesShape, SeriesSlot};
use crate::scale::Extent;
use crate::table::Place;

/// One value of a series, where the painter draws it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    /// The place whose label names the mark.
    pub place: Pos<Place>,
    /// Where it stands from left to right: the rank of its label, its day or
    /// its X.
    pub across: Bounded<CellFloat>,
    /// Where it starts and where it ends on the axis of the values.
    pub from: Bounded<CellFloat>,
    pub to: Bounded<CellFloat>,
    /// The value of the cell.
    pub value: Bounded<CellFloat>,
    /// Its part of the sizes at its place, or of the whole pie.
    pub share: Bounded<CellFloat>,
}

/// One series of a reduced chart.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrawnSeries {
    pub name: Validated<ChartText>,
    pub slot: Pos<SeriesSlot>,
    pub look: SeriesLook,
    pub shape: SeriesShape,
    /// The marks, in one run per stretch with no gap.
    pub runs: Vec<Vec<Mark>>,
    /// The lower edge of a stacked area, reduced on its own: it is the upper
    /// edge of the series below, so the two meet. Empty elsewhere.
    pub floor: Vec<Vec<Mark>>,
}

/// The label of one place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaceLabel {
    pub place: Pos<Place>,
    pub across: Bounded<CellFloat>,
    pub text: Validated<ChartText>,
}

/// What the reduction left out, which the panel says.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Crowding {
    /// The bars are thinner than a pixel, so most are not drawn.
    Bars,
    /// The smallest slices are drawn as one, of this share at most.
    Slices { share: Bounded<CellFloat> },
}

/// Why a chart holds no mark (`CHART-057`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blank {
    /// No cell of the series holds a number.
    NoNumber,
    /// A pie draws what is above zero, and nothing is.
    NothingAboveZero,
    /// No place of a scatter holds both numbers of a point.
    NoPoint,
}

/// A chart ready for the painter, in the size of the screen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Drawing {
    pub look: ChartLook,
    pub places: Len<Place>,
    /// The labels of the marks kept, and of places at equal distances.
    pub labels: Vec<PlaceLabel>,
    /// The ends of a date axis, or of the X of a scatter.
    pub across: Option<Extent>,
    /// The ends of each value axis, over every value and not over those kept.
    pub main: Option<Extent>,
    pub second: Option<Extent>,
    pub series: Vec<DrawnSeries>,
    pub crowding: Option<Crowding>,
    /// The places from one spaced label to the next.
    pub spacing: Len<Place>,
    /// The highest and the lowest value, over every value.
    pub highest: Option<PeakAt>,
    pub lowest: Option<PeakAt>,
}

impl Drawing {
    /// The places with a slice of their own in a pie or in a ring, in order.
    /// The rank of one here is its colour, so a label keeps one colour through
    /// every ring (`CHART-059`).
    pub(crate) fn sliced(&self) -> Vec<Pos<Place>> {
        let marks = self.series.iter().flat_map(|series| &series.runs).flatten();
        let mut places: Vec<_> = marks.map(|mark| mark.place).collect();
        places.sort_unstable();
        places.dedup();
        places
    }

    /// Why there is nothing to draw, `None` when a mark is drawn.
    #[must_use]
    pub fn blank(&self) -> Option<Blank> {
        if self.highest.is_none() {
            return Some(Blank::NoNumber);
        }
        let mut runs = self.series.iter().flat_map(|series| &series.runs);
        if runs.any(|run| !run.is_empty()) {
            return None;
        }
        Some(if self.look.kind.is_round() {
            Blank::NothingAboveZero
        } else {
            Blank::NoPoint
        })
    }
}

/// Where the highest or the lowest value of a chart stands.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PeakAt {
    pub series: Validated<ChartText>,
    pub place: Pos<Place>,
    pub value: Bounded<CellFloat>,
}
