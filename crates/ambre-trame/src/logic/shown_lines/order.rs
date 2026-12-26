//! The lines of one sheet in one order, by their ids, and where a position or
//! a rectangle of that order stands now.

use super::runs;
use crate::logic::SheetIndex;
use crate::logic::document::{Line, Uid};
use crate::logic::edit_anchor::end_of;
use ambre_bus::{CellPos, CellRect, Col, Row};
use ambre_core::index::{IdxVec, Pos, Span};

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

    /// This order, read on `index`.
    pub(in crate::logic) fn on<'a>(&'a self, index: &'a SheetIndex) -> OrderNow<'a> {
        OrderNow {
            rows: AxisNow::new(&self.rows, index),
            cols: AxisNow::new(&self.cols, index),
        }
    }
}

/// An earlier order, read on the lines of now.
#[derive(Clone, Copy)]
pub(in crate::logic) struct OrderNow<'a> {
    pub(super) rows: AxisNow<'a, Row>,
    pub(super) cols: AxisNow<'a, Col>,
}

impl OrderNow<'_> {
    /// Where the cell at `at` of the order stands.
    pub(in crate::logic) fn cell(&self, at: CellPos) -> Option<CellPos> {
        Some(CellPos::new(
            self.rows.line(at.row)?,
            self.cols.line(at.col)?,
        ))
    }

    /// Where the rectangle `rect` of the order stands, or `None` when its lines
    /// are no longer the same unbroken run.
    pub(super) fn rect(&self, rect: CellRect) -> Option<CellRect> {
        let rows = self.rows.span(rect.rows(), crate::LAST_ROW)?;
        let cols = self.cols.span(rect.cols(), crate::LAST_COL)?;
        Some(CellRect::spanning(
            CellPos::new(rows.0, cols.0),
            CellPos::new(rows.1, cols.1),
        ))
    }
}

/// One axis of an earlier order, read on the lines of now.
#[derive(Clone, Copy)]
pub(super) struct AxisNow<'a, L: Line> {
    order: &'a IdxVec<L, Uid>,
    index: &'a SheetIndex,
    /// Where the lines past the used range start now, or `None` once the last
    /// line is gone: nobody can tell then where they went. Read once, since a
    /// command can name many cells there.
    past: Option<Pos<L>>,
}

impl<'a, L: Line> AxisNow<'a, L> {
    fn new(order: &'a IdxVec<L, Uid>, index: &'a SheetIndex) -> Self {
        let gone = order
            .iter()
            .last()
            .is_some_and(|last| L::pos(index, last).is_none());
        Self {
            order,
            index,
            past: (!gone).then(|| end_of(order, index)),
        }
    }

    /// Where the line at `pos` of the order stands, or `None` when it is gone.
    pub(super) fn line(&self, pos: Pos<L>) -> Option<Pos<L>> {
        match self.order.get(pos) {
            Some(uid) => L::pos(self.index, uid),
            None => Some(self.past? + pos.len_from(self.order.len().as_end())),
        }
    }

    /// The first and the last line of `lines`, a span of the order. A span over
    /// the whole axis stays the whole axis, whatever lines it holds.
    fn span(&self, lines: Span<L>, end: Pos<L>) -> Option<(Pos<L>, Pos<L>)> {
        let last = lines.last()?;
        if lines.start == Pos::ZERO && last >= end {
            return Some((lines.start, last));
        }
        let first = self.line(lines.start)?;
        // Past the used range the lines follow each other, so one is enough.
        let read = last.min(self.order.len().as_end()).max(lines.start);
        for pos in lines.start.through(read) {
            if self.line(pos)? != first + pos.len_from(lines.start) {
                return None;
            }
        }
        Some((first, first + last.len_from(lines.start)))
    }
}
