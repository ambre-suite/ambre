//! What places the points of a chart from left to right, for the cells of a
//! sheet and for the values of a board.

use ambre_client_core::CellFloat;
use ambre_core::index::{Len, Pos};
use ambre_core::{Bounded, Flag as _};

use crate::file::FileAcross;
use crate::look::ChartKind;
use crate::table::{ChartCell, Place};

ambre_core::define_flag! {
    /// Whether the labels of a chart are days. One without labels has none.
    pub enum LabelDays {
        Other,
        Days,
    }
}

/// What places the points of a chart of `kind`: the choice of the user, or
/// what the labels hold. A line over days stands at true intervals
/// (`CHART-019`). `labels` is `None` for a chart that names no place.
#[must_use]
pub fn placing(
    kind: ChartKind,
    chosen: Option<FileAcross>,
    labels: Option<LabelDays>,
) -> FileAcross {
    if kind == ChartKind::Scatter {
        return FileAcross::Numbers;
    }
    let Some(labels) = labels.filter(|_| !kind.is_round()) else {
        return FileAcross::Labels;
    };
    let days = match chosen {
        Some(chosen) => chosen == FileAcross::Dates,
        None => matches!(kind, ChartKind::Lines | ChartKind::Area) && labels.as_bool(),
    };
    if days {
        FileAcross::Dates
    } else {
        FileAcross::Labels
    }
}

/// The labels of a chart read as numbers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AcrossValues {
    pub values: Vec<Option<Bounded<CellFloat>>>,
    /// The first label among the numbers that holds none.
    pub unread: Option<Pos<Place>>,
}

/// The number of each label when at least half of the filled ones hold one,
/// and else the rank of each place (`CHART-058`).
#[must_use]
pub fn across_values(labels: impl IntoIterator<Item = ChartCell>) -> AcrossValues {
    let mut read = AcrossValues::default();
    let (mut numbers, mut texts) = (0_usize, 0_usize);
    for (at, label) in labels.into_iter().enumerate() {
        read.values.push(match label {
            ChartCell::Number(value) => {
                numbers += 1;
                Some(value)
            }
            ChartCell::Empty => None,
            ChartCell::Unreadable => {
                texts += 1;
                read.unread.get_or_insert(Pos::from_usize(at));
                None
            }
        });
    }
    if numbers > 0 && numbers >= texts {
        return read;
    }
    AcrossValues {
        values: (1..=read.values.len())
            .map(|rank| Bounded::<CellFloat>::new(f64::from(Len::<Place>::of(rank).get())))
            .collect(),
        unread: None,
    }
}
