//! What a screen reader says of a chart (`CHART-027`). The words belong to the
//! application, in the language of the reader.

use ambre_client_core::CellFloat;
use ambre_core::index::{Len, Pos};
use ambre_core::{Bounded, Validated};

use crate::look::{ChartKind, ChartText, SeriesSlot};
use crate::reduce::{Drawing, PeakAt};
use crate::table::Place;

/// The highest or the lowest value of a chart.
#[derive(Clone, Debug, PartialEq)]
pub struct Peak {
    pub series: Validated<ChartText>,
    /// The label of the place, when the chart has labels.
    pub label: Option<Validated<ChartText>>,
    pub value: Bounded<CellFloat>,
}

/// The facts a reader hears first.
#[derive(Clone, Debug, PartialEq)]
pub struct Summary {
    pub kind: ChartKind,
    pub title: Option<Validated<ChartText>>,
    pub series: Len<SeriesSlot>,
    pub places: Len<Place>,
    /// `None` when the range holds no number.
    pub highest: Option<Peak>,
    pub lowest: Option<Peak>,
}

/// The facts of `drawing`. Its peaks are read over every value, so a value
/// the reduction left out is still named.
#[must_use]
pub fn summary(drawing: &Drawing) -> Summary {
    let peak = |peak: &PeakAt| Peak {
        series: peak.series.clone(),
        label: label_of(drawing, peak.place),
        value: peak.value,
    };
    Summary {
        kind: drawing.look.kind,
        title: drawing.look.title.clone(),
        series: Len::of(drawing.series.len()),
        places: drawing.places,
        highest: drawing.highest.as_ref().map(peak),
        lowest: drawing.lowest.as_ref().map(peak),
    }
}

/// The label of `place`, when the reduction kept it.
pub(crate) fn label_of(drawing: &Drawing, place: Pos<Place>) -> Option<Validated<ChartText>> {
    drawing
        .labels
        .iter()
        .find(|label| label.place == place)
        .map(|label| label.text.clone())
}
