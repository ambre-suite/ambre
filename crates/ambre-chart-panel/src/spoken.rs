//! What a screen reader says of a chart (`CHART-027`).

use ambre_chart::{ChartWords, Drawing, FigureOf, Peak, summary};
use ambre_commands::trf;

use crate::names::kind_name;

/// The kind, the title, the count of series and of points, and the two ends.
#[must_use]
pub fn built(drawing: &Drawing, figures: &impl ChartWords) -> String {
    let facts = summary(drawing);
    let kind = kind_name(facts.kind);
    let mut said = match &facts.title {
        Some(title) if !title.as_str().is_empty() => {
            trf!(
                "Chart, {kind}: {title}.",
                kind = kind,
                title = title.as_str()
            )
        }
        _ => trf!("Chart, {kind}.", kind = kind),
    };
    said.push(' ');
    said.push_str(&trf!(
        "Series: {series}. Points: {points}.",
        series = facts.series.get(),
        points = facts.places.get()
    ));
    let peak = |peak: &Peak| {
        let value = figures.figure(peak.value, FigureOf::Main);
        let of = match &peak.label {
            Some(label) => format!("{}, {}", peak.series.as_str(), label.as_str()),
            None => peak.series.as_str().to_owned(),
        };
        (of, value)
    };
    if let Some((of, value)) = facts.highest.as_ref().map(peak) {
        said.push(' ');
        said.push_str(&trf!(
            "Highest: {of}: {value}.",
            of = of,
            value = value.as_str()
        ));
    }
    if let Some((of, value)) = facts.lowest.as_ref().map(peak) {
        said.push(' ');
        said.push_str(&trf!(
            "Lowest: {of}: {value}.",
            of = of,
            value = value.as_str()
        ));
    }
    said
}
