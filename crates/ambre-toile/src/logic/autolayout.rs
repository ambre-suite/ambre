//! Auto-layout constraint solver (`toile-auto-layout`).
//!
//! A **frame** can carry an [`AutoLayout`] spec so its children are positioned by
//! this solver rather than by absolute coordinates (the Figma model). The **spec is
//! CRDT**: one key per field in the frame element map, shared design intent (see `state::autolayout`). The **solved positions are
//! derived, never persisted**, like connector geometry (`toile-connectors`).
//! Persisting solved positions is the rejected alternative: redundant derived state
//! that could desync from the spec.
//!
//! This module is **pure and deterministic**. Given the frame rect, the layout spec
//! and the children sizes (in `children` LoroMovableList order), it returns one
//! [`kurbo::Rect`] per child. Determinism is mandatory: every peer derives
//! identical positions from identical CRDT state. It runs at derivation on every
//! child edit, so it stays allocation-light for the < 1 ms / 200-child budget.
//!
//! ## Semantics (pinned; the spec leaves the fine details to the solver)
//!
//! - **Content box** = `frame` inset by `padding`, one length a side.
//!   Children lay out inside it; the origin is the content-box top-left.
//! - **Main axis** = X for [`Direction::Horizontal`] / [`Direction::Wrap`],
//!   Y for [`Direction::Vertical`]. The **cross axis** is the other one.
//! - **`gap`** = space between consecutive children on the main axis (and between
//!   rows for `Wrap`).
//! - **[`Align`]** distributes children along the **main axis** in the free
//!   space. `Start` packs at the start, `Center` centers the packed block and
//!   `End` packs at the end. `SpaceBetween` pins first/last to the edges and
//!   splits the remaining space evenly between them (falls back to `Start` for
//!   a run of `< 2` children).
//! - **[`Sizing`]** governs the **main-axis** child extent. `Fixed` / `Hug`
//!   keep each child's own size. From the solver's view Hug == Fixed, since
//!   the frame rect is an input, not something the solver grows. `Fill` grows
//!   children equally to consume the leftover main-axis space, and stretches
//!   them to the content-box extent on the cross axis. `Fill` supersedes
//!   `SpaceBetween` when both are set (no leftover space remains to
//!   distribute).
//! - **Cross axis**: children keep their own cross size, and [`CrossAlign`]
//!   places them in the content box, or in their row for `Wrap`. A child larger
//!   than the box starts at its near edge. `Fill` also stretches the cross size
//!   to the content box.
//! - **Edge cases**: empty `children` -> empty `Vec`. When children overflow
//!   the box, distribution never produces negative spacing (clamped to `>= 0`),
//!   and the children simply extend past the box.

use kurbo::{Rect, Size};

// The auto-layout spec value types (`AutoLayout`, `Direction`, `Align`,
// `Sizing`) live in the message vocabulary (`crate::message`), so
// `ToileCommand::SetAutoLayout` can carry them (mirrors `model.rs`).
// This module owns the pure `solve_layout` solver over them.
pub use crate::message::{Align, AutoLayout, CrossAlign, Direction, Padding, Sizing};

/// Solve the auto-layout of `frame` for the given `children` sizes (in
/// `children` order), returning one world-space [`Rect`] per child.
///
/// Pure and deterministic. See the module docs for the pinned semantics of each
/// [`Direction`] / [`Align`] / [`Sizing`] combination.
pub fn solve_layout(frame: Rect, layout: &AutoLayout, children: &[Size]) -> Vec<Rect> {
    if children.is_empty() {
        return Vec::new();
    }

    // Content box: the frame inset by the padding.
    let pad = layout.padding;
    let content = Rect::new(
        frame.x0 + pad.left.get(),
        frame.y0 + pad.top.get(),
        frame.x1 - pad.right.get(),
        frame.y1 - pad.bottom.get(),
    );

    match layout.direction {
        Direction::Horizontal => solve_axis(content, layout, children, Axis::X),
        Direction::Vertical => solve_axis(content, layout, children, Axis::Y),
        Direction::Wrap => solve_wrap(content, layout, children),
    }
}

/// The main axis of a single-line layout.
#[derive(Clone, Copy, PartialEq)]
enum Axis {
    X,
    Y,
}

/// Lay out a single run of `children` along `axis` inside `content`. Shared by
/// [`Direction::Horizontal`] / [`Direction::Vertical`] and by each `Wrap` row
/// (with a per-row `content` band).
fn solve_axis(content: Rect, layout: &AutoLayout, children: &[Size], axis: Axis) -> Vec<Rect> {
    // Main / cross extents of a child size, and of the content box.
    let main_of = |s: Size| match axis {
        Axis::X => s.width,
        Axis::Y => s.height,
    };
    let cross_of = |s: Size| match axis {
        Axis::X => s.height,
        Axis::Y => s.width,
    };
    let (content_main, content_cross) = match axis {
        Axis::X => (content.width(), content.height()),
        Axis::Y => (content.height(), content.width()),
    };

    let n = children.len();
    let fill = layout.sizing == Sizing::Fill;
    // The gap in the float kurbo lays the rects out in.
    let gap = layout.gap.get();

    // Main-axis size of each child: Fill shares the leftover equally, otherwise
    // each keeps its own size.
    let total_gap = gap * (n.saturating_sub(1)) as f64;
    let main_sizes: Vec<f64> = if fill {
        let intrinsic: f64 = children.iter().map(|s| main_of(*s)).sum();
        let leftover = (content_main - total_gap - intrinsic).max(0.0);
        let extra = leftover / n as f64;
        children.iter().map(|s| main_of(*s) + extra).collect()
    } else {
        children.iter().map(|s| main_of(*s)).collect()
    };

    // Main-axis start offset and inter-child spacing, from the alignment. Fill
    // consumes all leftover, so its distribution is always packed from the start.
    let used: f64 = main_sizes.iter().sum::<f64>() + total_gap;
    let free = (content_main - used).max(0.0);
    let (mut cursor, spacing) = if fill {
        (0.0, gap)
    } else {
        match layout.align {
            Align::Start => (0.0, gap),
            Align::Center => (free / 2.0, gap),
            Align::End => (free, gap),
            Align::SpaceBetween => {
                if n < 2 {
                    (0.0, gap)
                } else {
                    // First at start, last at end: spread the free space across
                    // the (n - 1) interior gaps, on top of the base gap.
                    (0.0, gap + free / (n - 1) as f64)
                }
            }
        }
    };

    children
        .iter()
        .zip(main_sizes)
        .map(|(size, main)| {
            // Fill stretches a child across, but never shrinks it below its
            // own cross size (`TOILE-FEAT-045`).
            let cross = if fill {
                content_cross.max(cross_of(*size))
            } else {
                cross_of(*size)
            };
            let room = (content_cross - cross).max(0.0);
            let across = match layout.cross {
                CrossAlign::Start => 0.0,
                CrossAlign::Center => room / 2.0,
                CrossAlign::End => room,
            };
            let rect = match axis {
                Axis::X => Rect::from_origin_size(
                    (content.x0 + cursor, content.y0 + across),
                    (main, cross),
                ),
                Axis::Y => Rect::from_origin_size(
                    (content.x0 + across, content.y0 + cursor),
                    (cross, main),
                ),
            };
            cursor += main + spacing;
            rect
        })
        .collect()
}

/// Horizontal wrapping flow: pack children left-to-right, breaking to a new
/// row when the next child would overflow the content width. Rows stack
/// top-to-bottom separated by `gap`; each row's band height is its tallest child,
/// and [`Align`] applies per row on the main axis.
fn solve_wrap(content: Rect, layout: &AutoLayout, children: &[Size]) -> Vec<Rect> {
    // Partition the children into rows by greedy width packing. Indices are kept
    // so the flat output preserves `children` order.
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut row: Vec<usize> = Vec::new();
    let mut row_main = 0.0_f64;
    for (i, s) in children.iter().enumerate() {
        let next = if row.is_empty() {
            s.width
        } else {
            row_main + layout.gap.get() + s.width
        };
        if !row.is_empty() && next > content.width() {
            rows.push(std::mem::take(&mut row));
            row_main = s.width;
        } else {
            row_main = next;
        }
        row.push(i);
    }
    if !row.is_empty() {
        rows.push(row);
    }

    let mut out = vec![Rect::ZERO; children.len()];
    let mut y = content.y0;
    for row in rows {
        let row_sizes: Vec<Size> = row
            .iter()
            .filter_map(|&i| children.get(i).copied())
            .collect();
        let row_height = row_sizes.iter().map(|s| s.height).fold(0.0_f64, f64::max);
        // Solve this row in a one-row-tall band; Fill stretches to that band.
        let band = Rect::new(content.x0, y, content.x1, y + row_height);
        let solved = solve_axis(band, layout, &row_sizes, Axis::X);
        for (&i, r) in row.iter().zip(solved) {
            if let Some(slot) = out.get_mut(i) {
                *slot = r;
            }
        }
        y += row_height + layout.gap.get();
    }
    out
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "autolayout_tests.rs"]
mod tests;
