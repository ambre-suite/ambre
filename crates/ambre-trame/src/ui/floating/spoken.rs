//! What a screen reader says of an object over the cells (`CHART-027`).

use ambre_chart::{ChartKind, ChartWords as _, FigureOf, Peak, summary};
use ambre_commands::{tr, trf};

use crate::message::{ChartView, FloatingBody, FloatingView};
use crate::render::ChartFigures;

/// The name of a kind, as the panel lists it.
#[must_use]
pub fn kind_name(kind: ChartKind) -> &'static str {
    match kind {
        ChartKind::Columns => tr!("Columns"),
        ChartKind::Bars => tr!("Bars"),
        ChartKind::Lines => tr!("Lines"),
        ChartKind::Area => tr!("Area"),
        ChartKind::Pie => tr!("Pie"),
        ChartKind::Doughnut => tr!("Doughnut"),
        ChartKind::Scatter => tr!("Scatter"),
        ChartKind::Combined => tr!("Combined"),
    }
}

/// The text of `view`: the description of the user, or the one Ambre builds
/// (`CHART-028`).
#[must_use]
pub fn spoken(view: &FloatingView) -> String {
    if !view.description.is_empty() {
        return view.description.clone();
    }
    match &view.body {
        FloatingBody::Chart(chart) => built(chart),
        FloatingBody::Picture(_) => tr!("Picture without a description").to_owned(),
        FloatingBody::Later => tr!("A newer version of Ambre draws this object").to_owned(),
    }
}

/// The kind, the title, the count of series and of points, and the two ends.
pub(crate) fn built(chart: &ChartView) -> String {
    let facts = summary(&chart.drawing);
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
    let figures = ChartFigures::new(&chart.styles);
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
