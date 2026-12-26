//! The kind Ambre proposes for a range (`ambre-spec-charts.md` section 1.3).
//! The first rule that fits answers.

use ambre_core::index::{Len, Pos};

use crate::look::{AxisSide, ChartKind, SeriesLook, SeriesShape, SeriesSlot};
use crate::table::Place;

/// The labels a row of columns still has the width to name.
const LABELS_OF_COLUMNS: u32 = 12;

/// What the first column of a range holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirstColumn {
    Dates,
    Texts,
    Numbers,
}

/// Whether the numbers of a series are written as percentages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FigureUnit {
    Plain,
    Percentage,
}

/// What a proposal reads of a range.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RangeShape {
    pub first: FirstColumn,
    pub places: Len<Place>,
    /// The unit of each series, in the order of the range. With numbers in
    /// the first column, that column is no series.
    pub series: Vec<FigureUnit>,
}

/// What a new chart starts from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proposal {
    pub kind: ChartKind,
    /// The series that differ from the default, a line on the second axis.
    pub series: Option<(Pos<SeriesSlot>, SeriesLook)>,
}

/// The chart proposed for `range`.
#[must_use]
pub fn propose(range: &RangeShape) -> Proposal {
    let plain = |kind| Proposal { kind, series: None };
    if range.first == FirstColumn::Dates {
        return plain(ChartKind::Lines);
    }
    if range.first == FirstColumn::Numbers && range.series.len() == 1 {
        return plain(ChartKind::Scatter);
    }
    let mut shares = range
        .series
        .iter()
        .enumerate()
        .filter(|(_, unit)| **unit == FigureUnit::Percentage);
    if range.series.len() > 1
        && let (Some((at, _)), None) = (shares.next(), shares.next())
    {
        return Proposal {
            kind: ChartKind::Combined,
            series: Some((
                Pos::from_usize(at),
                SeriesLook {
                    shape: Some(SeriesShape::Line),
                    side: AxisSide::Second,
                    ..SeriesLook::default()
                },
            )),
        };
    }
    plain(if range.places.get() > LABELS_OF_COLUMNS {
        ChartKind::Bars
    } else {
        ChartKind::Columns
    })
}

#[cfg(test)]
#[path = "propose_tests.rs"]
mod tests;
