//! The kinds a plot holds, joined into one kind of Ambre.
//!
//! A part holds one group per kind and per axis: the columns, then the lines
//! drawn over them. Ambre holds one kind, and a shape per series in a
//! combined chart.

use ambre_chart::{AxisSide, BarGap, ChartKind, ChartLoss, FileSeries, ForeignKind, Stacking};
use ambre_core::Bounded;
use ambre_opc::dom::{Element, Ns};

use super::names::{meet_child, number, value};
use crate::kinds::{GroupKind, abreast, join};
use crate::losses::Losses;

/// One group of the plot.
pub(super) struct Group<'e> {
    pub(super) element: &'e Element,
    pub(super) kind: GroupKind,
    pub(super) stacking: Stacking,
    pub(super) is_solid: bool,
}

impl<'e> Group<'e> {
    /// The series of the group, each with its place in the whole chart.
    pub(super) fn series(&self) -> impl Iterator<Item = (u32, &'e Element)> {
        let series = self.element.elements().filter(|e| e.is(Ns::C, "ser"));
        series.map(|e| (number(e, "order").unwrap_or(u32::MAX), e))
    }

    /// The axes the group reads against, by their id.
    pub(super) fn axes(&self) -> impl Iterator<Item = &'e str> {
        let ids = self.element.elements().filter(|e| e.is(Ns::C, "axId"));
        ids.filter_map(|id| id.attr("val"))
    }
}

/// The groups of a plot, in the order of the file.
pub(super) struct Groups<'e> {
    pub(super) list: Vec<Group<'e>>,
}

impl<'e> Groups<'e> {
    /// The groups of `plot`, or the kind among them that Ambre does not draw.
    pub(super) fn of(plot: &'e Element) -> Result<Self, ForeignKind> {
        let mut list = Vec::new();
        for element in plot.elements().filter(|e| e.ns == Ns::C) {
            let (kind, is_solid) = match element.name() {
                "barChart" => (bars_of(element), false),
                "bar3DChart" => (bars_of(element), true),
                "lineChart" => (GroupKind::Lines, false),
                "line3DChart" => (GroupKind::Lines, true),
                "areaChart" => (GroupKind::Area, false),
                "area3DChart" => (GroupKind::Area, true),
                "pieChart" | "ofPieChart" => (GroupKind::Pie, false),
                "pie3DChart" => (GroupKind::Pie, true),
                "doughnutChart" => (GroupKind::Doughnut, false),
                "scatterChart" => (GroupKind::Scatter, false),
                "bubbleChart" => return Err(ForeignKind::Bubble),
                "radarChart" => return Err(ForeignKind::Radar),
                "stockChart" => return Err(ForeignKind::Stock),
                "surfaceChart" | "surface3DChart" => return Err(ForeignKind::Surface),
                _ => continue,
            };
            list.push(Group {
                element,
                kind,
                stacking: match value(element, "grouping") {
                    Some("stacked") => Stacking::Stacked,
                    Some("percentStacked") => Stacking::Full,
                    _ => Stacking::Apart,
                },
                is_solid,
            });
        }
        Ok(Self { list })
    }
}

fn bars_of(element: &Element) -> GroupKind {
    match value(element, "barDir") {
        Some("bar") => GroupKind::Bars,
        _ => GroupKind::Columns,
    }
}

/// The one kind of the groups of a plot.
pub(super) struct Joined {
    pub(super) kind: ChartKind,
    pub(super) stacking: Stacking,
    pub(super) gap: Bounded<BarGap>,
}

/// The kind that draws every group, or `None` when no kind of Ambre does.
pub(super) fn joined(groups: &Groups<'_>, losses: &mut Losses) -> Option<Joined> {
    for group in &groups.list {
        for name in ["dropLines", "hiLowLines", "upDownBars", "serLines"] {
            meet_child(losses, group.element, name, ChartLoss::DropLines);
        }
        if group.element.name() == "ofPieChart" {
            losses.meet(ChartLoss::SplitPie);
        }
    }
    let kinds: Vec<_> = groups.list.iter().map(|g| (g.kind, g.stacking)).collect();
    let (kind, stacking) = join(&kinds, losses)?;
    let bars = |group: &&Group<'_>| matches!(group.kind, GroupKind::Columns | GroupKind::Bars);
    Some(Joined {
        kind,
        stacking,
        gap: groups
            .list
            .iter()
            .find(bars)
            .map(gap_of)
            .unwrap_or_default(),
    })
}

impl Joined {
    /// `series` with what its group says of it in a combined chart.
    pub(super) fn placed(
        &self,
        mut series: FileSeries,
        group: &Group<'_>,
        side: AxisSide,
    ) -> FileSeries {
        if self.kind == ChartKind::Combined {
            series.look.side = side;
            series.look.shape = Some(group.kind.shape());
        }
        series
    }
}

/// The share of a place the bars of `group` leave empty.
fn gap_of(group: &Group<'_>) -> Bounded<BarGap> {
    let bars = abreast(group.stacking, group.series().count());
    crate::kinds::gap_of(number(group.element, "gapWidth"), bars)
}
