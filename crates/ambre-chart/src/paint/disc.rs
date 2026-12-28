//! The slices of a pie and of a doughnut.

use crate::table::{Place, finite};
use ambre_client_core::CellFloat;
use ambre_core::index::Pos;
use std::f64::consts::{FRAC_PI_2, TAU};

use ambre_core::{Bounded, Px};
use ambre_draw::{BezPath, Point, Rect, Vec2};
use kurbo::{CircleSegment, Shape, Size};

use super::axes::meets;
use super::inks::{Ink, Tint};
use super::laid::{Hit, Laid, Reach, Target};
use super::shapes::{Shaped, Stain, stains};
use super::text::{Role, Shaper, Written};
use super::words::{ChartWords, FigureOf};
use crate::look::{ChartKind, ShownSeries, ValueLabels};
use crate::reduce::{Crowding, Drawing, Mark};

/// The room of a label outside the disc.
const RIM: f64 = 20.0;

/// The part of the radius a doughnut leaves empty.
const HOLE: f64 = 0.56;

/// The colour of the slice of rank `at`: the slots of the theme in order.
pub(super) fn tint(at: Pos<Place>) -> Tint {
    Tint {
        own: None,
        slot: Pos::from_usize(at.to_usize()),
    }
}

/// How much each ring past the first takes from the hole.
const HOLE_GIVES: f64 = 0.5;

/// The share under which a ring pools nothing: the rounding of its sum.
const NO_SHARE: f64 = 1e-9;

/// What the box of a label holds around its figures. The line keeps a space
/// above and below them, and the last one an edge.
const LABEL_AIR: Size = Size::new(1.0, 3.0);

/// One ring of the disc, between two radii. A pie is one with no hole.
struct Ring {
    series: Pos<ShownSeries>,
    inner: f64,
    outer: f64,
}

/// One slice of a ring.
struct Slice {
    ink: Ink,
    /// `None` on the slice that pools the smallest ones.
    mark: Option<Mark>,
    share: Bounded<CellFloat>,
}

/// Lay the slices of `drawing` out in `room`, clockwise from the top. A
/// doughnut has one ring per series, the first inside (`CHART-059`).
pub(super) fn lay(
    laid: &mut Laid,
    drawing: &Drawing,
    room: Rect,
    words: &impl ChartWords,
    shaper: &mut Shaper<'_>,
) {
    let radius = room.width().min(room.height()) / 2.0 - RIM;
    if radius <= 0.0 {
        return;
    }
    let rings = drawing.series.len().max(1) as f64;
    let hole = if drawing.look.kind == ChartKind::Doughnut {
        radius * HOLE / (1.0 + (rings - 1.0) * HOLE_GIVES)
    } else {
        0.0
    };
    let wide = (radius - hole) / rings;
    let named = sliced(drawing);
    let mut taken: Vec<Rect> = Vec::new();
    for (at, series) in drawing.series.iter().enumerate() {
        let ring = Ring {
            series: Pos::from_usize(at),
            inner: hole + wide * at as f64,
            outer: hole + wide * (at as f64 + 1.0),
        };
        let marks = series.runs.iter().flatten();
        let mut slices: Vec<Slice> = marks
            .map(|mark| Slice {
                ink: Ink::Series(tint(Pos::from_usize(
                    named.binary_search(&mark.place).unwrap_or_default(),
                ))),
                mark: Some(*mark),
                share: mark.share,
            })
            .collect();
        let drawn = slices.last().and_then(|slice| slice.mark);
        let left = finite(1.0 - drawn.map_or(0.0, |mark| mark.to.get()));
        if let (Some(Crowding::Slices { .. }), Some(share)) = (drawing.crowding, left)
            && share.get() > NO_SHARE
        {
            slices.push(Slice {
                ink: Ink::Muted,
                mark: None,
                share,
            });
        }
        let mut start = -FRAC_PI_2;
        for slice in slices {
            let sweep = slice.share.get() * TAU;
            let path = lay_slice(laid, &slice, &ring, room.center(), (start, sweep));
            let towards = Vec2::from_angle(start + sweep / 2.0);
            start += sweep;
            let text = match (drawing.look.drawn_labels(), slice.mark) {
                (ValueLabels::Hidden, _) => continue,
                (ValueLabels::Value, Some(mark)) => words.figure(mark.value, FigureOf::Main),
                (ValueLabels::Value, None) | (ValueLabels::Percentage, _) => {
                    words.figure(slice.share, FigureOf::Share)
                }
            };
            let text = if drawing.series.len() > 1 {
                let text = shaper.write(text, Role::Axis, f64::MAX, over(slice.ink));
                let middle = (ring.inner + ring.outer) / 2.0;
                let text = text.centred(room.center() + towards * middle);
                holds(&path, text.bounds()).then_some(text)
            } else {
                let text = shaper.write(text, Role::Axis, f64::MAX, Ink::Muted);
                let text = beside(text, room.center(), towards, radius);
                let free = !taken.iter().any(|taken| meets(*taken, text.bounds()));
                (free && inside(text.bounds(), laid.bounds())).then_some(text)
            };
            if let Some(text) = text {
                taken.push(text.bounds());
                laid.texts.push(text);
            }
        }
    }
}

/// The places with a slice of their own in a pie or in a ring, in order. The
/// rank of one here is its colour, so a label keeps one colour through every
/// ring (`CHART-059`).
pub(super) fn sliced(drawing: &Drawing) -> Vec<Pos<Place>> {
    let marks = drawing.series.iter().flat_map(|series| &series.runs);
    let mut places: Vec<_> = marks.flatten().map(|mark| mark.place).collect();
    places.sort_unstable();
    places.dedup();
    places
}

/// Lay one slice of `ring` out, from `start` over `sweep`. The answer is its
/// outline.
fn lay_slice(
    laid: &mut Laid,
    slice: &Slice,
    ring: &Ring,
    centre: Point,
    (start, sweep): (f64, f64),
) -> BezPath {
    let path = CircleSegment::new(centre, ring.outer, ring.inner, start, sweep).to_path(0.1);
    match slice.ink {
        Ink::Series(tint) => laid.above.extend(stains(path.clone(), tint)),
        ink => laid.above.push(Shaped {
            path: path.clone(),
            ink,
            stain: Stain::Fill { alpha: 1.0 },
        }),
    }
    // A line of the background parts two slices.
    laid.above.push(Shaped {
        path: path.clone(),
        ink: Ink::Surface,
        stain: Stain::Stroke {
            width: Px::new(1.5),
        },
    });
    let towards = Vec2::from_angle(start + sweep / 2.0);
    laid.targets.push(Target {
        reach: Reach::Slice(path.clone()),
        hit: Hit {
            series: ring.series,
            mark: slice.mark,
            at: centre + towards * f64::midpoint(ring.inner, ring.outer),
        },
    });
    path
}

/// The ink of a label over a slice of `ink`.
fn over(ink: Ink) -> Ink {
    match ink {
        Ink::Series(tint) if tint.is_repeated() => Ink::Text,
        Ink::Series(tint) => Ink::Over(tint),
        _ => Ink::Surface,
    }
}

/// `text` outside the rim. Its box moves out by its own half size, so it
/// clears the rim.
fn beside(text: Written, centre: Point, towards: Vec2, radius: f64) -> Written {
    let half = Vec2::new(text.width() / 2.0, text.height() / 2.0);
    let out = towards * (radius + 4.0) + Vec2::new(towards.x * half.x, towards.y * half.y);
    text.centred(centre + out)
}

/// Whether the figures of a label in the box `bounds` lie in the slice `path`.
fn holds(path: &BezPath, bounds: Rect) -> bool {
    let bounds = bounds.inflate(-LABEL_AIR.width, -LABEL_AIR.height);
    [
        (bounds.x0, bounds.y0),
        (bounds.x1, bounds.y0),
        (bounds.x0, bounds.y1),
        (bounds.x1, bounds.y1),
    ]
    .into_iter()
    .all(|corner| path.contains(corner.into()))
}

/// Whether `bounds` lies whole in `chart`.
fn inside(bounds: Rect, chart: Rect) -> bool {
    chart.union(bounds) == chart
}
