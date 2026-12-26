//! The values a chart reads, as the Logic thread takes them from a sheet or
//! from the table of a board.

use ambre_client_core::CellFloat;
use ambre_core::index::{Axis, Len, Pos};
use ambre_core::{Bounded, Validated};

use crate::look::{ChartText, SeriesLook, SeriesSlot};

/// The places of a chart: one per label, or one per point of a scatter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {}

impl Axis for Place {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Place");
}

/// One cell of a series.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ChartCell {
    Number(Bounded<CellFloat>),
    Empty,
    /// A text or an error: a missing point, never a zero (`CHART-014`).
    Unreadable,
}

/// What places a point from left to right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Across<'t> {
    /// One label after the other, at equal distances.
    Labels,
    /// The day of each place, at its true distance (`CHART-019`).
    Dates(&'t [Option<Bounded<CellFloat>>]),
    /// The X of each point of a scatter (`CHART-020`).
    Numbers(&'t [Option<Bounded<CellFloat>>]),
}

/// One series of the chart.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartSeries<'t> {
    pub name: Validated<ChartText>,
    pub slot: Pos<SeriesSlot>,
    pub look: SeriesLook,
    pub cells: &'t [ChartCell],
    /// The X of its own that an imported series may name.
    pub own_across: Option<&'t [Option<Bounded<CellFloat>>]>,
}

/// The values of one chart, hidden lines and hidden series left out.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartTable<'t> {
    pub places: Len<Place>,
    pub across: Across<'t>,
    pub series: Vec<ChartSeries<'t>>,
}

/// The figure `value` when it is finite. A sum past the largest number is a
/// missing point, as an error is.
pub(crate) fn finite(value: f64) -> Option<Bounded<CellFloat>> {
    Bounded::<CellFloat>::new(value)
}
