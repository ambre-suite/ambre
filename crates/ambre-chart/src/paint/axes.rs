//! The axes of a plot: where the values and the places stand, and what names
//! them.

use ambre_client_core::CellFloat;
use ambre_core::index::Pos;
use ambre_core::{Bounded, Validated};
use ambre_draw::{Line, Point, Rect};

use super::inks::Ink;
use super::laid::Laid;
use super::text::{Role, Shaper, Written};
use super::words::{ChartWords, FigureOf};
use crate::look::{
    AxisLook, AxisSide, BarOrder, ChartKind, ChartText, GridLines, SeriesShape, Stacking,
};
use crate::reduce::Drawing;
use crate::scale::{Baseline, Extent, ValueScale};
use crate::table::Place;

/// The space between a tick and its text, and between two labels.
const TICK_GAP: f64 = 6.0;
const LABEL_GAP: f64 = 8.0;

/// The height one line of axis text takes.
const LINE: f64 = 18.0;
/// How far under the plot the middle of that line stands. It clears the figure
/// at the foot of the axis.
const UNDER: f64 = 11.0;

/// The room a value label takes above the highest mark.
const ABOVE: f64 = 14.0;

/// The room at each end of an axis whose points stand at their true distance.
const INSET: f64 = 8.0;

/// The least side of a plot that shows anything.
const LEAST: f64 = 12.0;

/// The way the values grow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Heading {
    Up,
    /// The bars, whose values grow to the right.
    Right,
}

/// How the places spread along their axis.
enum Spread {
    /// One band per label.
    Bands,
    /// At the true distance of a day or of an X.
    True(ValueScale),
    /// From the first day to the last.
    Days(Extent),
}

/// The axes of one plot.
pub(super) struct Axes {
    pub(super) plot: Rect,
    pub(super) heading: Heading,
    /// The order of the places, from the top wherever bars stand upright.
    pub(super) order: BarOrder,
    main: Option<ValueScale>,
    second: Option<ValueScale>,
    spread: Spread,
    /// The width of the place of one label.
    pub(super) band: f64,
}

impl Axes {
    /// The scale of the axis `side`, or the other one when no series reads it.
    pub(super) fn scale(&self, side: AxisSide) -> Option<&ValueScale> {
        match side {
            AxisSide::Main => self.main.as_ref().or(self.second.as_ref()),
            AxisSide::Second => self.second.as_ref().or(self.main.as_ref()),
        }
    }

    /// The length the places spread along.
    fn length(&self) -> f64 {
        match self.heading {
            Heading::Up => self.plot.width(),
            Heading::Right => self.plot.height(),
        }
    }

    /// Where `across` stands along the axis of the places.
    pub(super) fn along(&self, across: Bounded<CellFloat>) -> f64 {
        let along = match &self.spread {
            Spread::Bands => self.band * (across.get() + 0.5),
            Spread::True(scale) => {
                INSET + scale.part(across) * (self.length() - 2.0 * INSET).max(0.0)
            }
            Spread::Days(ends) => {
                let (first, last) = (ends.lowest().get(), ends.highest().get());
                let inset = (self.band / 2.0).max(INSET);
                let part = (across.get() - first) / (last - first);
                if part.is_finite() {
                    inset + part * (self.length() - 2.0 * inset).max(0.0)
                } else {
                    self.length() / 2.0
                }
            }
        };
        match (self.heading, self.order) {
            (Heading::Up, _) => self.plot.x0 + along,
            (Heading::Right, BarOrder::FromTop) => self.plot.y0 + along,
            (Heading::Right, BarOrder::FromFoot) => self.plot.y1 - along,
        }
    }

    /// The point at `along` on the axis of the places, and at `part` of the
    /// axis of the values.
    pub(super) fn point(&self, along: f64, part: f64) -> Point {
        match self.heading {
            Heading::Up => Point::new(along, self.plot.y1 - part * self.plot.height()),
            Heading::Right => Point::new(self.plot.x0 + part * self.plot.width(), along),
        }
    }
}

/// Lay the axes out in `room`: the ticks, the labels, the titles and the grid.
/// `None` when the range holds no number, or when nothing is left for a plot.
pub(super) fn lay(
    laid: &mut Laid,
    drawing: &Drawing,
    room: Rect,
    words: &impl ChartWords,
    shaper: &mut Shaper<'_>,
) -> Option<Axes> {
    let look = &drawing.look;
    let heading = if look.kind == ChartKind::Bars {
        Heading::Right
    } else {
        Heading::Up
    };
    let scale = |extent: Option<Extent>, axis: &AxisLook, side: AxisSide| {
        let on = drawing
            .series
            .iter()
            .filter(|series| series.look.side == side);
        // A height carries the value of a line and of a dot, a length that of
        // the others.
        let free = on
            .map(|series| series.shape)
            .all(|shape| shape == SeriesShape::Line);
        let base = if free { Baseline::Free } else { Baseline::Zero };
        extent.map(|extent| ValueScale::over(extent, axis, base))
    };
    let main = scale(drawing.main, &look.main, AxisSide::Main);
    let second = scale(drawing.second, &look.second, AxisSide::Second);
    if main.is_none() && second.is_none() {
        return None;
    }
    let spread = match (look.kind, drawing.across) {
        (ChartKind::Scatter, Some(ends)) => {
            Spread::True(ValueScale::over(ends, &look.across, Baseline::Free))
        }
        (_, Some(ends)) => Spread::Days(ends),
        (_, None) => Spread::Bands,
    };
    let mut plot = Rect {
        y0: room.y0 + 6.0,
        ..room
    };
    titles(laid, drawing, heading, &mut plot, shaper);
    let mut figures =
        |scale: Option<&ValueScale>, of: FigureOf| -> Vec<(Bounded<CellFloat>, Written)> {
            let ticks = scale.map(ValueScale::ticks).unwrap_or_default();
            let write = |tick: &Bounded<CellFloat>| {
                let text = words.figure(*tick, of);
                (*tick, shaper.write(text, Role::Axis, f64::MAX, Ink::Muted))
            };
            ticks.iter().map(write).collect()
        };
    let main_ticks = figures(
        main.as_ref(),
        if look.drawn_stacking() == Stacking::Full {
            FigureOf::Share
        } else {
            FigureOf::Main
        },
    );
    let second_ticks = figures(second.as_ref(), FigureOf::Second);
    let across_ticks = match &spread {
        Spread::True(scale) => figures(Some(scale), FigureOf::Across),
        Spread::Bands | Spread::Days(_) => Vec::new(),
    };
    let mut labels: Vec<(Pos<Place>, Bounded<CellFloat>, Written)> = drawing
        .labels
        .iter()
        .filter(|label| label.place.to_usize() % drawing.spacing.to_usize().max(1) == 0)
        .map(|label| {
            let text = shaper.write(label.text.clone(), Role::Axis, f64::MAX, Ink::Muted);
            (label.place, label.across, text)
        })
        .collect();
    let widest =
        |of: &mut dyn Iterator<Item = &Written>| of.map(Written::width).fold(0.0, f64::max);
    plot.y1 -= LINE;
    match heading {
        Heading::Up => {
            plot.x0 += widest(&mut main_ticks.iter().map(|(_, text)| text)) + TICK_GAP;
            plot.x1 -= widest(&mut second_ticks.iter().map(|(_, text)| text)) + TICK_GAP;
            plot.y0 += ABOVE - 6.0;
        }
        Heading::Right => {
            // A label past two fifths of the chart is left out (`CHART-024`).
            let most = plot.width() * 0.4;
            labels.retain(|(_, _, text)| text.width() <= most);
            plot.x0 += widest(&mut labels.iter().map(|(_, _, text)| text)) + TICK_GAP;
            plot.x1 -= 2.0 * TICK_GAP;
        }
    }
    if plot.width() < LEAST || plot.height() < LEAST {
        return None;
    }
    let mut axes = Axes {
        plot,
        heading,
        order: match heading {
            Heading::Up => BarOrder::FromTop,
            Heading::Right => look.order,
        },
        main,
        second,
        spread,
        band: 0.0,
    };
    axes.band = band(&axes, drawing);
    laid.plot = plot;
    let grids = [
        (AxisSide::Main, main_ticks, look.main.grid),
        (AxisSide::Second, second_ticks, GridLines::Hidden),
    ];
    for (side, ticks, grid) in grids {
        value_ticks(laid, &axes, side, ticks, grid);
    }
    place_labels(laid, &axes, drawing, labels);
    across_figures(laid, &axes, across_ticks, look.across.grid);
    Some(axes)
}

/// The titles of the axes, above the plot and under it, each on one line.
fn titles(
    laid: &mut Laid,
    drawing: &Drawing,
    heading: Heading,
    plot: &mut Rect,
    shaper: &mut Shaper<'_>,
) {
    let look = &drawing.look;
    let mut write = |axis: &AxisLook, room: f64| {
        let text: Validated<ChartText> = axis.title.clone()?;
        let text = shaper.write(text, Role::Axis, f64::MAX, Ink::Muted);
        (text.width() > 0.0 && text.width() <= room).then_some(text)
    };
    let (above, under) = match heading {
        Heading::Up => (&look.main, &look.across),
        Heading::Right => (&look.across, &look.main),
    };
    let second = drawing
        .second
        .and_then(|_| write(&look.second, plot.width() / 2.0));
    let above = write(
        above,
        plot.width() - second.as_ref().map_or(0.0, |s| s.width() + LABEL_GAP),
    );
    if above.is_some() || second.is_some() {
        let middle = plot.y0;
        if let Some(text) = above {
            let at = (plot.x0, middle - text.height() / 2.0);
            laid.texts.push(text.from(at));
        }
        if let Some(text) = second {
            laid.texts.push(text.ending(plot.x1, middle));
        }
        plot.y0 += LINE;
    }
    if let Some(text) = write(under, plot.width()) {
        let centre = Point::new(plot.center().x, plot.y1 - LINE / 2.0);
        laid.texts.push(text.centred(centre));
        plot.y1 -= LINE;
    }
}

/// The width of the place of one label. On a date axis, the shortest distance
/// between two days, so that no bar covers its neighbour.
fn band(axes: &Axes, drawing: &Drawing) -> f64 {
    let equal = axes.length() / f64::from(drawing.places.get().max(1));
    let Spread::Days(ends) = axes.spread else {
        return equal;
    };
    let days = ends.highest().get() - ends.lowest().get();
    let shortest = drawing
        .labels
        .windows(2)
        .filter_map(|pair| match pair {
            [a, b] => Some(b.across.get() - a.across.get()),
            _ => None,
        })
        .filter(|days| *days > 0.0)
        .fold(f64::INFINITY, f64::min);
    let band = axes.length() * shortest / (days + shortest);
    if band.is_finite() {
        band.max(1.0)
    } else {
        equal
    }
}

/// The ticks of one value axis, and its grid.
fn value_ticks(
    laid: &mut Laid,
    axes: &Axes,
    side: AxisSide,
    ticks: Vec<(Bounded<CellFloat>, Written)>,
    grid: GridLines,
) {
    let plot = axes.plot;
    let Some(scale) = axes.scale(side) else {
        return;
    };
    if side == AxisSide::Main && scale.lowest().get() <= 0.0 && scale.highest().get() >= 0.0 {
        laid.base = Some(across_plot(axes, scale.foot()));
    }
    let mut last: Option<Rect> = None;
    for (value, text) in ticks {
        let part = scale.part(value);
        if grid == GridLines::Shown {
            laid.grid.push((across_plot(axes, part), Ink::Grid));
        }
        let at = axes.point(plot.x0, part);
        let text = match (axes.heading, side) {
            (Heading::Up, AxisSide::Main) => text.ending(plot.x0 - TICK_GAP, at.y),
            (Heading::Up, AxisSide::Second) => {
                let top = at.y - text.height() / 2.0;
                text.from((plot.x1 + TICK_GAP, top))
            }
            (Heading::Right, _) => {
                let x = plot.x0 + part * plot.width();
                text.centred(Point::new(x, plot.y1 + UNDER))
            }
        };
        push_apart(laid, &mut last, text, 0.0);
    }
}

/// The line that crosses the plot at `part` of the axis of the values.
fn across_plot(axes: &Axes, part: f64) -> Line {
    let plot = axes.plot;
    match axes.heading {
        Heading::Up => Line::new(axes.point(plot.x0, part), axes.point(plot.x1, part)),
        Heading::Right => Line::new(axes.point(plot.y0, part), axes.point(plot.y1, part)),
    }
}

/// The labels of the places, one in so many that no two meet.
fn place_labels(
    laid: &mut Laid,
    axes: &Axes,
    drawing: &Drawing,
    labels: Vec<(Pos<Place>, Bounded<CellFloat>, Written)>,
) {
    let spacing = drawing.spacing.to_usize().max(1);
    let need = match axes.heading {
        Heading::Up => {
            labels
                .iter()
                .map(|(_, _, text)| text.width())
                .fold(0.0, f64::max)
                + LABEL_GAP
        }
        Heading::Right => LINE,
    };
    // A date axis has no even step: each label that meets the last one goes.
    let step = match axes.spread {
        Spread::Bands => ((need / (axes.band * spacing as f64)).ceil().max(1.0) as usize) * spacing,
        Spread::True(_) | Spread::Days(_) => 1,
    };
    let mut last: Option<Rect> = None;
    for (place, across, text) in labels {
        if place.to_usize() % step != 0 {
            continue;
        }
        let along = axes.along(across);
        let text = match axes.heading {
            Heading::Up => text.centred(Point::new(along, axes.plot.y1 + UNDER)),
            Heading::Right => text.ending(axes.plot.x0 - TICK_GAP, along),
        };
        let gap = match axes.heading {
            Heading::Up => LABEL_GAP / 2.0,
            Heading::Right => 0.0,
        };
        push_apart(laid, &mut last, text, gap);
    }
}

/// The figures under a scatter, and its upright grid.
fn across_figures(
    laid: &mut Laid,
    axes: &Axes,
    ticks: Vec<(Bounded<CellFloat>, Written)>,
    grid: GridLines,
) {
    let mut last: Option<Rect> = None;
    for (value, text) in ticks {
        let x = axes.along(value);
        if grid == GridLines::Shown {
            let line = Line::new((x, axes.plot.y0), (x, axes.plot.y1));
            laid.grid.push((line, Ink::Grid));
        }
        let text = text.centred(Point::new(x, axes.plot.y1 + UNDER));
        push_apart(laid, &mut last, text, LABEL_GAP / 2.0);
    }
}

/// Keep `text` when it holds in the chart and meets no text before it. A label
/// that does not fit is left out, never cut (`CHART-024`).
fn push_apart(laid: &mut Laid, last: &mut Option<Rect>, text: Written, gap: f64) {
    let bounds = text.bounds();
    let chart = laid.bounds();
    let holds = bounds.x0 >= chart.x0
        && bounds.x1 <= chart.x1
        && bounds.y0 >= chart.y0
        && bounds.y1 <= chart.y1;
    let room = bounds.inset((gap, 0.0));
    if holds && last.is_none_or(|last| !meets(last, room)) {
        *last = Some(bounds);
        laid.texts.push(text);
    }
}

/// Whether two rectangles share a point inside both.
pub(super) fn meets(a: Rect, b: Rect) -> bool {
    a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1
}
