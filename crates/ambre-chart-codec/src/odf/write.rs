//! A chart document, written from the model.

use ambre_chart::{
    AxisLook, AxisSide, ChartKind, ChartLoss, FileAcross, FileCell, FileCells, FileChart,
    FileSeries, GridLines, LegendPlace, SeriesShape, SolidBar,
};
use ambre_core::{Doc, Payload, Px, Size};
use ambre_opc::{PartBytes, XmlWriter};

use super::table::{LOCAL, letters_of};
use super::write_styles::{drawn_solid, write_styles};
use crate::kinds::GroupKind;
use crate::losses::Losses;

const SPACES: [(&str, &str); 12] = [
    (
        "xmlns:office",
        "urn:oasis:names:tc:opendocument:xmlns:office:1.0",
    ),
    (
        "xmlns:style",
        "urn:oasis:names:tc:opendocument:xmlns:style:1.0",
    ),
    (
        "xmlns:text",
        "urn:oasis:names:tc:opendocument:xmlns:text:1.0",
    ),
    (
        "xmlns:table",
        "urn:oasis:names:tc:opendocument:xmlns:table:1.0",
    ),
    (
        "xmlns:draw",
        "urn:oasis:names:tc:opendocument:xmlns:drawing:1.0",
    ),
    (
        "xmlns:svg",
        "urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0",
    ),
    (
        "xmlns:number",
        "urn:oasis:names:tc:opendocument:xmlns:datastyle:1.0",
    ),
    (
        "xmlns:chart",
        "urn:oasis:names:tc:opendocument:xmlns:chart:1.0",
    ),
    ("xmlns:chartooo", "http://openoffice.org/2010/chart"),
    (
        "xmlns:loext",
        "urn:org:documentfoundation:names:experimental:office:xmlns:loext:1.0",
    ),
    ("xmlns:xlink", "http://www.w3.org/1999/xlink"),
    ("office:version", "1.3"),
];

const PIXELS_PER_CM: f32 = 96.0 / 2.54;

/// A written document, and what the format has no word for.
#[derive(Debug)]
pub struct Written {
    pub part: Payload<PartBytes>,
    pub losses: Vec<ChartLoss>,
}

/// The document around the chart holds its cells. Without this link,
/// LibreOffice takes the values of the chart itself and forgets the ranges.
const OF_THE_SHEET: [(&str, &str); 2] = [("xlink:href", ".."), ("xlink:type", "simple")];

/// Whether every value of `chart` comes from cells it cites.
fn follows_cells(chart: &FileChart) -> bool {
    let values = chart.series.iter().map(|series| &series.values);
    let across = chart.series.iter().map(|series| &series.across);
    let held = values.chain(across).filter(|cells| !cells.is_empty());
    let mut followed = held.peekable();
    followed.peek().is_some() && followed.all(|cells| cells.range.is_some())
}

/// The document of `chart`, drawn at `size`.
#[must_use]
pub fn write(chart: &FileChart, size: Size<Px<Doc>>) -> Written {
    let mut out = XmlWriter::new();
    out.open("office:document-content", &SPACES);
    write_styles(&mut out, chart);
    out.open("office:body", &[]);
    out.open("office:chart", &[]);
    let class = class_name(class_of(chart, chart.series.len()));
    let cm = |length: Px<Doc>| format!("{:.3}cm", length.get() / PIXELS_PER_CM);
    let (width, height) = (cm(size.width), cm(size.height));
    let mut attributes = vec![
        ("svg:width", width.as_str()),
        ("svg:height", height.as_str()),
        ("chart:class", class),
        ("chart:style-name", "chart"),
    ];
    if follows_cells(chart) {
        attributes.extend(OF_THE_SHEET);
    }
    out.open("chart:chart", &attributes);
    if let Some(title) = &chart.look.title {
        words(&mut out, title.as_str());
    }
    let place = match chart.look.legend {
        LegendPlace::Hidden => None,
        LegendPlace::Below => Some("bottom"),
        LegendPlace::Right => Some("end"),
    };
    if let Some(place) = place {
        out.empty("chart:legend", &[("chart:legend-position", place)]);
    }
    let columns = columns_of(chart);
    plot(&mut out, chart, &columns);
    table(&mut out, &columns);
    for tag in [
        "chart:chart",
        "office:chart",
        "office:body",
        "office:document-content",
    ] {
        out.close(tag);
    }
    Written {
        part: out.finish(),
        losses: losses_of(chart),
    }
}

fn losses_of(chart: &FileChart) -> Vec<ChartLoss> {
    let mut losses = Losses::default();
    let formats = &chart.formats;
    let of_axes = [&formats.across, &formats.main, &formats.second];
    if of_axes.iter().any(|format| format.is_some()) {
        losses.meet(ChartLoss::AxisFormat);
    }
    if let Some(solid) = drawn_solid(chart) {
        let has_view = solid.tilt.is_some() || solid.turn.is_some() || solid.perspective.is_some();
        let is_cut = matches!(solid.bars, SolidBar::ConeToMax | SolidBar::PyramidToMax);
        if has_view || is_cut {
            losses.meet(ChartLoss::SolidView);
        }
    }
    losses.met
}

/// The kind the series at `at` draws with. One past the last answers the kind
/// of the whole chart.
pub(super) fn class_of(chart: &FileChart, at: usize) -> GroupKind {
    match chart.look.kind {
        ChartKind::Columns => GroupKind::Columns,
        ChartKind::Bars => GroupKind::Bars,
        ChartKind::Lines => GroupKind::Lines,
        ChartKind::Area => GroupKind::Area,
        ChartKind::Pie => GroupKind::Pie,
        ChartKind::Doughnut => GroupKind::Doughnut,
        ChartKind::Scatter => GroupKind::Scatter,
        ChartKind::Combined if at >= chart.series.len() => GroupKind::Columns,
        ChartKind::Combined => {
            let looks: Vec<_> = chart.series.iter().map(|series| series.look).collect();
            match ambre_chart::shape_of(&looks, ambre_core::index::Pos::from_usize(at)) {
                SeriesShape::Columns => GroupKind::Columns,
                SeriesShape::Line => GroupKind::Lines,
                SeriesShape::Area => GroupKind::Area,
            }
        }
    }
}

/// The class of a series. LibreOffice draws an empty ring unless its series
/// name the class of a pie.
const fn series_class(kind: GroupKind) -> &'static str {
    match kind {
        GroupKind::Doughnut => class_name(GroupKind::Pie),
        kind => class_name(kind),
    }
}

/// `text` as a formula spells one.
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\"\""))
}

/// The name of `series` when it comes from no cell.
fn own_name(series: &FileSeries) -> Option<String> {
    let name = &series.name;
    if name.range.is_some() {
        return None;
    }
    match name.cells.first() {
        Some(FileCell::Text(text)) => Some(quoted(text.as_str())),
        _ => None,
    }
}

const fn class_name(kind: GroupKind) -> &'static str {
    match kind {
        GroupKind::Columns | GroupKind::Bars => "chart:bar",
        GroupKind::Lines => "chart:line",
        GroupKind::Area => "chart:area",
        GroupKind::Pie => "chart:circle",
        GroupKind::Doughnut => "chart:ring",
        GroupKind::Scatter => "chart:scatter",
    }
}

/// The slices of a pie, each of which names its colour.
pub(super) fn slices(chart: &FileChart) -> usize {
    match chart.series.first() {
        Some(series) if chart.look.kind.is_round() => series.values.cells.len(),
        _ => 0,
    }
}

/// One column of the chart's own table.
struct Column<'c> {
    head: Option<&'c FileCells>,
    cells: &'c FileCells,
    role: Role,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Labels,
    /// The X of the series at this place, and of those after it that have no
    /// column of their own.
    Domain(usize),
    Values(usize),
}

/// The columns the reader counts on: the labels, then the X and the values
/// of each series.
fn columns_of(chart: &FileChart) -> Vec<Column<'_>> {
    const NONE: &FileCells = &FileCells {
        range: None,
        cells: Vec::new(),
    };
    let is_scatter = chart.look.kind == ChartKind::Scatter;
    let first = chart.series.first().map_or(NONE, |series| &series.across);
    let mut columns = vec![Column {
        head: None,
        cells: if is_scatter { NONE } else { first },
        role: Role::Labels,
    }];
    let mut shared: Option<&FileCells> = None;
    for (at, series) in chart.series.iter().enumerate() {
        if is_scatter && shared != Some(&series.across) {
            shared = Some(&series.across);
            columns.push(Column {
                head: None,
                cells: &series.across,
                role: Role::Domain(at),
            });
        }
        columns.push(Column {
            head: Some(&series.name),
            cells: &series.values,
            role: Role::Values(at),
        });
    }
    columns
}

/// The address of the values of the column at `at`: that of the sheet, or
/// that of the chart's own table in a deck.
fn cited(column: &Column<'_>, at: usize) -> String {
    match &column.cells.range {
        Some(range) => range.as_str().to_owned(),
        None => {
            let letters = letters_of(at);
            let last = column.cells.cells.len() + 1;
            format!("{LOCAL}.${letters}$2:.${letters}${last}")
        }
    }
}

fn plot(out: &mut XmlWriter, chart: &FileChart, columns: &[Column<'_>]) {
    out.open(
        "chart:plot-area",
        &[
            ("chart:style-name", "plot"),
            ("chart:data-source-has-labels", "both"),
        ],
    );
    let look = &chart.look;
    let labels = columns.first().filter(|column| !column.cells.is_empty());
    axis(out, "across", chart, &look.across, labels);
    axis(out, "main", chart, look.axis(AxisSide::Main), None);
    let has_second = look.kind == ChartKind::Combined
        && chart
            .series
            .iter()
            .any(|series| series.look.side == AxisSide::Second);
    if has_second {
        axis(out, "second", chart, look.axis(AxisSide::Second), None);
    }
    for (at, series) in chart.series.iter().enumerate() {
        let place = |role| columns.iter().position(|column| column.role == role);
        let of = |role| {
            let at = place(role)?;
            Some((columns.get(at)?, at))
        };
        let Some((column, place)) = of(Role::Values(at)) else {
            continue;
        };
        let values = cited(column, place);
        let name = match &series.name.range {
            Some(range) => range.as_str().to_owned(),
            None => format!("{LOCAL}.${}$1", letters_of(place)),
        };
        let style = format!("series{at}");
        let mut attributes = vec![
            ("chart:style-name", style.as_str()),
            ("chart:values-cell-range-address", values.as_str()),
            ("chart:class", series_class(class_of(chart, at))),
        ];
        let own_name = own_name(series);
        match &own_name {
            Some(own) if follows_cells(chart) => {
                attributes.push(("loext:label-string", own));
            }
            _ if series.name.is_empty() => {}
            _ => attributes.push(("chart:label-cell-address", &name)),
        }
        if has_second {
            attributes.push((
                "chart:attached-axis",
                match series.look.side {
                    AxisSide::Main => "primary-y",
                    AxisSide::Second => "secondary-y",
                },
            ));
        }
        out.open("chart:series", &attributes);
        if let Some((column, place)) = of(Role::Domain(at)) {
            let cited = cited(column, place);
            out.empty(
                "chart:domain",
                &[("table:cell-range-address", cited.as_str())],
            );
        }
        for slice in 0..slices(chart) {
            let style = format!("slice{slice}");
            out.empty("chart:data-point", &[("chart:style-name", &style)]);
        }
        out.close("chart:series");
    }
    // A plot with no wall has a grey one in LibreOffice.
    out.empty("chart:wall", &[("chart:style-name", "wall")]);
    out.close("chart:plot-area");
}

fn axis(
    out: &mut XmlWriter,
    style: &str,
    chart: &FileChart,
    look: &AxisLook,
    labels: Option<&Column<'_>>,
) {
    let (dimension, name) = match style {
        "across" => ("x", "primary-x"),
        "main" => ("y", "primary-y"),
        _ => ("y", "secondary-y"),
    };
    let mut attributes = vec![
        ("chart:dimension", dimension),
        ("chart:name", name),
        ("chart:style-name", style),
    ];
    if style == "across" && chart.look.kind != ChartKind::Scatter {
        let kind = match chart.across {
            FileAcross::Dates => "date",
            FileAcross::Labels | FileAcross::Numbers => "text",
        };
        attributes.push(("chartooo:axis-type", kind));
    }
    out.open("chart:axis", &attributes);
    if let Some(title) = &look.title {
        words(out, title.as_str());
    }
    if let Some(labels) = labels {
        let cited = cited(labels, 0);
        out.empty(
            "chart:categories",
            &[("table:cell-range-address", cited.as_str())],
        );
    }
    if look.grid == GridLines::Shown && !chart.look.kind.is_round() {
        out.empty(
            "chart:grid",
            &[("chart:class", "major"), ("chart:style-name", "grid")],
        );
    }
    out.close("chart:axis");
}

/// The title of the chart or of an axis.
fn words(out: &mut XmlWriter, text: &str) {
    out.open("chart:title", &[("chart:style-name", "words")]);
    paragraph(out, text);
    out.close("chart:title");
}

fn paragraph(out: &mut XmlWriter, text: &str) {
    out.open("text:p", &[]);
    out.text(text);
    out.close("text:p");
}

/// The copy of the values, by row. The first row holds the names, and the
/// first value of each column notes the range the column stands for.
fn table(out: &mut XmlWriter, columns: &[Column<'_>]) {
    out.open("table:table", &[("table:name", LOCAL)]);
    out.open("table:table-header-columns", &[]);
    out.empty("table:table-column", &[]);
    out.close("table:table-header-columns");
    out.open("table:table-columns", &[]);
    let count = columns.len().saturating_sub(1).max(1).to_string();
    out.empty(
        "table:table-column",
        &[("table:number-columns-repeated", &count)],
    );
    out.close("table:table-columns");
    out.open("table:table-header-rows", &[]);
    out.open("table:table-row", &[]);
    for column in columns {
        let name = column.head;
        cell(
            out,
            name.and_then(|name| name.cells.first()),
            name.and_then(|name| name.range.as_ref())
                .map(|r| r.as_str()),
        );
    }
    out.close("table:table-row");
    out.close("table:table-header-rows");
    out.open("table:table-rows", &[]);
    let rows = columns.iter().map(|column| column.cells.cells.len()).max();
    for row in 0..rows.unwrap_or_default() {
        out.open("table:table-row", &[]);
        for column in columns {
            let range = column.cells.range.as_ref().filter(|_| row == 0);
            cell(out, column.cells.cells.get(row), range.map(|r| r.as_str()));
        }
        out.close("table:table-row");
    }
    out.close("table:table-rows");
    out.close("table:table");
}

fn cell(out: &mut XmlWriter, value: Option<&FileCell>, range: Option<&str>) {
    let number;
    let (attributes, text): (Vec<(&str, &str)>, &str) = match value {
        None | Some(FileCell::Empty) => (Vec::new(), ""),
        Some(FileCell::Text(text)) => (vec![("office:value-type", "string")], text.as_str()),
        Some(FileCell::Number(value)) => {
            number = value.get().to_string();
            let words = vec![
                ("office:value-type", "float"),
                ("office:value", number.as_str()),
            ];
            (words, number.as_str())
        }
    };
    out.open("table:table-cell", &attributes);
    paragraph(out, text);
    if let Some(range) = range {
        out.open("draw:g", &[]);
        out.open("svg:desc", &[]);
        out.text(range);
        out.close("svg:desc");
        out.close("draw:g");
    }
    out.close("table:table-cell");
}
