//! The lines of one sheet in one order, by their ids, and where a position or
//! a rectangle of that order stands now.

use super::runs;
use crate::logic::SheetIndex;
use crate::logic::document::{Line, Uid};
use crate::logic::edit_anchor::Pin;
use ambre_bus::{CellPos, CellRect, Col, Row};
use ambre_core::index::{IdxVec, Pos};

/// The lines of one sheet, in one order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::logic) struct LineOrder {
    pub(super) rows: IdxVec<Row, Uid>,
    pub(super) cols: IdxVec<Col, Uid>,
}

impl LineOrder {
    pub(super) fn of(index: &SheetIndex) -> Self {
        Self {
            rows: index.rows().lines().clone(),
            cols: index.cols().lines().clone(),
        }
    }

    /// Whether an own edit that took the document from `before` to `after`
    /// only added lines past those of this order. Each position of the order
    /// then still names the line it named.
    pub(super) fn outlives(&self, before: &Self, after: &Self) -> bool {
        let last = |held: Option<Pos<Row>>| held.and_then(|pos| self.rows.get(pos));
        let end = |held: Option<Pos<Col>>| held.and_then(|pos| self.cols.get(pos));
        runs::grown_at_end(&before.rows, &after.rows)
            && runs::grown_at_end(&before.cols, &after.cols)
            && last(self.rows.len().last()) == before.rows.iter().last()
            && end(self.cols.len().last()) == before.cols.iter().last()
    }

    /// Where the cell at `at` of this order stands on `index`.
    pub(in crate::logic) fn cell(&self, index: &SheetIndex, at: CellPos) -> Option<CellPos> {
        Some(CellPos::new(
            line(&self.rows, index, at.row)?,
            line(&self.cols, index, at.col)?,
        ))
    }

    /// Where the rectangle `rect` of this order stands on `index`, or `None`
    /// when its lines are no longer the same unbroken run.
    pub(super) fn rect(&self, index: &SheetIndex, rect: CellRect) -> Option<CellRect> {
        let rows = span(&self.rows, index, rect.rows(), crate::LAST_ROW)?;
        let cols = span(&self.cols, index, rect.cols(), crate::LAST_COL)?;
        Some(CellRect::spanning(
            CellPos::new(rows.0, cols.0),
            CellPos::new(rows.1, cols.1),
        ))
    }
}

/// Where the line at `pos` of `order` stands on `index`, or `None` when it is
/// gone. A position past the used range follows the last line. Once that line
/// is gone, nobody can tell where the position went.
pub(super) fn line<L: Line>(
    order: &IdxVec<L, Uid>,
    index: &SheetIndex,
    pos: Pos<L>,
) -> Option<Pos<L>> {
    let last = order.len().last().filter(|last| pos > *last);
    if let Some(uid) = last.and_then(|last| order.get(last)) {
        L::pos(index, uid)?;
    }
    Pin::of(order, pos).locate(index)
}

/// The first and the last line of `lines`, a span of `order`, on `index`. A
/// span over the whole axis stays the whole axis, whatever lines it holds.
fn span<L: Line>(
    order: &IdxVec<L, Uid>,
    index: &SheetIndex,
    lines: ambre_core::index::Span<L>,
    end: Pos<L>,
) -> Option<(Pos<L>, Pos<L>)> {
    let last = lines.last()?;
    if lines.start == Pos::ZERO && last >= end {
        return Some((lines.start, last));
    }
    let first = line(order, index, lines.start)?;
    // Past the used range the lines follow the last one, so one is enough.
    let read = last.min(order.len().as_end()).max(lines.start);
    for pos in lines.start.through(read) {
        if line(order, index, pos)? != first + pos.len_from(lines.start) {
            return None;
        }
    }
    Some((first, first + last.len_from(lines.start)))
}
