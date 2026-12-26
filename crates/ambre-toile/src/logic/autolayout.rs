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
//! - **[`Sizing`]** says what gives way. `Fixed` keeps the frame and the
//!   children. `Hug` fits the frame to the children ([`fitted`]), except the
//!   width of a `Wrap`, which decides where a row breaks. `Fill` grows the
//!   children that can grow, equally, to consume the leftover main-axis space.
//!   It supersedes `SpaceBetween` when both are set (no leftover space remains
//!   to distribute).
//! - **Cross axis**: children keep their own cross size, and [`CrossAlign`]
//!   places them in the content box, or in their row for `Wrap`. A child larger
//!   than the box starts at its near edge.
//! - **Edge cases**: empty `children` -> empty `Vec`. When children overflow
//!   the box, distribution never produces negative spacing (clamped to `>= 0`),
//!   and the children simply extend past the box.

use kurbo::{Line, Point, Rect, Size};

// The auto-layout spec value types (`AutoLayout`, `Direction`, `Align`,
// `Sizing`) live in the message vocabulary (`crate::message`), so
// `ToileCommand::EditLayout` can carry them (mirrors `model.rs`).
// This module owns the pure `solve_layout` solver over them.
pub use crate::message::{Align, AutoLayout, CrossAlign, Direction, Padding, Sizing};

ambre_core::define_flag! {
    /// Whether `Fill` may give a child more room. A turned child, a group and a
    /// frame that fits its content keep their size.
    pub enum Growth {
        Kept,
        Free,
    }
}

/// One child, as the solver sees it: the room it takes, upright.
#[derive(Clone, Copy, Debug)]
pub struct Item {
    pub size: Size,
    pub growth: Growth,
}

impl From<Size> for Item {
    fn from(size: Size) -> Self {
        Self {
            size,
            growth: Growth::Free,
        }
    }
}

/// The box of `frame` less the padding: where the children go.
fn content_box(frame: Rect, pad: Padding) -> Rect {
    Rect::new(
        frame.x0 + pad.left.get(),
        frame.y0 + pad.top.get(),
        frame.x1 - pad.right.get(),
        frame.y1 - pad.bottom.get(),
    )
}

/// The size of a frame that fits `children` (`TOILE-FEAT-135`). A frame with
/// none keeps `own`, so it never closes on itself. A wrapping one keeps the
/// width of `own`, and its height follows the rows.
pub fn fitted(own: Size, layout: &AutoLayout, children: &[Item]) -> Size {
    if children.is_empty() {
        return own;
    }
    let pad = layout.padding;
    let around = Size::new(
        pad.left.get() + pad.right.get(),
        pad.top.get() + pad.bottom.get(),
    );
    let gaps = layout.gap.get() * (children.len() - 1) as f64;
    let sum = |of: fn(Size) -> f64| children.iter().map(|c| of(c.size)).sum::<f64>();
    let most = |of: fn(Size) -> f64| children.iter().map(|c| of(c.size)).fold(0.0, f64::max);
    let inner = match layout.direction {
        Direction::Horizontal => Size::new(sum(|s| s.width) + gaps, most(|s| s.height)),
        Direction::Vertical => Size::new(most(|s| s.width), sum(|s| s.height) + gaps),
        Direction::Wrap => {
            let frame = Rect::from_origin_size((0.0, 0.0), own);
            let rows = solve_layout(frame, layout, children)
                .into_iter()
                .map(|r| r.y1)
                .fold(0.0, f64::max);
            return Size::new(own.width, rows + pad.bottom.get());
        }
    };
    inner + around
}

/// Solve the auto-layout of `frame` for the given `children` (in
/// `children` order), returning one world-space [`Rect`] per child.
///
/// Pure and deterministic. See the module docs for the pinned semantics of each
/// [`Direction`] / [`Align`] / [`Sizing`] combination.
pub fn solve_layout(frame: Rect, layout: &AutoLayout, children: &[Item]) -> Vec<Rect> {
    if children.is_empty() {
        return Vec::new();
    }

    let content = content_box(frame, layout.padding);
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
fn solve_axis(content: Rect, layout: &AutoLayout, children: &[Item], axis: Axis) -> Vec<Rect> {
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

    // Main-axis size of each child: Fill shares the leftover equally between
    // the children that can grow, otherwise each keeps its own size.
    let total_gap = gap * (n.saturating_sub(1)) as f64;
    let intrinsic: f64 = children.iter().map(|c| main_of(c.size)).sum();
    let growing = children.iter().filter(|c| c.growth == Growth::Free).count();
    let extra = if fill && growing > 0 {
        (content_main - total_gap - intrinsic).max(0.0) / growing as f64
    } else {
        0.0
    };
    let main_sizes: Vec<f64> = children
        .iter()
        .map(|c| match c.growth {
            Growth::Free => main_of(c.size) + extra,
            Growth::Kept => main_of(c.size),
        })
        .collect();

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
        .map(|(child, main)| {
            // A child keeps its size across the direction, under Fill as well
            // (`TOILE-FEAT-103`).
            let cross = cross_of(child.size);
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
fn solve_wrap(content: Rect, layout: &AutoLayout, children: &[Item]) -> Vec<Rect> {
    // Partition the children into rows by greedy width packing. Indices are kept
    // so the flat output preserves `children` order.
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut row: Vec<usize> = Vec::new();
    let mut row_main = 0.0_f64;
    for (i, s) in children.iter().map(|c| c.size).enumerate() {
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
        let items: Vec<Item> = row
            .iter()
            .filter_map(|&i| children.get(i).copied())
            .collect();
        let row_height = items.iter().map(|c| c.size.height).fold(0.0_f64, f64::max);
        // Solve this row in a one-row-tall band.
        let band = Rect::new(content.x0, y, content.x1, y + row_height);
        let solved = solve_axis(band, layout, &items, Axis::X);
        for (&i, r) in row.iter().zip(solved) {
            if let Some(slot) = out.get_mut(i) {
                *slot = r;
            }
        }
        y += row_height + layout.gap.get();
    }
    out
}

/// The order in which a reader meets `boxes`: along a single direction, or row
/// by row for a `Wrap`. A frame takes it when its rule is born, so the
/// elements stay where the user sees them (`TOILE-FEAT-136`).
pub fn reading_order(direction: Direction, boxes: &[Rect]) -> Vec<usize> {
    let mut all: Vec<(usize, Rect)> = boxes.iter().copied().enumerate().collect();
    let by = |of: fn(&Rect) -> f64| {
        move |a: &(usize, Rect), b: &(usize, Rect)| of(&a.1).total_cmp(&of(&b.1))
    };
    match direction {
        Direction::Horizontal => all.sort_by(by(|r| r.center().x)),
        Direction::Vertical => all.sort_by(by(|r| r.center().y)),
        Direction::Wrap => {
            all.sort_by(by(|r| r.center().y));
            // A box opens a row when its middle lies below the first of the
            // row before.
            let mut from = 0;
            while let Some((_, first)) = all.get(from).copied() {
                let rest = all.get_mut(from..).unwrap_or_default();
                let row = rest
                    .iter()
                    .take_while(|(_, r)| r.center().y < first.y1)
                    .count()
                    .max(1);
                if let Some(row) = rest.get_mut(..row) {
                    row.sort_by(by(|r| r.center().x));
                }
                from += row;
            }
        }
    }
    all.into_iter().map(|(at, _)| at).collect()
}

/// The place among `boxes`, solved and in order, that a drop at `at` takes. It
/// is before the first one whose middle the drop has not passed
/// (`TOILE-FEAT-137`). Under a `Wrap` the row the drop lies in decides first.
pub fn slot_at(direction: Direction, boxes: &[Rect], at: Point) -> usize {
    match direction {
        Direction::Horizontal => boxes.iter().take_while(|r| r.center().x < at.x).count(),
        Direction::Vertical => boxes.iter().take_while(|r| r.center().y < at.y).count(),
        Direction::Wrap => {
            let mut row = 0..0;
            while row.end < boxes.len() {
                row = row.end..row_end(boxes, row.end);
                let cells = boxes.get(row.clone()).unwrap_or_default();
                if row.end == boxes.len() || cells.iter().any(|r| at.y < r.y1) {
                    let passed = cells.iter().take_while(|r| r.center().x < at.x).count();
                    return row.start + passed;
                }
            }
            0
        }
    }
}

/// The index past the row of a `Wrap` that starts at `from`: a row ends where
/// the next box no longer lies to the right.
fn row_end(boxes: &[Rect], from: usize) -> usize {
    let rest = boxes.get(from..).unwrap_or_default();
    let more = rest
        .iter()
        .zip(rest.iter().skip(1))
        .take_while(|(a, b)| b.x0 >= a.x1)
        .count();
    (from + more + 1).min(boxes.len())
}

/// The bar that marks the place `slot` among `boxes` in `frame`, across the
/// direction (`TOILE-UI-582`). It has no thickness: the surface gives it one.
pub fn slot_bar(frame: Rect, layout: &AutoLayout, boxes: &[Rect], slot: usize) -> Line {
    let content = content_box(frame, layout.padding);
    let vertical = layout.direction == Direction::Vertical;
    // Read along x: a column is turned, then turned back.
    let turn = |r: Rect| {
        if vertical {
            Rect::new(r.y0, r.x0, r.y1, r.x1)
        } else {
            r
        }
    };
    let half = layout.gap.get() / 2.0;
    let row = if layout.direction == Direction::Wrap {
        let mut row = 0..row_end(boxes, 0);
        while row.end < boxes.len() && slot > row.end {
            row = row.end..row_end(boxes, row.end);
        }
        row
    } else {
        0..boxes.len()
    };
    let before = slot.checked_sub(1).filter(|i| *i >= row.start);
    let before = before.and_then(|i| boxes.get(i)).copied().map(turn);
    let after = boxes
        .get(slot)
        .filter(|_| slot < row.end)
        .copied()
        .map(turn);
    let at = match (before, after) {
        (Some(a), Some(b)) => (a.x1 + b.x0) / 2.0,
        (Some(a), None) => a.x1 + half,
        (None, Some(b)) => b.x0 - half,
        (None, None) => turn(content).x0,
    };
    let span = boxes
        .get(row)
        .unwrap_or_default()
        .iter()
        .copied()
        .reduce(|a, b| a.union(b))
        .map_or(turn(content), turn);
    if vertical {
        Line::new((span.y0, at), (span.y1, at))
    } else {
        Line::new((at, span.y0), (at, span.y1))
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "autolayout_tests.rs"]
mod tests;
