//! Align and distribute a selection (`toile-elements section 1.7`).
//!
//! This module is **pure and deterministic**: it takes the boxes of the selected
//! nodes, in selection order, and returns one translation per box. It never reads
//! the document and never writes it. The handler
//! (`state::elements::align_elements`) owns the boxes it feeds in and the
//! registers it writes, so the geometry can be tested without a CRDT.
//!
//! ## Semantics (pinned; the spec fixes the intent, not the arithmetic)
//!
//! - The **reference** is the union of the boxes handed in, never the viewport
//!   and never a frame. Aligning left puts every box on the left edge of what is
//!   selected, so the selection as a whole never moves.
//! - An **alignment** moves on one axis and leaves the other untouched.
//! - A **distribution** pins the two extreme boxes and spreads the ones between
//!   them so the gaps between consecutive boxes are equal. That is edge to
//!   edge, not centre to centre (see `toile-elements section 5`). The extremes
//!   are the boxes with the smallest and largest near edge, in the order fed
//!   in.
//! - **Fewer than two boxes** align to nothing, and **fewer than three** have
//!   nothing to distribute. Both answer all-zero translations, and the handler
//!   reads that as "write nothing".
//! - A selection whose boxes **overlap** (their extents exceed the span) yields
//!   a negative gap rather than pushing an extreme. Pinning the extremes is
//!   what makes the operation idempotent, and a user who overlaps three shapes
//!   gets an even overlap.

use ambre_core::{Board, Px};
use kurbo::{Rect, Vec2};

pub use crate::message::AlignOp;

/// One translation per input box, in the order fed in.
///
/// The returned vector always has `boxes.len()` entries; a box the operation
/// leaves alone gets [`Vec2::ZERO`]. See the module docs for the pinned
/// semantics of each [`AlignOp`].
pub fn align_deltas(boxes: &[Rect], op: AlignOp) -> Vec<Vec2> {
    let zero = vec![Vec2::ZERO; boxes.len()];
    let Some((first, rest)) = boxes.split_first().filter(|(_, rest)| !rest.is_empty()) else {
        return zero;
    };
    let union = rest.iter().fold(*first, |union, b| union.union(*b));
    match op {
        AlignOp::Left => shift(boxes, |b| Vec2::new(union.x0 - b.x0, 0.0)),
        AlignOp::HCenter => shift(boxes, |b| Vec2::new(union.center().x - b.center().x, 0.0)),
        AlignOp::Right => shift(boxes, |b| Vec2::new(union.x1 - b.x1, 0.0)),
        AlignOp::Top => shift(boxes, |b| Vec2::new(0.0, union.y0 - b.y0)),
        AlignOp::VCenter => shift(boxes, |b| Vec2::new(0.0, union.center().y - b.center().y)),
        AlignOp::Bottom => shift(boxes, |b| Vec2::new(0.0, union.y1 - b.y1)),
        AlignOp::DistributeH => distribute(boxes, union, Axis::Horizontal),
        AlignOp::DistributeV => distribute(boxes, union, Axis::Vertical),
    }
}

/// The axis a distribution works on.
#[derive(Clone, Copy)]
enum Axis {
    Horizontal,
    Vertical,
}

impl Axis {
    /// The near edge of a board box along the axis.
    fn near(self, r: &Rect) -> Px<Board> {
        Px::<Board>::new(match self {
            Self::Horizontal => r.x0,
            Self::Vertical => r.y0,
        })
    }

    /// The extent of a board box along the axis.
    fn extent(self, r: &Rect) -> Px<Board> {
        Px::<Board>::new(match self {
            Self::Horizontal => r.width(),
            Self::Vertical => r.height(),
        })
    }

    /// The translation that moves `d` along the axis and not at all across it.
    fn delta(self, d: Px<Board>) -> Vec2 {
        match self {
            Self::Horizontal => Vec2::new(d.get(), 0.0),
            Self::Vertical => Vec2::new(0.0, d.get()),
        }
    }
}

fn shift(boxes: &[Rect], delta: impl Fn(&Rect) -> Vec2) -> Vec<Vec2> {
    boxes.iter().map(delta).collect()
}

/// Pin the extremes and equalize the gaps between the boxes in between.
fn distribute(boxes: &[Rect], union: Rect, axis: Axis) -> Vec<Vec2> {
    if boxes.len() < 3 {
        return vec![Vec2::ZERO; boxes.len()];
    }
    // Selection order is not paint order and not screen order. Sort by near
    // edge so the walk lays the boxes out left to right (top to bottom).
    // Keep the original index to answer in the order fed in.
    let mut order: Vec<(usize, &Rect)> = boxes.iter().enumerate().collect();
    order.sort_by(|(_, a), (_, b)| {
        axis.near(a)
            .partial_cmp(&axis.near(b))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let span = axis.extent(&union);
    let occupied: Px<Board> = boxes.iter().map(|b| axis.extent(b)).sum();
    // A selection is far below 2^53 boxes, so the count is exact as a float.
    let gap = (span - occupied) / (boxes.len() - 1) as f64;

    let mut out = vec![Vec2::ZERO; boxes.len()];
    let mut cursor = order
        .first()
        .map_or(Px::<Board>::ZERO, |(_, b)| axis.near(b));
    for (i, b) in order {
        if let Some(slot) = out.get_mut(i) {
            *slot = axis.delta(cursor - axis.near(b));
        }
        cursor += axis.extent(b) + gap;
    }
    out
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "align_tests.rs"]
mod tests;
