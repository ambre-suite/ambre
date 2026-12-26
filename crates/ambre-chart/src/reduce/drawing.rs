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
    /// The smallest slices are drawn as one, of this share.
    Slices { share: Bounded<CellFloat> },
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

/// Where the highest or the lowest value of a chart stands.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PeakAt {
    pub series: Validated<ChartText>,
    pub place: Pos<Place>,
    pub value: Bounded<CellFloat>,
}
