//! The point conversion of the view, and the destination of a fill drag
//! (`trame-autofill`).

use crate::{CellPos, CellRect, Col, MergeSpan, Row};
use ambre_core::index::Len;

/// The grid's logical `point` as a canvas point. The grid walks its
/// geometry in f64; the canvas reads the pointer in f32.
pub(super) fn view_point(
    point: ambre_draw::Point,
) -> ambre_core::Point<ambre_core::Px<ambre_core::View>> {
    ambre_core::Point::new(
        ambre_core::Px::<ambre_core::View>::new(point.x as f32),
        ambre_core::Px::<ambre_core::View>::new(point.y as f32),
    )
}

/// Compute the autofill destination rectangle from the source selection `src`
/// and the cell `at` under the dragged handle (`trame-autofill`). The fill
/// handle locks to a single axis: whichever direction the pointer extends
/// farthest from the source wins, and the destination always contains the
/// source.
///
/// `block` is the source's fill granularity. A plain cell source is
/// [`MergeSpan::CELL`], and the destination tracks the pointer cell exactly. A
/// merged-cell source carries its block size so the extension snaps to whole
/// blocks (Excel behaviour). A 2x1 merge fills two rows at a time.
pub(super) fn fill_dest(src: CellRect, at: CellPos, block: MergeSpan) -> CellRect {
    let (first, last) = (src.top_left, src.bottom_right);
    let (bh, bw) = (block.rows.get().max(1), block.cols.get().max(1));
    // Extent the pointer reaches beyond the source on each axis.
    let drow = at.row.len_from(last.row).max(first.row.len_from(at.row));
    let dcol = at.col.len_from(last.col).max(first.col.len_from(at.col));
    // Whole blocks of `size` lines covering `reach` lines.
    let snap = |reach: u32, size: u32| reach.div_ceil(size).saturating_mul(size);
    if drow.get() >= dcol.get() {
        // Vertical fill: extend rows toward the pointer, snapped to whole blocks.
        if at.row > last.row {
            let grow = Len::<Row>::new(snap(at.row.len_from(last.row).get(), bh));
            CellRect {
                bottom_right: CellPos::new(last.row + grow, last.col),
                ..src
            }
        } else if at.row < first.row {
            let grow = Len::<Row>::new(snap(first.row.len_from(at.row).get(), bh));
            CellRect {
                top_left: CellPos::new(first.row - grow, first.col),
                ..src
            }
        } else {
            src
        }
    } else {
        // Horizontal fill: extend columns, snapped to whole blocks.
        if at.col > last.col {
            let grow = Len::<Col>::new(snap(at.col.len_from(last.col).get(), bw));
            CellRect {
                bottom_right: CellPos::new(last.row, last.col + grow),
                ..src
            }
        } else if at.col < first.col {
            let grow = Len::<Col>::new(snap(first.col.len_from(at.col).get(), bw));
            CellRect {
                top_left: CellPos::new(first.row, first.col - grow),
                ..src
            }
        } else {
            src
        }
    }
}
