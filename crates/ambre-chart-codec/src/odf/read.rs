//! A chart document, read into the model.

use ambre_chart::{
    AxisLook, AxisSide, BarOrder, ChartKind, ChartLook, ChartLoss, ChartText, EmptyCells,
    FileAcross, FileCell, FileCells, FileChart, FileSeries, ForeignKind, GridLines, LegendPlace,
    MarkerDots, SeriesLook, Smoothing, Solid, SolidAngles, SolidBar, Stacking, ValueLabels,
};
use ambre_core::{Payload, Rgb, Validated};
use ambre_opc::PartBytes;
use ambre_opc::dom::{self, Element, Ns, XmlError};

use super::styles::{Style, Styles};
use super::table::{LocalTable, paragraphs};
use crate::kinds::{GroupKind, abreast, gap_of, join};
use crate::losses::Losses;
use crate::reading::Reading;
use crate::theme::slot_colour;

/// The colours LibreOffice gives the series of a chart when the user chooses
/// none, in their order.
const LIBREOFFICE: [Rgb; 12] = [
    Rgb::from_bits(0x00_45_86),
    Rgb::from_bits(0xff_42_0e),
    Rgb::from_bits(0xff_d3_20),
    Rgb::from_bits(0x57_9d_1c),
    Rgb::from_bits(0x7e_00_21),
    Rgb::from_bits(0x83_ca_ff),
    Rgb::from_bits(0x31_40_04),
    Rgb::from_bits(0xae_cf_00),
    Rgb::from_bits(0x4b_1f_6f),
    Rgb::from_bits(0xff_95_0e),
    Rgb::from_bits(0xc5_00_0b),
    Rgb::from_bits(0x00_84_d1),
];

/// The chart of the document `part`.
///
/// # Errors
///
/// [`XmlError`] for a part that is no XML, or past the bounds of a tree. A
/// document with no chart answers [`XmlError::Malformed`].
pub fn read(part: &Payload<PartBytes>) -> Result<Reading, XmlError> {
    let root = dom::parse(part)?;
    let chart = root
        .path(Ns::Office, &["body", "chart"])
        .and_then(|body| body.child(Ns::Chart, "chart"))
        .ok_or(XmlError::Malformed)?;
    let plot = chart
        .child(Ns::Chart, "plot-area")
        .ok_or(XmlError::Malformed)?;
    let styles = Styles::of(&root);
    let mut losses = Losses::default();
    let of_plot = styles.named(plot);
    let drawn = match drawn_series(chart, plot, of_plot) {
        Ok(drawn) => drawn,
        Err(foreign) => return Ok(Reading::Foreign(foreign)),
    };
    let stacking = if of_plot.is_set("percentage") {
        Stacking::Full
    } else if of_plot.is_set("stacked") {
        Stacking::Stacked
    } else {
        Stacking::Apart
    };
    let mut groups: Vec<(GroupKind, AxisSide)> = Vec::new();
    for one in &drawn {
        if !groups.contains(&(one.kind, one.side)) {
            groups.push((one.kind, one.side));
        }
    }
    // Lines and areas of a combined chart stand apart in LibreOffice too.
    let stacked = |kind| match kind {
        GroupKind::Lines if groups.len() > 1 => Stacking::Apart,
        _ => stacking,
    };
    let kinds: Vec<_> = groups
        .iter()
        .map(|(kind, _)| (*kind, stacked(*kind)))
        .collect();
    let (kind, joined) = match (kinds.is_empty(), join(&kinds, &mut losses)) {
        (_, Some(joined)) => joined,
        (true, None) => (chart_kind(chart, of_plot), stacking),
        (false, None) => return Ok(Reading::Foreign(ForeignKind::Mixed)),
    };
    let reader = Reader {
        styles: &styles,
        plot: of_plot,
        kind,
        stacking: joined,
    };
    let table = LocalTable::of(chart, &mut losses);
    let across = reader.axis(plot, "primary-x", &mut losses);
    let main = reader.axis(plot, "primary-y", &mut losses);
    let second = reader.axis(plot, "secondary-y", &mut losses);
    let series = reader.series(plot, &drawn, &table, &mut losses);
    if kind == ChartKind::Doughnut && series.len() > 1 {
        losses.meet(ChartLoss::OuterRings);
    }
    if chart.elements().any(|e| e.name() == "data-table") {
        losses.meet(ChartLoss::DataTable);
    }
    let title = chart.child(Ns::Chart, "title").map(paragraphs);
    let look = ChartLook {
        kind,
        stacking: joined,
        title: title.and_then(words),
        legend: legend_of(chart, &mut losses),
        labels: reader.labels(&drawn, &mut losses),
        empty: match of_plot.word("treat-empty-cells") {
            Some("use-zero") => EmptyCells::Zero,
            Some("ignore") => EmptyCells::Joined,
            _ => EmptyCells::Gap,
        },
        gap: reader.gap(plot, &drawn),
        order: if across.is_reversed {
            BarOrder::FromTop
        } else {
            BarOrder::FromFoot
        },
        across: across.look,
        main: main.look,
        second: second.look,
    };
    let look = ChartLook {
        order: if kind == ChartKind::Bars {
            look.order
        } else {
            BarOrder::default()
        },
        ..look
    };
    let chart = FileChart {
        look,
        across: match kind {
            ChartKind::Scatter => FileAcross::Numbers,
            _ if across.counts_days => FileAcross::Dates,
            _ => FileAcross::Labels,
        },
        formats: ambre_chart::AxisFormats::default(),
        solid: solid_of(of_plot, &reader, &drawn, &mut losses),
        series,
    };
    Ok(Reading::Chart {
        chart: Box::new(chart),
        losses: losses.met,
    })
}

/// One series of the plot, with the kind it draws with.
struct Drawn<'e> {
    element: &'e Element,
    kind: GroupKind,
    side: AxisSide,
}

/// The series of `plot`, or the kind among them that Ambre does not draw.
fn drawn_series<'e>(
    chart: &'e Element,
    plot: &'e Element,
    style: Style<'e>,
) -> Result<Vec<Drawn<'e>>, ForeignKind> {
    let whole = kind_of(chart, style)?;
    let is_round = matches!(whole, GroupKind::Pie | GroupKind::Doughnut);
    let series = plot.elements().filter(|e| e.is(Ns::Chart, "series"));
    series
        .map(|element| {
            // The series of a ring name the class of a pie.
            let kind = if is_round || element.attr_in(Ns::Chart, "class").is_none() {
                whole
            } else {
                kind_of(element, style)?
            };
            let side = match element.attr_in(Ns::Chart, "attached-axis") {
                Some("secondary-y") => AxisSide::Second,
                _ => AxisSide::Main,
            };
            Ok(Drawn {
                element,
                kind,
                side,
            })
        })
        .collect()
}

/// The kind the class of `element` names.
fn kind_of(element: &Element, plot: Style<'_>) -> Result<GroupKind, ForeignKind> {
    let class = element.attr_in(Ns::Chart, "class").unwrap_or_default();
    // The class carries the prefix the file binds to the namespace.
    Ok(match class.rsplit(':').next().unwrap_or_default() {
        "bar" if plot.is_set("vertical") => GroupKind::Bars,
        "bar" => GroupKind::Columns,
        "line" => GroupKind::Lines,
        "area" => GroupKind::Area,
        "circle" => GroupKind::Pie,
        "ring" => GroupKind::Doughnut,
        "scatter" => GroupKind::Scatter,
        "bubble" => return Err(ForeignKind::Bubble),
        "radar" | "filled-radar" => return Err(ForeignKind::Radar),
        "stock" => return Err(ForeignKind::Stock),
        "surface" => return Err(ForeignKind::Surface),
        _ => return Err(ForeignKind::Later),
    })
}

/// The kind of a chart that holds no series.
fn chart_kind(chart: &Element, plot: Style<'_>) -> ChartKind {
    kind_of(chart, plot)
        .ok()
        .and_then(|kind| join(&[(kind, Stacking::Apart)], &mut Losses::default()))
        .map(|(kind, _)| kind)
        .unwrap_or_default()
}

/// What a file sets on one axis.
#[derive(Default)]
struct OdfAxis {
    look: AxisLook,
    is_reversed: bool,
    counts_days: bool,
}

/// A read of one plot.
struct Reader<'e, 's> {
    styles: &'s Styles<'e>,
    plot: Style<'e>,
    kind: ChartKind,
    stacking: Stacking,
}

impl<'e> Reader<'e, '_> {
    fn axis(&self, plot: &'e Element, name: &str, losses: &mut Losses) -> OdfAxis {
        let axes = plot.elements().filter(|e| e.is(Ns::Chart, "axis"));
        let Some(axis) = axes
            .into_iter()
            .find(|axis| axis.attr_in(Ns::Chart, "name") == Some(name))
        else {
            return OdfAxis::default();
        };
        let style = self.styles.named(axis);
        let is_across = name == "primary-x";
        // A pie and a ring draw no axis, and LibreOffice writes them hidden.
        if self.kind.is_round() {
            return OdfAxis::default();
        }
        if style.word("visible") == Some("false") || style.word("display-label") == Some("false") {
            losses.meet(ChartLoss::HiddenAxis);
        }
        if style.is_set("logarithmic") {
            losses.meet(ChartLoss::LogScale);
        }
        let is_reversed = style.is_set("reverse-direction");
        if is_reversed && !(is_across && self.kind == ChartKind::Bars) {
            losses.meet(ChartLoss::ReversedAxis);
        }
        // A full stack counts in percent, as Ambre does.
        if style.has_own_format() && (is_across || self.stacking != Stacking::Full) {
            losses.meet(ChartLoss::AxisFormat);
        }
        let takes_step = !is_across || self.kind == ChartKind::Scatter;
        let mut grids = axis.elements().filter(|e| e.is(Ns::Chart, "grid"));
        let has_grid = grids.any(|grid| grid.attr_in(Ns::Chart, "class") != Some("minor"));
        OdfAxis {
            look: AxisLook {
                title: axis
                    .child(Ns::Chart, "title")
                    .map(paragraphs)
                    .and_then(words),
                lowest: style.number("minimum"),
                highest: style.number("maximum"),
                step: takes_step.then(|| style.number("interval-major")).flatten(),
                grid: if has_grid {
                    GridLines::Shown
                } else {
                    GridLines::Hidden
                },
            },
            is_reversed,
            // The type stands in a namespace of LibreOffice.
            counts_days: axis.attr_in(Ns::Other, "axis-type") == Some("date"),
        }
    }

    /// The share of a place left empty, which the axis of the values holds.
    fn gap(
        &self,
        plot: &'e Element,
        drawn: &[Drawn<'e>],
    ) -> ambre_core::Bounded<ambre_chart::BarGap> {
        let is_bars = |one: &&Drawn<'_>| matches!(one.kind, GroupKind::Columns | GroupKind::Bars);
        let bars = drawn.iter().filter(is_bars).count();
        if bars == 0 {
            return ambre_core::Bounded::default();
        }
        let axes = plot.elements().filter(|e| e.is(Ns::Chart, "axis"));
        let mut wide = axes.filter_map(|axis| self.styles.named(axis).word("gap-width"));
        let wide = wide.next().and_then(|wide| wide.parse().ok());
        gap_of(wide, abreast(self.stacking, bars))
    }

    fn series(
        &self,
        plot: &'e Element,
        drawn: &[Drawn<'e>],
        table: &LocalTable,
        losses: &mut Losses,
    ) -> Vec<FileSeries> {
        let categories = plot
            .elements()
            .filter(|e| e.is(Ns::Chart, "axis"))
            .find_map(|axis| axis.child(Ns::Chart, "categories"))
            .and_then(|of| of.attr_in(Ns::Table, "cell-range-address"));
        let labels = table.values(categories, 0);
        let mut shared = FileCells::default();
        // The labels hold the first column of the table.
        let mut column: usize = 1;
        let mut series = Vec::new();
        for (slot, one) in drawn.iter().enumerate() {
            let element = one.element;
            for (name, loss) in [
                ("regression-curve", ChartLoss::TrendLine),
                ("error-indicator", ChartLoss::ErrorBars),
            ] {
                if element.child(Ns::Chart, name).is_some() {
                    losses.meet(loss);
                }
            }
            let across = if one.kind == GroupKind::Scatter {
                let domain = element.child(Ns::Chart, "domain");
                if let Some(domain) = domain {
                    let cited = domain.attr_in(Ns::Table, "cell-range-address");
                    shared = table.values(cited, column);
                    column = column.saturating_add(1);
                }
                // A series with no X of its own takes those of the one before.
                shared.clone()
            } else {
                labels.clone()
            };
            let cited = |name| element.attr_in(Ns::Chart, name);
            let values = table.values(cited("values-cell-range-address"), column);
            let mut name = table.name(cited("label-cell-address"), column);
            if name.is_empty()
                && let Some(literal) = element.attr_in(Ns::Other, "label-string")
            {
                let literal = Validated::new(unquoted(literal));
                name.cells.push(FileCell::Text(literal));
            }
            column = column.saturating_add(1);
            series.push(FileSeries {
                name,
                across,
                values,
                look: self.look(one, slot, losses),
            });
        }
        series
    }

    fn look(&self, one: &Drawn<'e>, slot: usize, losses: &mut Losses) -> SeriesLook {
        let style = self.styles.named(one.element);
        let is_scatter = one.kind == GroupKind::Scatter;
        let is_line = one.kind == GroupKind::Lines;
        if is_scatter
            && style.drawn("stroke") != Some("none")
            && self.plot.word("lines") != Some("false")
        {
            losses.meet(ChartLoss::ScatterLines);
        }
        if !matches!(style.drawn("fill"), None | Some("solid" | "none")) {
            losses.meet(ChartLoss::SeriesFill);
        }
        self.meet_points(one, losses);
        let colour = if is_line || is_scatter {
            style.stroke().or_else(|| style.fill())
        } else {
            style.fill()
        };
        let is_round = self.kind.is_round();
        let symbol = style.word("symbol-type");
        let symbol = symbol.or_else(|| self.plot.word("symbol-type"));
        let curve = style.word("interpolation");
        let curve = curve.or_else(|| self.plot.word("interpolation"));
        let is_combined = self.kind == ChartKind::Combined;
        SeriesLook {
            colour: colour.filter(|colour| !is_round && !is_own(*colour, slot)),
            shape: is_combined.then(|| one.kind.shape()),
            side: if is_combined {
                one.side
            } else {
                AxisSide::Main
            },
            markers: if is_line && matches!(symbol, None | Some("none")) {
                MarkerDots::Hidden
            } else {
                MarkerDots::Shown
            },
            smoothing: if is_line && matches!(curve, Some("cubic-spline" | "b-spline")) {
                Smoothing::Smooth
            } else {
                Smoothing::Straight
            },
        }
    }

    /// Name a colour that one point has apart from the others. A pie writes
    /// one per slice, most often those of the program.
    fn meet_points(&self, one: &Drawn<'e>, losses: &mut Losses) {
        let of_series = self.styles.named(one.element).fill();
        let mut at: usize = 0;
        for point in one.element.elements() {
            if !point.is(Ns::Chart, "data-point") {
                continue;
            }
            if let Some(colour) = self.styles.named(point).fill()
                && !(self.kind.is_round() && is_own(colour, at))
                && (self.kind.is_round() || Some(colour) != of_series)
            {
                losses.meet(ChartLoss::PointColour);
            }
            let repeats = point.attr_in(Ns::Chart, "repeated");
            let repeats = repeats.and_then(|count| count.parse().ok()).unwrap_or(1);
            at = at.saturating_add(repeats);
        }
    }

    /// The labels of the marks: those of the first series that shows some.
    fn labels(&self, drawn: &[Drawn<'e>], losses: &mut Losses) -> Option<ValueLabels> {
        let mut met = Vec::new();
        for one in drawn {
            let style = self.styles.named(one.element);
            let of = |name| style.word(name).or_else(|| self.plot.word(name));
            let names = ["data-label-text", "data-label-series"];
            if names.iter().any(|name| of(name) == Some("true")) {
                losses.meet(ChartLoss::PartLabels);
            }
            met.push(match of("data-label-number") {
                Some("value") => ValueLabels::Value,
                Some("percentage") => ValueLabels::Percentage,
                Some("value-and-percentage") => {
                    losses.meet(ChartLoss::PartLabels);
                    ValueLabels::Value
                }
                _ => ValueLabels::Hidden,
            });
        }
        let shown = met.iter().find(|labels| **labels != ValueLabels::Hidden);
        let labels = shown.copied().unwrap_or(ValueLabels::Hidden);
        if met.iter().any(|other| *other != labels) {
            losses.meet(ChartLoss::PartLabels);
        }
        let default = ChartLook {
            kind: self.kind,
            ..ChartLook::default()
        }
        .drawn_labels();
        (labels != default).then_some(labels)
    }
}

/// Whether `colour` is the one a program gives the place `at` unasked, Ambre
/// or LibreOffice. Such a series follows the colours of Ambre.
fn is_own(colour: Rgb, at: usize) -> bool {
    colour == slot_colour(at)
        || LIBREOFFICE.iter().cycle().nth(at % LIBREOFFICE.len()) == Some(&colour)
}

/// The text a formula spells as `quoted`.
fn unquoted(quoted: &str) -> String {
    let inner = quoted
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'));
    inner.map_or_else(|| quoted.to_owned(), |inner| inner.replace("\"\"", "\""))
}

/// `text` as a title, unless it is blank.
fn words(text: String) -> Option<Validated<ChartText>> {
    let text = text.trim();
    (!text.is_empty()).then(|| Validated::new(text))
}

fn legend_of(chart: &Element, losses: &mut Losses) -> LegendPlace {
    let Some(legend) = chart.child(Ns::Chart, "legend") else {
        return LegendPlace::Hidden;
    };
    match legend.attr_in(Ns::Chart, "legend-position") {
        Some("bottom") => LegendPlace::Below,
        Some("end") | None => LegendPlace::Right,
        Some("top") => {
            losses.meet(ChartLoss::LegendPlace);
            LegendPlace::Below
        }
        Some(_) => {
            losses.meet(ChartLoss::LegendPlace);
            LegendPlace::Right
        }
    }
}

/// The 3D settings of the plot. The model holds no matrix, so the angles of
/// the view go.
fn solid_of(
    plot: Style<'_>,
    reader: &Reader<'_, '_>,
    drawn: &[Drawn<'_>],
    losses: &mut Losses,
) -> Option<Solid> {
    if !plot.is_set("three-dimensional") {
        return None;
    }
    losses.meet(ChartLoss::SolidView);
    let of_series = drawn
        .iter()
        .find_map(|one| reader.styles.named(one.element).word("solid-type"));
    Some(Solid {
        bars: match of_series.or_else(|| plot.word("solid-type")) {
            Some("cylinder") => SolidBar::Cylinder,
            Some("cone") => SolidBar::Cone,
            Some("pyramid") => SolidBar::Pyramid,
            _ => SolidBar::Box,
        },
        angles: match plot.word("right-angled-axes") {
            Some("true") => SolidAngles::Right,
            Some(_) => SolidAngles::Free,
            None => SolidAngles::Unsaid,
        },
        ..Solid::default()
    })
}
