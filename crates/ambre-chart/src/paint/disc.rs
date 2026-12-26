//! The slices of a pie and of a doughnut.

use crate::table::Place;
use ambre_client_core::CellFloat;
use ambre_core::index::Pos;
use std::f64::consts::{FRAC_PI_2, TAU};

use ambre_core::{Bounded, Px};
use ambre_draw::{Point, Rect, Vec2};
use kurbo::{CircleSegment, Shape};

use super::axes::meets;
use super::inks::{Ink, Tint};
use super::laid::{Hit, Laid, Reach, Target};
use super::shapes::{Shaped, Stain, stains};
use super::text::{Role, Shaper};
use super::words::{ChartWords, FigureOf};
use crate::look::{ChartKind, ValueLabels};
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

/// Lay the slices of `drawing` out in `room`, clockwise from the top.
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
    let slices = drawing
        .series
        .iter()
        .flat_map(|series| &series.runs)
        .flatten();
    let mut slices: Vec<(Ink, Option<Mark>, Bounded<CellFloat>)> = slices
        .enumerate()
        .map(|(at, mark)| {
            (
                Ink::Series(tint(Pos::from_usize(at))),
                Some(*mark),
                mark.share,
            )
        })
        .collect();
    if let Some(Crowding::Slices { share }) = drawing.crowding {
        slices.push((Ink::Muted, None, share));
    }
    let hole = if drawing.look.kind == ChartKind::Doughnut {
        radius * HOLE
    } else {
        0.0
    };
    let of = drawing.look.drawn_labels();
    let mut start = -FRAC_PI_2;
    let mut taken: Vec<Rect> = Vec::new();
    for (ink, mark, share) in slices {
        let sweep = share.get() * TAU;
        let path = CircleSegment::new(room.center(), radius, hole, start, sweep).to_path(0.1);
        match ink {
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
            reach: Reach::Slice(path),
            hit: Hit {
                series: Pos::ZERO,
                mark,
                at: room.center() + towards * (radius + hole) / 2.0,
            },
        });
        start += sweep;
        let text = match (of, mark) {
            (ValueLabels::Hidden, _) => continue,
            (ValueLabels::Value, Some(mark)) => words.figure(mark.value, FigureOf::Main),
            (ValueLabels::Value, None) | (ValueLabels::Percentage, _) => {
                words.figure(share, FigureOf::Share)
            }
        };
        let text = shaper.write(text, Role::Axis, f64::MAX, Ink::Muted);
        let text = {
            let half = Vec2::new(text.width() / 2.0, text.height() / 2.0);
            // The box moves out by its own half size, so it clears the rim.
            let out = towards * (radius + 4.0) + Vec2::new(towards.x * half.x, towards.y * half.y);
            let centre: Point = room.center() + out;
            text.centred(centre)
        };
        let bounds = text.bounds();
        let chart = laid.bounds();
        let holds = bounds.x0 >= chart.x0
            && bounds.x1 <= chart.x1
            && bounds.y0 >= chart.y0
            && bounds.y1 <= chart.y1;
        if holds && !taken.iter().any(|taken| meets(*taken, bounds)) {
            taken.push(bounds);
            laid.texts.push(text);
        }
    }
}
