//! A chart part, read into the model.

use ambre_chart::{
    ChartKind, ChartLook, ChartLoss, ChartText, EmptyCells, FileAcross, FileCell, FileChart,
    LegendPlace, Solid, SolidAngles, ValueLabels,
};
use ambre_core::{Payload, Rgb, Validated};
use ambre_opc::PartBytes;
use ambre_opc::dom::{self, Element, Ns, XmlError};

use super::axes::Axes;
use super::groups::{Group, Groups, joined};
use super::names::{SOLIDS, child, flag, is_set, number, value};
use super::series::read_series;
use crate::reading::{Reading, ThemeColour};

/// The chart the part holds. `theme` answers the colours of the theme of the
/// file.
///
/// # Errors
///
/// [`XmlError`] for a part that is no XML, or past the bounds of a tree. A
/// part of another root answers [`XmlError::Malformed`].
pub fn read(
    part: &Payload<PartBytes>,
    theme: &dyn Fn(ThemeColour) -> Option<Rgb>,
) -> Result<Reading, XmlError> {
    let root = dom::parse(part)?;
    let chart = child(&root, "chart").ok_or(XmlError::Malformed)?;
    let plot = child(chart, "plotArea").ok_or(XmlError::Malformed)?;
    let groups = match Groups::of(plot) {
        Ok(groups) => groups,
        Err(foreign) => return Ok(Reading::Foreign(foreign)),
    };
    let mut losses = Losses::default();
    let Some(joined) = joined(&groups, &mut losses) else {
        return Ok(Reading::Foreign(ambre_chart::ForeignKind::Mixed));
    };
    let axes = Axes::of(plot, &groups, joined.kind, &mut losses);
    let mut series = Vec::new();
    for group in &groups.list {
        for (order, element) in group.series() {
            let side = axes.side_of(group);
            let one = read_series(element, group, theme, &mut losses);
            series.push((order, joined.placed(one, group, side)));
        }
    }
    series.sort_by_key(|(order, _)| *order);
    let series: Vec<_> = series.into_iter().map(|(_, series)| series).collect();
    if joined.kind == ChartKind::Doughnut && series.len() > 1 {
        losses.meet(ChartLoss::OuterRings);
    }
    if child(plot, "dTable").is_some() {
        losses.meet(ChartLoss::DataTable);
    }

    let alone = match series.as_slice() {
        [one] => one.name.cells.first().and_then(text_of),
        _ => None,
    };
    let look = ChartLook {
        kind: joined.kind,
        stacking: joined.stacking,
        title: title_of(chart, alone),
        legend: legend_of(chart, &mut losses),
        labels: labels_of(&groups, joined.kind, &mut losses),
        empty: match value(chart, "dispBlanksAs") {
            Some("zero") => EmptyCells::Zero,
            Some("span") => EmptyCells::Joined,
            _ => EmptyCells::Gap,
        },
        gap: joined.gap,
        order: axes.order,
        across: axes.across.look,
        main: axes.main.look,
        second: axes.second.look,
    };
    let chart = FileChart {
        look,
        across: if joined.kind == ChartKind::Scatter {
            FileAcross::Numbers
        } else {
            axes.across_kind
        },
        formats: ambre_chart::AxisFormats {
            across: axes.across.format,
            main: axes.main.format,
            second: axes.second.format,
        },
        solid: solid_of(chart, &groups),
        series,
    };
    Ok(Reading::Chart {
        chart: Box::new(chart),
        losses: losses.0,
    })
}

/// The losses of one part, each once, in the order they were met.
#[derive(Default)]
pub(super) struct Losses(Vec<ChartLoss>);

impl Losses {
    pub(super) fn meet(&mut self, loss: ChartLoss) {
        if !self.0.contains(&loss) {
            self.0.push(loss);
        }
    }

    /// The loss, when `element` holds the `c:` element `name`.
    pub(super) fn meet_child(&mut self, element: &Element, name: &str, loss: ChartLoss) {
        if child(element, name).is_some() {
            self.meet(loss);
        }
    }
}

fn text_of(cell: &FileCell) -> Option<Validated<ChartText>> {
    match cell {
        FileCell::Text(text) => Some(text.clone()),
        FileCell::Empty | FileCell::Number(_) => None,
    }
}

/// The title of the chart. One left to Excel is the name of the only series.
fn title_of(chart: &Element, alone: Option<Validated<ChartText>>) -> Option<Validated<ChartText>> {
    let title = child(chart, "title")?;
    match child(title, "tx") {
        Some(_) => words_of(title),
        None => alone,
    }
}

/// The text of a `c:title`: its paragraphs on one line, or the cell it cites.
pub(super) fn words_of(title: &Element) -> Option<Validated<ChartText>> {
    let tx = child(title, "tx")?;
    let text = if let Some(rich) = child(tx, "rich") {
        let paragraphs = rich.elements().filter(|e| e.is(Ns::A, "p"));
        let runs = |p: &Element| -> String {
            p.elements()
                .map(|run| match run.name() {
                    "br" => " ".to_owned(),
                    _ => run.child(Ns::A, "t").map(Element::text).unwrap_or_default(),
                })
                .collect()
        };
        paragraphs.map(runs).collect::<Vec<_>>().join(" ")
    } else {
        tx.descendants(Ns::C, "v").first().map(|v| v.text())?
    };
    let text = text.trim();
    (!text.is_empty()).then(|| Validated::new(text))
}

fn legend_of(chart: &Element, losses: &mut Losses) -> LegendPlace {
    let Some(legend) = child(chart, "legend") else {
        return LegendPlace::Hidden;
    };
    match value(legend, "legendPos") {
        Some("b") => LegendPlace::Below,
        Some("t") => {
            losses.meet(ChartLoss::LegendPlace);
            LegendPlace::Below
        }
        Some("l") => {
            losses.meet(ChartLoss::LegendPlace);
            LegendPlace::Right
        }
        // The right is the place a file leaves unsaid.
        _ => LegendPlace::Right,
    }
}

/// The labels of the marks. A file sets them per kind and per series; Ambre
/// holds one choice, that of the first series that shows some.
fn labels_of(groups: &Groups<'_>, kind: ChartKind, losses: &mut Losses) -> Option<ValueLabels> {
    let mut met = Vec::new();
    for group in &groups.list {
        let own = child(group.element, "dLbls");
        for (_, series) in group.series() {
            met.push(
                child(series, "dLbls")
                    .or(own)
                    .map_or(ValueLabels::Hidden, |labels| {
                        if ["showCatName", "showSerName"]
                            .iter()
                            .any(|name| is_set(labels, name))
                        {
                            losses.meet(ChartLoss::PartLabels);
                        }
                        if is_set(labels, "delete") {
                            ValueLabels::Hidden
                        } else if is_set(labels, "showPercent") {
                            ValueLabels::Percentage
                        } else if is_set(labels, "showVal") {
                            ValueLabels::Value
                        } else {
                            ValueLabels::Hidden
                        }
                    }),
            );
        }
    }
    let shown = met
        .iter()
        .copied()
        .find(|labels| *labels != ValueLabels::Hidden);
    let labels = shown.unwrap_or(ValueLabels::Hidden);
    if met.iter().any(|other| *other != labels) {
        losses.meet(ChartLoss::PartLabels);
    }
    let default = ChartLook {
        kind,
        ..ChartLook::default()
    }
    .drawn_labels();
    (labels != default).then_some(labels)
}

/// The 3D settings, when a kind of the plot is a 3D one.
fn solid_of(chart: &Element, groups: &Groups<'_>) -> Option<Solid> {
    let group: &Group<'_> = groups.list.iter().find(|group| group.is_solid)?;
    let name = value(group.element, "shape");
    let bars = SOLIDS.iter().find(|(_, known)| Some(*known) == name);
    let mut solid = Solid {
        bars: bars.map(|(bar, _)| *bar).unwrap_or_default(),
        gap: number(group.element, "gapDepth").and_then(ambre_core::Bounded::new),
        ..Solid::default()
    };
    if let Some(view) = child(chart, "view3D") {
        solid.tilt = number(view, "rotX").and_then(ambre_core::Bounded::new);
        solid.turn = number(view, "rotY").and_then(ambre_core::Bounded::new);
        solid.perspective = number(view, "perspective").and_then(ambre_core::Bounded::new);
        solid.height = number(view, "hPercent").and_then(ambre_core::Bounded::new);
        solid.depth = number(view, "depthPercent").and_then(ambre_core::Bounded::new);
        solid.angles = match flag(view, "rAngAx") {
            None => SolidAngles::Unsaid,
            Some(true) => SolidAngles::Right,
            Some(false) => SolidAngles::Free,
        };
    }
    Some(solid)
}
