//! Where a textured quad lands once the clip trimmed it: a glyph and a
//! picture take one path.

use super::surface::Mesh;
use super::*;
use crate::space::Uv;
use ambre_core::{Point, Px, View};
use ambre_draw::Rect;

/// The corners of an axis-aligned quad, `[tl, tr, br, bl]`. `None`
/// for a quad with no area. The sums are made in view pixels, so each corner
/// rounds as the vertex buffer always read it.
pub(super) fn quad_corners(quad: GlyphQuad) -> Option<[Point<Px<View>>; 4]> {
    let GlyphQuad {
        x,
        y,
        width,
        height,
        ..
    } = quad;
    if width <= Px::<View>::ZERO || height <= Px::<View>::ZERO {
        return None;
    }
    let (x1, y1) = (x + width, y + height);
    Some([
        Point::new(x, y),
        Point::new(x1, y),
        Point::new(x1, y1),
        Point::new(x, y1),
    ])
}

/// The part of `quad` inside `clip`, sampling the matching part of its
/// texture. `None` when no part is.
pub(super) fn trimmed(quad: GlyphQuad, clip: Option<Rect>) -> Option<GlyphQuad> {
    let Some(clip) = clip else {
        return Some(quad);
    };
    let (x0, y0) = (quad.x, quad.y);
    let (x1, y1) = (x0 + quad.width, y0 + quad.height);
    let (nx0, nx1) = (
        x0.max(Px::<View>::new(clip.x0 as f32)),
        x1.min(Px::<View>::new(clip.x1 as f32)),
    );
    let (ny0, ny1) = (
        y0.max(Px::<View>::new(clip.y0 as f32)),
        y1.min(Px::<View>::new(clip.y1 as f32)),
    );
    if nx1 <= nx0 || ny1 <= ny0 {
        return None;
    }
    let lerp = |a: Px<Uv>, b: Px<Uv>, t: f32| a + (b - a) * t;
    let (min, max) = (quad.uv.min, quad.uv.max);
    let at = |x: Px<View>, y: Px<View>| {
        Point::new(
            lerp(min.x, max.x, (x - x0) / quad.width),
            lerp(min.y, max.y, (y - y0) / quad.height),
        )
    };
    Some(GlyphQuad {
        x: nx0,
        y: ny0,
        width: nx1 - nx0,
        height: ny1 - ny0,
        uv: UvBox {
            min: at(nx0, ny0),
            max: at(nx1, ny1),
        },
    })
}

/// The part of the picture at `corners` inside `clip`, and the part of its
/// texture it samples (`CANVAS-114`). A turned picture stays whole: its trim
/// is no rectangle.
pub(super) fn trimmed_picture(
    corners: [Point<Px<View>>; 4],
    clip: Option<Rect>,
) -> Option<([Point<Px<View>>; 4], UvBox)> {
    let [tl, tr, br, bl] = corners;
    let upright = tl.y == tr.y && tl.x == bl.x && tl.x < br.x && tl.y < br.y;
    if !upright {
        return Some((corners, UvBox::WHOLE));
    }
    let quad = GlyphQuad {
        x: tl.x,
        y: tl.y,
        width: br.x - tl.x,
        height: br.y - tl.y,
        uv: UvBox::WHOLE,
    };
    let quad = trimmed(quad, clip)?;
    Some((quad_corners(quad)?, quad.uv))
}

/// The part of `mesh` inside `clip` (`CANVAS-091`). A mesh that lies whole
/// inside comes back as it is, so a path that meets no edge costs one pass
/// over its vertices.
pub(super) fn trimmed_mesh(mesh: Mesh, clip: Option<Rect>) -> Mesh {
    let Some(clip) = clip else {
        return mesh;
    };
    let edges = Edges {
        left: Px::new(clip.x0 as f32),
        top: Px::new(clip.y0 as f32),
        right: Px::new(clip.x1 as f32),
        bottom: Px::new(clip.y1 as f32),
    };
    if mesh.vertices.iter().all(|at| edges.hold(*at)) {
        return mesh;
    }
    let mut kept = Mesh::new();
    for triangle in mesh.indices.as_chunks::<3>().0 {
        let corners = triangle.iter().filter_map(|&at| {
            // The tessellator writes no index past its own vertices.
            mesh.vertices.get(usize::try_from(at).ok()?).copied()
        });
        let part = edges.cut(corners.collect());
        let base = kept.vertices.len() as u32;
        // A triangle cut by a rectangle is convex: a fan covers it.
        for next in 2..part.len() as u32 {
            kept.indices.extend([base, base + next - 1, base + next]);
        }
        if part.len() > 2 {
            kept.vertices.extend(part);
        }
    }
    kept
}

/// The four edges of a clip, in the pixels of the vertices.
#[derive(Clone, Copy)]
struct Edges {
    left: Px<View>,
    top: Px<View>,
    right: Px<View>,
    bottom: Px<View>,
}

impl Edges {
    fn hold(self, at: Point<Px<View>>) -> bool {
        at.x >= self.left && at.x <= self.right && at.y >= self.top && at.y <= self.bottom
    }

    /// The part of the convex polygon `corners` inside the four edges, one
    /// edge after the other (Sutherland and Hodgman).
    fn cut(self, corners: Vec<Point<Px<View>>>) -> Vec<Point<Px<View>>> {
        let across = |x: Px<View>| {
            move |a: Point<Px<View>>, b: Point<Px<View>>| {
                Point::new(x, a.y + (b.y - a.y) * ((x - a.x) / (b.x - a.x)))
            }
        };
        let down = |y: Px<View>| {
            move |a: Point<Px<View>>, b: Point<Px<View>>| {
                Point::new(a.x + (b.x - a.x) * ((y - a.y) / (b.y - a.y)), y)
            }
        };
        let part = cut_by(corners, |at| at.x >= self.left, across(self.left));
        let part = cut_by(part, |at| at.x <= self.right, across(self.right));
        let part = cut_by(part, |at| at.y >= self.top, down(self.top));
        cut_by(part, |at| at.y <= self.bottom, down(self.bottom))
    }
}

/// The part of the polygon `corners` that `inside` holds. `meet` is the point
/// where a side crosses the edge.
fn cut_by(
    corners: Vec<Point<Px<View>>>,
    inside: impl Fn(Point<Px<View>>) -> bool,
    meet: impl Fn(Point<Px<View>>, Point<Px<View>>) -> Point<Px<View>>,
) -> Vec<Point<Px<View>>> {
    let Some(mut before) = corners.last().copied() else {
        return corners;
    };
    let mut part = Vec::with_capacity(corners.len() + 1);
    for here in corners {
        if inside(before) != inside(here) {
            part.push(meet(before, here));
        }
        if inside(here) {
            part.push(here);
        }
        before = here;
    }
    part
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "trim_tests.rs"]
mod tests;
