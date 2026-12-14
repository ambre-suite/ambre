//! Freehand stroke smoothing. The CRDT stores only the raw sampled
//! [`StrokePoint`]s. The smoothed polyline is recomputed here at derivation
//! time, and again on the GPU path in `toile-board-rendering`, never persisted.

use kurbo::Point;

use crate::logic::document::values::StrokePoint;

/// Number of interpolated segments per Catmull-Rom span at derivation time. The
/// GPU path in `toile-board-rendering` picks its own subdivision from the zoom; the Logic
/// thread only needs a polyline dense enough for hit-testing and bounds.
const SEGMENTS_PER_SPAN: usize = 8;

/// Catmull-Rom smoothing through the sampled points. Pure and deterministic;
/// endpoints are duplicated for the boundary tangents. Reuses `out` (cleared
/// first) so the hot path allocates only the output buffer.
///
/// With fewer than two points the polyline is the points themselves (a single
/// dot or an empty stroke), so a degenerate stroke still renders.
pub fn smooth_stroke(points: &[StrokePoint], out: &mut Vec<Point>) {
    out.clear();
    let point = |s: &StrokePoint| Point::new(s.x.widened().get(), s.y.widened().get());
    match points {
        [] => {}
        [only] => out.push(point(only)),
        _ => {
            // The clamp keeps the index inside `points`, so the fallback to
            // the origin is never taken.
            let p = |i: isize| -> Point {
                let idx = i.clamp(0, points.len() as isize - 1) as usize;
                points.get(idx).map_or(Point::ORIGIN, point)
            };
            out.push(p(0));
            for i in 0..points.len() as isize - 1 {
                let p0 = p(i - 1);
                let p1 = p(i);
                let p2 = p(i + 1);
                let p3 = p(i + 2);
                for s in 1..=SEGMENTS_PER_SPAN {
                    let t = s as f64 / SEGMENTS_PER_SPAN as f64;
                    out.push(catmull_rom(p0, p1, p2, p3, t));
                }
            }
        }
    }
}

/// Standard uniform Catmull-Rom interpolation at parameter `t` in `[0, 1]`
/// between `p1` and `p2`, using `p0` / `p3` for the tangents.
fn catmull_rom(p0: Point, p1: Point, p2: Point, p3: Point, t: f64) -> Point {
    let t2 = t * t;
    let t3 = t2 * t;
    let f = |a: f64, b: f64, c: f64, d: f64| {
        0.5 * ((2.0 * b)
            + (-a + c) * t
            + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2
            + (-a + 3.0 * b - 3.0 * c + d) * t3)
    };
    Point::new(f(p0.x, p1.x, p2.x, p3.x), f(p0.y, p1.y, p2.y, p3.y))
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "stroke_tests.rs"]
mod tests;
