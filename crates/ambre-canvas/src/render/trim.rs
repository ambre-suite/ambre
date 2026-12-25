//! Where a textured quad lands once the clip trimmed it: a glyph and a
//! picture take one path.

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

/// The unit tests of this module.
#[cfg(test)]
#[path = "trim_tests.rs"]
mod tests;
