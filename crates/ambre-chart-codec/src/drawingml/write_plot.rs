//! The groups, the series and the axes of a written part.

use ambre_chart::{
    AxisLook, AxisSide, BarOrder, ChartKind, FileAcross, FileCell, FileCells, FileChart,
    FileSeries, FormatCode, GridLines, MarkerDots, SeriesShape, Smoothing, Stacking, ValueLabels,
    shape_of,
};
use ambre_core::Validated;

use super::groups::{GroupKind, abreast};
use super::names::SOLIDS;
use super::write::{Part, drawn_solid, title};

/// The ids that join a group to its axes.
const ACROSS: [&str; 2] = ["1001", "1003"];
const VALUES: [&str; 2] = ["1002", "1004"];
/// The axis of the rows of a 3D chart.
const ROWS: &str = "1005";

/// The series drawn alike against one axis.
struct Drawn<'c> {
    kind: GroupKind,
    side: AxisSide,
    series: Vec<(usize, &'c FileSeries)>,
}

/// The plot of `chart`: its groups, then its axes.
pub(super) fn plot(out: &mut Part, chart: &FileChart) {
    out.open("c:plotArea");
    out.xml.empty("c:layout", &[]);
    let groups = groups_of(chart);
    for group in &groups {
        write_group(out, chart, group);
    }
    if !chart.look.kind.is_round() {
        write_axes(out, chart, AxisSide::Main);
        if groups.iter().any(|group| group.side == AxisSide::Second) {
            write_axes(out, chart, AxisSide::Second);
        }
        if drawn_solid(chart).is_some() && rows_have_axis(chart.look.kind) {
            write_rows_axis(out);
        }
    }
    out.close("c:plotArea");
}

fn groups_of(chart: &FileChart) -> Vec<Drawn<'_>> {
    let all: Vec<_> = chart.series.iter().enumerate().collect();
    let kind = match chart.look.kind {
        ChartKind::Columns => GroupKind::Columns,
        ChartKind::Bars => GroupKind::Bars,
        ChartKind::Lines => GroupKind::Lines,
        ChartKind::Area => GroupKind::Area,
        ChartKind::Pie => GroupKind::Pie,
        ChartKind::Doughnut => GroupKind::Doughnut,
        ChartKind::Scatter => GroupKind::Scatter,
        ChartKind::Combined => return combined(chart, &all),
    };
    vec![Drawn {
        kind,
        side: AxisSide::Main,
        series: all,
    }]
}

/// The groups of a combined chart. The main axis comes first, since a reader
/// takes the first axis of the part for the main one.
fn combined<'c>(chart: &FileChart, all: &[(usize, &'c FileSeries)]) -> Vec<Drawn<'c>> {
    let looks: Vec<_> = chart.series.iter().map(|series| series.look).collect();
    let drawn = [
        (SeriesShape::Area, GroupKind::Area),
        (SeriesShape::Columns, GroupKind::Columns),
        (SeriesShape::Line, GroupKind::Lines),
    ];
    let mut groups = Vec::new();
    for side in [AxisSide::Main, AxisSide::Second] {
        for (shape, kind) in drawn {
            let is_here = |(at, series): &&(usize, &FileSeries)| {
                series.look.side == side
                    && shape_of(&looks, ambre_core::index::Pos::from_usize(*at)) == shape
            };
            let series: Vec<_> = all.iter().filter(is_here).copied().collect();
            if !series.is_empty() {
                groups.push(Drawn { kind, side, series });
            }
        }
    }
    groups
}

/// The element of `kind`, flat or 3D.
const fn tag_of(kind: GroupKind, is_solid: bool) -> &'static str {
    match (kind, is_solid) {
        (GroupKind::Columns | GroupKind::Bars, false) => "c:barChart",
        (GroupKind::Columns | GroupKind::Bars, true) => "c:bar3DChart",
        (GroupKind::Lines, false) => "c:lineChart",
        (GroupKind::Lines, true) => "c:line3DChart",
        (GroupKind::Area, false) => "c:areaChart",
        (GroupKind::Area, true) => "c:area3DChart",
        (GroupKind::Pie, false) => "c:pieChart",
        (GroupKind::Pie, true) => "c:pie3DChart",
        (GroupKind::Doughnut, _) => "c:doughnutChart",
        (GroupKind::Scatter, _) => "c:scatterChart",
    }
}

fn write_group(out: &mut Part, chart: &FileChart, group: &Drawn<'_>) {
    let solid = drawn_solid(chart);
    let tag = tag_of(group.kind, solid.is_some());
    let is_bars = matches!(group.kind, GroupKind::Columns | GroupKind::Bars);
    let is_round = matches!(group.kind, GroupKind::Pie | GroupKind::Doughnut);
    out.open(tag);
    if is_bars {
        let along = if group.kind == GroupKind::Bars {
            "bar"
        } else {
            "col"
        };
        out.val("c:barDir", along);
    }
    if group.kind == GroupKind::Scatter {
        out.val("c:scatterStyle", "lineMarker");
    } else if !is_round {
        out.val(
            "c:grouping",
            match chart.look.drawn_stacking() {
                Stacking::Apart if is_bars => "clustered",
                Stacking::Apart => "standard",
                Stacking::Stacked => "stacked",
                Stacking::Full => "percentStacked",
            },
        );
    }
    out.flag("c:varyColors", is_round);
    for (at, series) in &group.series {
        write_series(out, chart, group.kind, *at, series);
    }
    labels(out, chart.look.drawn_labels());
    if is_bars {
        gap(out, chart, group.series.len());
        match &solid {
            Some(solid) => {
                out.number("c:gapDepth", solid.gap.map(|gap| gap.get()));
                let name = SOLIDS.iter().find(|(bar, _)| *bar == solid.bars);
                out.val("c:shape", name.map_or("box", |(_, name)| *name));
            }
            None if chart.look.drawn_stacking() != Stacking::Apart => {
                out.val("c:overlap", "100");
            }
            None => {}
        }
    } else if let Some(solid) = &solid
        && !is_round
    {
        out.number("c:gapDepth", solid.gap.map(|gap| gap.get()));
    }
    match group.kind {
        GroupKind::Lines if solid.is_none() => out.flag("c:marker", true),
        GroupKind::Pie if solid.is_none() => out.val("c:firstSliceAng", "0"),
        GroupKind::Doughnut => {
            out.val("c:firstSliceAng", "0");
            out.val("c:holeSize", "55");
        }
        _ => {}
    }
    if !is_round {
        out.val("c:axId", at_side(ACROSS, group.side));
        out.val("c:axId", at_side(VALUES, group.side));
        if solid.is_some() {
            // The format asks a 3D bar for a third axis, and 0 names none.
            let rows = if rows_have_axis(chart.look.kind) {
                ROWS
            } else {
                "0"
            };
            out.val("c:axId", rows);
        }
    }
    out.close(tag);
}

const fn at_side(ids: [&'static str; 2], side: AxisSide) -> &'static str {
    let [main, second] = ids;
    match side {
        AxisSide::Main => main,
        AxisSide::Second => second,
    }
}

/// Whether the 3D form of `kind` lays its series out in rows.
const fn rows_have_axis(kind: ChartKind) -> bool {
    matches!(kind, ChartKind::Lines | ChartKind::Area)
}

/// The gap in hundredths of a bar, the inverse of the reader's.
fn gap(out: &mut Part, chart: &FileChart, series: usize) {
    let share = f64::from(chart.look.gap.get());
    let bars = abreast(chart.look.drawn_stacking(), series);
    let wide = 100.0 * bars * share / (100.0 - share);
    out.val("c:gapWidth", &format!("{:.0}", wide.min(500.0)));
}

fn labels(out: &mut Part, labels: ValueLabels) {
    out.open("c:dLbls");
    out.flag("c:showLegendKey", false);
    out.flag("c:showVal", labels == ValueLabels::Value);
    out.flag("c:showCatName", false);
    out.flag("c:showSerName", false);
    out.flag("c:showPercent", labels == ValueLabels::Percentage);
    out.flag("c:showBubbleSize", false);
    out.close("c:dLbls");
}

fn write_series(
    out: &mut Part,
    chart: &FileChart,
    kind: GroupKind,
    at: usize,
    series: &FileSeries,
) {
    let place = at.to_string();
    out.open("c:ser");
    out.val("c:idx", &place);
    out.val("c:order", &place);
    if !series.name.is_empty() {
        out.open("c:tx");
        write_name(out, &series.name);
        out.close("c:tx");
    }
    let is_scatter = kind == GroupKind::Scatter;
    write_look(out, kind, at, series);
    if matches!(kind, GroupKind::Columns | GroupKind::Bars) {
        out.flag("c:invertIfNegative", false);
    }
    if kind == GroupKind::Lines && series.look.markers == MarkerDots::Hidden {
        out.open("c:marker");
        out.val("c:symbol", "none");
        out.close("c:marker");
    }
    let formats = &chart.formats;
    if !series.across.is_empty() {
        let tag = if is_scatter { "c:xVal" } else { "c:cat" };
        out.open(tag);
        write_cells(out, &series.across, formats.across.as_ref());
        out.close(tag);
    }
    let tag = if is_scatter { "c:yVal" } else { "c:val" };
    let format = match series.look.side {
        AxisSide::Main => formats.main.as_ref(),
        AxisSide::Second => formats.second.as_ref(),
    };
    out.open(tag);
    write_numbers(out, &series.values, format);
    out.close(tag);
    match kind {
        GroupKind::Lines => out.flag("c:smooth", series.look.smoothing == Smoothing::Smooth),
        GroupKind::Scatter => out.flag("c:smooth", false),
        _ => {}
    }
    out.close("c:ser");
}

/// The colour of a series. One the user did not set is the colour the theme
/// of the file gives its place, so it changes with that theme.
fn write_look(out: &mut Part, kind: GroupKind, at: usize, series: &FileSeries) {
    let fill = |out: &mut Part| {
        out.open("a:solidFill");
        match series.look.colour {
            Some(colour) => {
                let [r, g, b] = colour.channels();
                out.val("a:srgbClr", &format!("{r:02X}{g:02X}{b:02X}"));
            }
            None => out.val("a:schemeClr", &format!("accent{}", at % 6 + 1)),
        }
        out.close("a:solidFill");
    };
    match kind {
        // Each slice has its own colour, which the format gives by itself.
        GroupKind::Pie | GroupKind::Doughnut => {}
        GroupKind::Columns | GroupKind::Bars | GroupKind::Area => {
            out.open("c:spPr");
            fill(out);
            out.close("c:spPr");
        }
        GroupKind::Lines => {
            out.open("c:spPr");
            // Two pixels, in the unit of the format.
            out.xml.open("a:ln", &[("w", "19050"), ("cap", "rnd")]);
            fill(out);
            out.xml.empty("a:round", &[]);
            out.close("a:ln");
            out.close("c:spPr");
        }
        GroupKind::Scatter => {
            out.open("c:spPr");
            out.open("a:ln");
            out.xml.empty("a:noFill", &[]);
            out.close("a:ln");
            out.close("c:spPr");
            out.open("c:marker");
            out.val("c:symbol", "circle");
            out.val("c:size", "6");
            out.open("c:spPr");
            fill(out);
            out.close("c:spPr");
            out.close("c:marker");
        }
    }
}

fn write_name(out: &mut Part, name: &FileCells) {
    if name.range.is_some() {
        write_cells(out, name, None);
        return;
    }
    match name.cells.first() {
        Some(FileCell::Text(text)) => out.text("c:v", text.as_str()),
        Some(FileCell::Number(figure)) => out.text("c:v", &figure.get().to_string()),
        Some(FileCell::Empty) | None => out.text("c:v", ""),
    }
}

/// Cells that may hold a text: a name or the labels.
fn write_cells(out: &mut Part, cells: &FileCells, format: Option<&Validated<FormatCode>>) {
    if !cells
        .cells
        .iter()
        .any(|cell| matches!(cell, FileCell::Text(_)))
    {
        write_numbers(out, cells, format);
        return;
    }
    let tags = ["c:strRef", "c:strCache", "c:strLit"];
    write_source(out, cells, tags, |out| {
        points(out, cells, |cell| match cell {
            FileCell::Text(text) => Some(text.as_str().to_owned()),
            FileCell::Number(figure) => Some(figure.get().to_string()),
            FileCell::Empty => None,
        });
    });
}

fn write_numbers(out: &mut Part, cells: &FileCells, format: Option<&Validated<FormatCode>>) {
    let tags = ["c:numRef", "c:numCache", "c:numLit"];
    write_source(out, cells, tags, |out| {
        out.text(
            "c:formatCode",
            format.map_or("General", |code| code.as_str()),
        );
        // A text among the numbers is a missing point (`CHART-014`).
        points(out, cells, |cell| match cell {
            FileCell::Number(figure) => Some(figure.get().to_string()),
            FileCell::Text(_) | FileCell::Empty => None,
        });
    });
}

/// The cells as a citation and its cache, or as literals with no citation.
fn write_source(
    out: &mut Part,
    cells: &FileCells,
    [cited, cache, literal]: [&str; 3],
    values: impl FnOnce(&mut Part),
) {
    if let Some(range) = &cells.range {
        out.open(cited);
        out.text("c:f", range.as_str());
        out.open(cache);
        values(out);
        out.close(cache);
        out.close(cited);
    } else {
        out.open(literal);
        values(out);
        out.close(literal);
    }
}

fn points(out: &mut Part, cells: &FileCells, text: impl Fn(&FileCell) -> Option<String>) {
    out.val("c:ptCount", &cells.cells.len().to_string());
    for (at, cell) in cells.cells.iter().enumerate() {
        if let Some(text) = text(cell) {
            out.xml.open("c:pt", &[("idx", &at.to_string())]);
            out.text("c:v", &text);
            out.close("c:pt");
        }
    }
}

/// The two axes of `side`: the labels, then the values.
fn write_axes(out: &mut Part, chart: &FileChart, side: AxisSide) {
    let is_second = side == AxisSide::Second;
    let is_scatter = chart.look.kind == ChartKind::Scatter;
    let is_bars = chart.look.kind == ChartKind::Bars;
    let (across, values) = (at_side(ACROSS, side), at_side(VALUES, side));
    let tag = match chart.across {
        _ if is_scatter => "c:valAx",
        FileAcross::Dates => "c:dateAx",
        FileAcross::Labels | FileAcross::Numbers => "c:catAx",
    };
    out.open(tag);
    out.val("c:axId", across);
    // Excel draws the first label of its bars at the foot of the axis. For a
    // chart that starts at the top, the axis of the file runs backwards.
    let from_top = is_bars && chart.look.order == BarOrder::FromTop;
    scaling(out, &chart.look.across, from_top, is_scatter);
    out.flag("c:delete", is_second);
    out.val("c:axPos", if is_bars { "l" } else { "b" });
    let shows_grid = is_scatter && chart.look.across.grid == GridLines::Shown;
    head(
        out,
        &chart.look.across,
        shows_grid,
        chart.formats.across.as_ref(),
        "General",
    );
    // Under the plot, even where a bar goes below zero.
    out.val("c:tickLblPos", "low");
    out.val("c:crossAx", values);
    out.val("c:crosses", "autoZero");
    if is_scatter {
        out.val("c:crossBetween", "midCat");
        out.number("c:majorUnit", chart.look.across.step.map(|step| step.get()));
    } else {
        out.flag("c:auto", chart.across == FileAcross::Dates);
        out.val("c:lblOffset", "100");
    }
    out.close(tag);

    let look = chart.look.axis(side);
    let format = if is_second {
        &chart.formats.second
    } else {
        &chart.formats.main
    };
    out.open("c:valAx");
    out.val("c:axId", values);
    scaling(out, look, false, true);
    out.flag("c:delete", false);
    out.val(
        "c:axPos",
        match (is_bars, is_second) {
            (true, _) => "b",
            (false, true) => "r",
            (false, false) => "l",
        },
    );
    head(
        out,
        look,
        !is_second && look.grid == GridLines::Shown,
        format.as_ref(),
        // An axis that counts shares reads in percent (`CHART-050`).
        if chart.look.drawn_stacking() == Stacking::Full {
            "0%"
        } else {
            "General"
        },
    );
    out.val("c:tickLblPos", "nextTo");
    out.val("c:crossAx", across);
    // The axis of the bars stands where the last label ends: the foot of a
    // chart that runs from its top.
    let crosses = if is_second || from_top {
        "max"
    } else {
        "autoZero"
    };
    out.val("c:crosses", crosses);
    out.val(
        "c:crossBetween",
        if is_scatter { "midCat" } else { "between" },
    );
    out.number("c:majorUnit", look.step.map(|step| step.get()));
    out.close("c:valAx");
}

fn scaling(out: &mut Part, look: &AxisLook, is_backwards: bool, has_bounds: bool) {
    out.open("c:scaling");
    out.val(
        "c:orientation",
        if is_backwards { "maxMin" } else { "minMax" },
    );
    if has_bounds {
        out.number("c:max", look.highest.map(|bound| bound.get()));
        out.number("c:min", look.lowest.map(|bound| bound.get()));
    }
    out.close("c:scaling");
}

/// The grid, the title and the format of one axis.
fn head(
    out: &mut Part,
    look: &AxisLook,
    shows_grid: bool,
    format: Option<&Validated<FormatCode>>,
    automatic: &'static str,
) {
    if shows_grid {
        out.xml.empty("c:majorGridlines", &[]);
    }
    if let Some(words) = &look.title {
        title(out, words);
    }
    let (code, linked) = format
        .as_ref()
        .map_or((automatic, "1"), |code| (code.as_str(), "0"));
    out.xml.empty(
        "c:numFmt",
        &[("formatCode", code), ("sourceLinked", linked)],
    );
    out.val("c:majorTickMark", "none");
    out.val("c:minorTickMark", "none");
}

/// The rows of a 3D chart of lines or of areas, which the format requires.
fn write_rows_axis(out: &mut Part) {
    out.open("c:serAx");
    out.val("c:axId", ROWS);
    scaling(out, &AxisLook::default(), false, false);
    out.flag("c:delete", true);
    out.val("c:axPos", "b");
    out.val("c:crossAx", at_side(ACROSS, AxisSide::Main));
    out.close("c:serAx");
}
