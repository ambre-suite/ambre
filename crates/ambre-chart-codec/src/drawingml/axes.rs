//! The axes of the plot.

use ambre_chart::{
    AxisLook, AxisSide, BarOrder, ChartKind, ChartLoss, FileAcross, FormatCode, GridLines,
};
use ambre_core::{Bounded, Validated};
use ambre_opc::dom::{Element, Ns};

use super::groups::{Group, Groups};
use super::names::{child, flag, is_set, meet_child, number, value};
use super::read::words_of;
use crate::kinds::GroupKind;
use crate::losses::Losses;

/// What the file says of one axis.
#[derive(Default)]
pub(super) struct FileAxis {
    pub(super) look: AxisLook,
    pub(super) format: Option<Validated<FormatCode>>,
}

/// The axes the series read against.
pub(super) struct Axes {
    pub(super) across: FileAxis,
    pub(super) across_kind: FileAcross,
    pub(super) main: FileAxis,
    pub(super) second: FileAxis,
    /// The order of the labels of horizontal bars.
    pub(super) order: BarOrder,
    /// The id of the main value axis.
    main_id: Option<String>,
}

impl Axes {
    pub(super) fn of(
        plot: &Element,
        groups: &Groups<'_>,
        kind: ChartKind,
        losses: &mut Losses,
    ) -> Self {
        let all: Vec<&Element> = plot
            .elements()
            .filter(|e| e.ns == Ns::C && matches!(e.name(), "catAx" | "dateAx" | "valAx"))
            .collect();
        let named = |id: &str| {
            all.iter()
                .copied()
                .find(|axis| value(axis, "axId") == Some(id))
        };
        let mut across = None;
        let mut values: Vec<&Element> = Vec::new();
        for group in &groups.list {
            for axis in group.axes().filter_map(named) {
                if measures(axis, group) {
                    if !values.iter().any(|met| std::ptr::eq(*met, axis)) {
                        values.push(axis);
                    }
                } else {
                    // The labels of a second axis repeat those of the first,
                    // so a file hides them.
                    across = across.or(Some(axis));
                }
            }
        }
        let mut read = |axis: Option<&Element>| axis.map(|axis| axis_of(axis, losses));
        let combined = kind == ChartKind::Combined;
        let mut across_axis = read(across).unwrap_or_default();
        if kind != ChartKind::Scatter {
            // The labels of a chart draw no grid of their own.
            across_axis.look.grid = GridLines::default();
        }
        // Horizontal bars start at the foot, unless the axis runs backwards.
        let backwards = across.is_some_and(is_backwards);
        if backwards && kind != ChartKind::Bars {
            losses.meet(ChartLoss::ReversedAxis);
        }
        let mut read = |axis: Option<&&Element>| axis.map(|axis| value_axis(axis, losses));
        let main = read(values.first()).unwrap_or_default();
        let mut second = read(values.get(1).filter(|_| combined)).unwrap_or_default();
        second.look.grid = GridLines::default();
        Self {
            across: across_axis,
            order: if kind == ChartKind::Bars && !backwards {
                BarOrder::FromFoot
            } else {
                BarOrder::FromTop
            },
            across_kind: match across.map(Element::name) {
                Some("dateAx") => FileAcross::Dates,
                _ => FileAcross::Labels,
            },
            main,
            second,
            main_id: values
                .first()
                .and_then(|axis| value(axis, "axId"))
                .map(str::to_owned),
        }
    }

    /// The axis the values of `group` read against.
    pub(super) fn side_of(&self, group: &Group<'_>) -> AxisSide {
        let reads_main = group.axes().any(|id| Some(id) == self.main_id.as_deref());
        if reads_main || self.main_id.is_none() {
            AxisSide::Main
        } else {
            AxisSide::Second
        }
    }
}

/// Whether `axis` measures the values of `group`. A scatter has two axes of
/// numbers, and the flat one holds its X.
fn measures(axis: &Element, group: &Group<'_>) -> bool {
    axis.name() == "valAx"
        && !(group.kind == GroupKind::Scatter && matches!(value(axis, "axPos"), Some("b" | "t")))
}

fn is_backwards(axis: &Element) -> bool {
    child(axis, "scaling").and_then(|scaling| value(scaling, "orientation")) == Some("maxMin")
}

fn value_axis(axis: &Element, losses: &mut Losses) -> FileAxis {
    if is_backwards(axis) {
        losses.meet(ChartLoss::ReversedAxis);
    }
    axis_of(axis, losses)
}

fn axis_of(axis: &Element, losses: &mut Losses) -> FileAxis {
    if is_set(axis, "delete") {
        losses.meet(ChartLoss::HiddenAxis);
    }
    let scaling = child(axis, "scaling");
    if let Some(scaling) = scaling {
        meet_child(losses, scaling, "logBase", ChartLoss::LogScale);
    }
    let bound = |name| {
        scaling
            .and_then(|scaling| number(scaling, name))
            .and_then(Bounded::new)
    };
    // A step counts days on an axis of dates, and only values take one here.
    let step = (axis.name() == "valAx")
        .then(|| number(axis, "majorUnit"))
        .flatten();
    let format = child(axis, "numFmt").filter(|format| {
        // A linked format is that of the cells.
        !matches!(format.attr("sourceLinked"), Some("1" | "true"))
    });
    FileAxis {
        look: AxisLook {
            title: child(axis, "title").and_then(words_of),
            lowest: bound("min"),
            highest: bound("max"),
            step: step.and_then(Bounded::new),
            grid: match child(axis, "majorGridlines") {
                Some(_) => GridLines::Shown,
                None => GridLines::Hidden,
            },
        },
        format: format
            .and_then(|format| format.attr("formatCode"))
            .filter(|code| !code.is_empty() && *code != "General")
            .map(Validated::new),
    }
}

/// Whether a line group marks its points when a series says nothing.
pub(super) fn marks_points(group: &Group<'_>) -> bool {
    flag(group.element, "marker") == Some(true)
}
