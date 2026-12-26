//! One series: its cells, its colour and its marks.

use ambre_chart::{ChartLoss, FileCell, FileCells, FileSeries, MarkerDots, SeriesLook, Smoothing};
use ambre_core::{Bounded, Rgb, Validated};
use ambre_opc::dom::{Element, Ns};

use super::axes::marks_points;
use super::groups::{Group, GroupKind};
use super::names::{child, is_set, number, value};
use super::read::Losses;
use crate::reading::ThemeColour;

/// The most values one series keeps. A part can count four billion points
/// and name one, so the count it writes is no size to trust.
pub(super) const MAX_POINTS: usize = 100_000;

pub(super) fn read_series(
    element: &Element,
    group: &Group<'_>,
    theme: &dyn Fn(ThemeColour) -> Option<Rgb>,
    losses: &mut Losses,
) -> FileSeries {
    losses.meet_child(element, "trendline", ChartLoss::TrendLine);
    losses.meet_child(element, "errBars", ChartLoss::ErrorBars);
    let is_scatter = group.kind == GroupKind::Scatter;
    let (across, values) = if is_scatter {
        ("xVal", "yVal")
    } else {
        ("cat", "val")
    };
    let line = child(element, "spPr").and_then(|fill| fill.child(Ns::A, "ln"));
    if is_scatter && line.is_none_or(|line| line.child(Ns::A, "noFill").is_none()) {
        losses.meet(ChartLoss::ScatterLines);
    }
    for (place, point) in element
        .elements()
        .filter(|e| e.is(Ns::C, "dPt"))
        .enumerate()
    {
        // A pie names the colour of each slice, the theme's own most often.
        let slot = number(point, "idx").unwrap_or(place as u32);
        if colour_of(point, group.kind, slot, theme, losses).is_some() {
            losses.meet(ChartLoss::PointColour);
        }
    }
    let symbol = child(element, "marker").and_then(|marker| value(marker, "symbol"));
    let has_markers = match symbol {
        Some("none") => false,
        Some(_) => true,
        None => is_scatter || marks_points(group),
    };
    // The theme hands its colours out by this index, and not by the order.
    let slot = number(element, "idx").unwrap_or_default();
    let draws_line = group.kind == GroupKind::Lines;
    let mut cells = |of: Option<&Element>| of.map(|e| cells_of(e, losses)).unwrap_or_default();
    let name = cells(child(element, "tx"));
    let across = cells(child(element, across));
    let values = cells(child(element, values));
    FileSeries {
        name,
        across,
        values,
        look: SeriesLook {
            colour: colour_of(element, group.kind, slot, theme, losses),
            markers: if draws_line && !has_markers {
                MarkerDots::Hidden
            } else {
                MarkerDots::Shown
            },
            smoothing: if draws_line && is_set(element, "smooth") {
                Smoothing::Smooth
            } else {
                Smoothing::Straight
            },
            ..SeriesLook::default()
        },
    }
}

/// The colour of a series, or of one point, or `None` for the one the theme
/// gives its place anyway.
fn colour_of(
    element: &Element,
    kind: GroupKind,
    slot: u32,
    theme: &dyn Fn(ThemeColour) -> Option<Rgb>,
    losses: &mut Losses,
) -> Option<Rgb> {
    let shape = child(element, "spPr");
    let line = shape.and_then(|shape| shape.child(Ns::A, "ln"));
    let marker = child(element, "marker").and_then(|marker| child(marker, "spPr"));
    let of = match kind {
        GroupKind::Lines => line.or(marker),
        GroupKind::Scatter => marker.or(line),
        _ => shape,
    }?;
    for name in ["gradFill", "blipFill", "pattFill"] {
        if of.child(Ns::A, name).is_some() {
            losses.meet(ChartLoss::SeriesFill);
        }
    }
    let fill = of.child(Ns::A, "solidFill")?;
    if let Some(colour) = fill.child(Ns::A, "srgbClr") {
        return colour.attr("val").and_then(rgb);
    }
    if let Some(colour) = fill.child(Ns::A, "sysClr") {
        return colour.attr("lastClr").and_then(rgb);
    }
    let named = fill.child(Ns::A, "schemeClr")?.attr("val")?;
    let colour = match named {
        "tx1" | "dk1" | "tx2" | "dk2" => ThemeColour::Dark,
        "bg1" | "lt1" | "bg2" | "lt2" => ThemeColour::Light,
        _ => ThemeColour::Accent(named.strip_prefix("accent")?.parse().ok()?),
    };
    if colour == ThemeColour::Accent((slot % 6) as u8 + 1) {
        return None;
    }
    theme(colour)
}

/// `F4B183` as a colour.
fn rgb(hex: &str) -> Option<Rgb> {
    let bits = u32::from_str_radix(hex, 16).ok()?;
    let [zero, r, g, b] = bits.to_be_bytes();
    (hex.len() == 6 && zero == 0).then(|| Rgb::from_channels(r, g, b))
}

/// The cells `element` cites, a `c:cat`, a `c:val` or a `c:tx`.
fn cells_of(element: &Element, losses: &mut Losses) -> FileCells {
    // The name of a series may stand there with no cell.
    if let Some(text) = child(element, "v") {
        return FileCells {
            range: None,
            cells: vec![FileCell::Text(Validated::new(text.text()))],
        };
    }
    let Some(source) = element.elements().find(|e| e.ns == Ns::C) else {
        return FileCells::default();
    };
    let is_text = matches!(source.name(), "strRef" | "strLit" | "multiLvlStrRef");
    let cache = ["strCache", "numCache", "multiLvlStrCache"]
        .iter()
        .find_map(|name| child(source, name));
    let cache = cache.unwrap_or(source);
    let mut levels = cache.elements().filter(|e| e.is(Ns::C, "lvl"));
    let inner = levels.next();
    if levels.next().is_some() {
        losses.meet(ChartLoss::LabelLevels);
    }
    let points = inner.unwrap_or(cache);
    let mut cells = vec![FileCell::Empty; points_of(cache, points, losses)];
    for point in points.elements().filter(|e| e.is(Ns::C, "pt")) {
        let place = point.attr("idx").and_then(|idx| idx.parse::<usize>().ok());
        let Some(cell) = place.and_then(|place| cells.get_mut(place)) else {
            continue;
        };
        let text = child(point, "v").map(Element::text).unwrap_or_default();
        let figure = text.trim().parse::<f64>().ok().and_then(Bounded::new);
        *cell = match figure {
            Some(figure) if !is_text => FileCell::Number(figure),
            _ => FileCell::Text(Validated::new(text)),
        };
    }
    FileCells {
        range: child(source, "f")
            .map(Element::text)
            .filter(|range| !range.is_empty())
            .map(Validated::new),
        cells,
    }
}

/// How many values the cache holds, bounded by [`MAX_POINTS`]. A count far
/// past the last point named holds nothing but empty cells, so it is cut.
fn points_of(cache: &Element, points: &Element, losses: &mut Losses) -> usize {
    let count: usize = number(cache, "ptCount").unwrap_or_default();
    if count > MAX_POINTS {
        let named = points.elements().filter(|e| e.is(Ns::C, "pt"));
        let last = named
            .filter_map(|pt| pt.attr("idx")?.parse::<usize>().ok())
            .max();
        let last = last.map_or(0, |last| last.saturating_add(1));
        if last > MAX_POINTS {
            losses.meet(ChartLoss::LongSeries);
        }
        return last.min(MAX_POINTS);
    }
    count
}
