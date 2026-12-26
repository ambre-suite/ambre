//! The marks of a plot: bars, lines, areas and dots, with their labels.

use ambre_core::index::Pos;
use ambre_core::{Px, Surface};
use ambre_draw::{BezPath, Point, Rect};
use kurbo::Shape;

use super::axes::{Axes, Heading, meets};
use super::inks::{Ink, Tint};
use super::laid::{Hit, Laid, Reach, Target};
use super::shapes::{Shaped, Stain, dashed, stains};
use super::text::{Role, Shaper};
use super::words::{ChartWords, FigureOf};
use crate::look::{
    AxisSide, BarOrder, ChartKind, MarkerDots, SeriesShape, ShownSeries, Smoothing, Stacking,
    ValueLabels,
};
use crate::reduce::{Drawing, DrawnSeries, Mark};
use crate::scale::ValueScale;

/// The widest bar, beside others and in a stack.
const BAR: f64 = 30.0;
const STACKED_BAR: f64 = 46.0;

/// The corners at the end of a bar.
const CORNER: f64 = 3.0;

/// The width of a line, and the radius of its dots.
const LINE_WIDTH: Px<Surface> = Px::<Surface>::new(2.0);
const DOT: f64 = 4.0;

/// The dots of a scatter past which each one is small and has no ring: the
/// rings of a cloud would hide it.
const CLOUD: usize = 300;
const CLOUD_DOT: f64 = 1.5;

/// The distance under which the dots of a line would touch.
const DOTS_APART: f64 = 14.0;

/// Lay every series of `drawing` out on `axes`.
pub(super) fn lay(
    laid: &mut Laid,
    drawing: &Drawing,
    axes: &Axes,
    words: &impl ChartWords,
    shaper: &mut Shaper<'_>,
) {
    let mut labels = Vec::new();
    // The areas first, then the bars, then the lines, so none hides another.
    for layer in [SeriesShape::Area, SeriesShape::Columns, SeriesShape::Line] {
        let beside = drawing.series.iter().filter(|s| s.shape == layer).count();
        let of_layer = drawing
            .series
            .iter()
            .enumerate()
            .filter(|(_, s)| s.shape == layer);
        for (rank, (at, series)) in of_layer.enumerate() {
            let Some(scale) = axes.scale(series.look.side) else {
                continue;
            };
            let on = On {
                axes,
                scale,
                series,
                at: Pos::from_usize(at),
            };
            match layer {
                SeriesShape::Columns => on.bars(laid, drawing, rank, beside, &mut labels),
                SeriesShape::Area | SeriesShape::Line => on.curve(laid, drawing, &mut labels),
            }
        }
    }
    value_labels(laid, drawing, labels, words, shaper);
}

/// Where a value label may stand.
struct Wanted {
    mark: Mark,
    side: AxisSide,
    ink: Ink,
    spot: Spot,
}

enum Spot {
    /// Above the point, or under it for a value below zero.
    Over(Point),
    Under(Point),
    /// At the right of the point, or at its left.
    After(Point),
    Before(Point),
    /// Inside the segment of a stack.
    Inside(Rect),
}

/// One series on its axes.
struct On<'a> {
    axes: &'a Axes,
    scale: &'a ValueScale,
    series: &'a DrawnSeries,
    at: Pos<ShownSeries>,
}

impl On<'_> {
    fn tint(&self) -> Tint {
        Tint::of(&self.series.look, self.series.slot)
    }

    fn target(&self, laid: &mut Laid, reach: Reach, mark: &Mark, at: Point) {
        laid.targets.push(Target {
            reach,
            hit: Hit {
                series: self.at,
                mark: Some(*mark),
                at,
            },
        });
    }

    fn bars(
        &self,
        laid: &mut Laid,
        drawing: &Drawing,
        rank: usize,
        beside: usize,
        labels: &mut Vec<Wanted>,
    ) {
        let stacked = drawing.look.drawn_stacking() != Stacking::Apart;
        let (rank, beside, widest) = if stacked {
            (0.0, 1.0, STACKED_BAR)
        } else {
            (rank as f64, beside as f64, BAR)
        };
        let room = 1.0 - f64::from(drawing.look.gap.get()) / 100.0;
        let slot = (self.axes.band * room / beside).clamp(1.0, widest);
        // A hair between two bars, once they are wide enough to show it.
        let hair = if slot > 5.0 { 1.0 } else { 0.0 };
        // From the foot, the first series lies under the others, as in Excel.
        let rank = match self.axes.order {
            BarOrder::FromTop => rank,
            BarOrder::FromFoot => beside - 1.0 - rank,
        };
        for mark in self.series.runs.iter().flatten() {
            let start = self.axes.along(mark.across) - slot * beside / 2.0 + slot * rank;
            let part = |value| self.scale.part(value).clamp(0.0, 1.0);
            let (from, to) = (part(mark.from), part(mark.to));
            let rect = Rect::from_points(
                self.axes.point(start + hair, from),
                self.axes.point(start + slot - hair, to),
            );
            let grows = mark.to.get() >= mark.from.get();
            // A hair parts the segments of a stack. The first one stands on
            // the line at zero.
            let rect = if stacked && mark.from.get() != 0.0 {
                parted(rect, self.axes.heading, grows)
            } else {
                rect
            };
            let path = if stacked {
                rect.to_path(0.1)
            } else {
                rounded(rect, self.axes.heading, grows)
            };
            laid.marks.extend(stains(path, self.tint()));
            let end = self.axes.point(start + slot / 2.0, to);
            self.target(laid, Reach::Bar(rect), mark, end);
            let (ink, spot) = match (stacked, self.axes.heading, grows) {
                (true, ..) => (Ink::Over(self.tint()), Spot::Inside(rect)),
                (false, Heading::Up, true) => (Ink::Text, Spot::Over(end)),
                (false, Heading::Up, false) => (Ink::Text, Spot::Under(end)),
                (false, Heading::Right, true) => (Ink::Text, Spot::After(end)),
                (false, Heading::Right, false) => (Ink::Text, Spot::Before(end)),
            };
            labels.push(Wanted {
                mark: *mark,
                side: self.series.look.side,
                ink,
                spot,
            });
        }
    }

    /// A line or an area, or the dots of a scatter.
    fn curve(&self, laid: &mut Laid, drawing: &Drawing, labels: &mut Vec<Wanted>) {
        let scatter = drawing.look.kind == ChartKind::Scatter;
        let smooth = self.series.look.smoothing;
        let place = |mark: &Mark, value| {
            self.axes
                .point(self.axes.along(mark.across), self.scale.part(value))
        };
        let stacked = !self.series.floor.is_empty();
        let mut floors = self.series.floor.iter();
        for run in &self.series.runs {
            let points: Vec<Point> = run.iter().map(|mark| place(mark, mark.to)).collect();
            let edge = curve_through(&points, smooth);
            if self.series.shape == SeriesShape::Area {
                let floor: Vec<Point> = if stacked {
                    let floor = floors.next().map(Vec::as_slice).unwrap_or_default();
                    floor.iter().map(|mark| place(mark, mark.from)).collect()
                } else {
                    let foot = self.scale.foot();
                    let ends = [run.first(), run.last()].into_iter().flatten();
                    ends.map(|mark| self.axes.point(self.axes.along(mark.across), foot))
                        .collect()
                };
                laid.marks.push(Shaped {
                    path: closed(edge.clone(), &curve_through(&floor, smooth)),
                    ink: Ink::Series(self.tint()),
                    stain: Stain::Fill {
                        alpha: if stacked { 0.45 } else { 0.16 },
                    },
                });
            }
            if !scatter && points.len() > 1 {
                laid.marks.push(Shaped {
                    path: if self.tint().is_repeated() {
                        dashed(&edge)
                    } else {
                        edge
                    },
                    ink: Ink::Series(self.tint()),
                    stain: Stain::Stroke { width: LINE_WIDTH },
                });
            }
            // A point alone would not show without its dot.
            let dotted = scatter
                || points.len() == 1
                || (self.series.look.markers == MarkerDots::Shown && spaced(&points));
            for (mark, point) in run.iter().zip(&points) {
                // A dot past a bound the user set has no half to show.
                if !self.axes.plot.inflate(0.5, 0.5).contains(*point) {
                    continue;
                }
                if scatter && points.len() > CLOUD {
                    let ink = Ink::Series(self.tint());
                    laid.above.push(disc(*point, CLOUD_DOT, ink));
                } else if dotted {
                    laid.above.extend(self.dot(*point));
                }
                self.target(laid, Reach::Dot, mark, *point);
                labels.push(Wanted {
                    mark: *mark,
                    side: self.series.look.side,
                    ink: Ink::Text,
                    spot: Spot::Over(*point - (0.0, DOT)),
                });
            }
        }
    }

    /// A dot, in a ring of the background that parts it from what it covers.
    /// A repeated colour leaves it hollow (`CHART-022`).
    fn dot(&self, at: Point) -> [Shaped; 2] {
        if self.tint().is_repeated() {
            [
                disc(at, DOT, Ink::Series(self.tint())),
                disc(at, DOT - 1.5, Ink::Surface),
            ]
        } else {
            [
                disc(at, DOT + 1.0, Ink::Surface),
                disc(at, DOT, Ink::Series(self.tint())),
            ]
        }
    }
}

/// A disc of `radius` around `at`.
fn disc(at: Point, radius: f64, ink: Ink) -> Shaped {
    Shaped {
        path: kurbo::Circle::new(at, radius).to_path(0.1),
        ink,
        stain: Stain::Fill { alpha: 1.0 },
    }
}

/// Whether the dots of a line stand far enough apart to be told apart.
fn spaced(points: &[Point]) -> bool {
    match points {
        [first, .., last] => (*last - *first).hypot() / (points.len() - 1) as f64 >= DOTS_APART,
        _ => true,
    }
}

/// `rect` without the pixel that touches the segment before it.
fn parted(rect: Rect, heading: Heading, grows: bool) -> Rect {
    let mut rect = rect;
    match (heading, grows) {
        (Heading::Up, true) => rect.y1 = (rect.y1 - 1.0).max(rect.y0),
        (Heading::Up, false) => rect.y0 = (rect.y0 + 1.0).min(rect.y1),
        (Heading::Right, true) => rect.x0 = (rect.x0 + 1.0).min(rect.x1),
        (Heading::Right, false) => rect.x1 = (rect.x1 - 1.0).max(rect.x0),
    }
    rect
}

/// `rect` with the two corners of its end rounded.
fn rounded(rect: Rect, heading: Heading, grows: bool) -> BezPath {
    let r = CORNER.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let radii = match (heading, grows) {
        (Heading::Up, true) => (r, r, 0.0, 0.0),
        (Heading::Up, false) => (0.0, 0.0, r, r),
        (Heading::Right, true) => (0.0, r, r, 0.0),
        (Heading::Right, false) => (r, 0.0, 0.0, r),
    };
    rect.to_rounded_rect(radii).to_path(0.1)
}

/// The line through `points`. A smooth one passes through each point and stays
/// between two neighbours (`CHART-018`). Its slope at a point is the harmonic
/// mean of the slopes around it, and a peak is flat.
pub(super) fn curve_through(points: &[Point], smoothing: Smoothing) -> BezPath {
    let mut path = BezPath::new();
    let Some(first) = points.first() else {
        return path;
    };
    path.move_to(*first);
    let slope = |a: Point, b: Point| {
        let run = b.x - a.x;
        if run > 0.0 { (b.y - a.y) / run } else { 0.0 }
    };
    let slope_at = |at: usize| {
        let around = (
            at.checked_sub(1).and_then(|before| points.get(before)),
            points.get(at),
            points.get(at + 1),
        );
        let (Some(before), Some(here), Some(after)) = around else {
            return 0.0;
        };
        let (left, right) = (slope(*before, *here), slope(*here, *after));
        if left * right > 0.0 {
            2.0 * left * right / (left + right)
        } else {
            0.0
        }
    };
    for (at, pair) in points.windows(2).enumerate() {
        let [a, b] = pair else {
            continue;
        };
        match smoothing {
            Smoothing::Straight => path.line_to(*b),
            Smoothing::Smooth => {
                let third = (b.x - a.x) / 3.0;
                path.curve_to(
                    Point::new(a.x + third, a.y + third * slope_at(at)),
                    Point::new(b.x - third, b.y - third * slope_at(at + 1)),
                    *b,
                );
            }
        }
    }
    path
}

/// The surface between `edge` and `floor`, both drawn from left to right.
fn closed(edge: BezPath, floor: &BezPath) -> BezPath {
    let mut path = edge;
    let back = floor.reverse_subpaths();
    path.extend(back.iter().map(|element| match element {
        kurbo::PathEl::MoveTo(point) => kurbo::PathEl::LineTo(point),
        other => other,
    }));
    path.close_path();
    path
}

/// The least box a value label takes. A label whose box meets another is not
/// even shaped.
const LEAST_LABEL: f64 = 8.0;

/// Write the value labels that hold, and leave the others out (`CHART-024`).
fn value_labels(
    laid: &mut Laid,
    drawing: &Drawing,
    labels: Vec<Wanted>,
    words: &impl ChartWords,
    shaper: &mut Shaper<'_>,
) {
    let of = drawing.look.drawn_labels();
    if of == ValueLabels::Hidden {
        return;
    }
    let chart = laid.bounds();
    let mut taken: Vec<Rect> = Vec::new();
    for wanted in labels {
        let centre = match &wanted.spot {
            Spot::Over(at) => *at - (0.0, LEAST_LABEL),
            Spot::Under(at) => *at + (0.0, LEAST_LABEL),
            Spot::After(at) => *at + (LEAST_LABEL, 0.0),
            Spot::Before(at) => *at - (LEAST_LABEL, 0.0),
            Spot::Inside(rect) => rect.center(),
        };
        if taken.iter().any(|taken| taken.contains(centre)) {
            continue;
        }
        let text = match (of, wanted.side) {
            (ValueLabels::Percentage, _) => words.figure(wanted.mark.share, FigureOf::Share),
            (_, AxisSide::Main) => words.figure(wanted.mark.value, FigureOf::Main),
            (_, AxisSide::Second) => words.figure(wanted.mark.value, FigureOf::Second),
        };
        let text = shaper.write(text, Role::Axis, f64::MAX, wanted.ink);
        let (wide, tall) = (text.width() / 2.0 + 4.0, text.height() / 2.0 + 1.0);
        let (text, room) = match wanted.spot {
            Spot::Over(at) => (text.centred(at - (0.0, tall)), chart),
            Spot::Under(at) => (text.centred(at + (0.0, tall)), chart),
            Spot::After(at) => (text.centred(at + (wide, 0.0)), chart),
            Spot::Before(at) => (text.centred(at - (wide, 0.0)), chart),
            Spot::Inside(rect) => (text.centred(rect.center()), rect),
        };
        let bounds = text.bounds();
        let holds = bounds.x0 >= room.x0
            && bounds.x1 <= room.x1
            && bounds.y0 >= room.y0
            && bounds.y1 <= room.y1;
        if holds && !taken.iter().any(|taken| meets(*taken, bounds)) {
            taken.push(bounds);
            laid.texts.push(text);
        }
    }
}
