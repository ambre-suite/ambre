//! The references a moved block carries along (`TRAME-391`).
//!
//! A cut and its paste move a block of cells. [`relocate`] rewrites one
//! formula for that move, wherever the formula sits:
//!
//! - a reference wholly inside the block follows it, `$` or not;
//! - a reference outside it stays on the cells it read, from a formula that
//!   moved as from any other;
//! - a reference wholly under the paste reads `#REF!`, unless it followed;
//! - a range whose end moved along it, or went under the paste, changes that
//!   end (`fate`).

use std::cell::Cell;

use ambre_bus::{CellPos, CellRect, Col, MergeSpan, Row};
use ambre_core::id::{Id, Sheet};
use ambre_core::index::{Delta, Len, Pos};

use super::closing::Closing;
use super::identity::{
    CellAxis, NodeShape, bind_at, broken, corners, map_nodes, position, shape_of, stored_node,
};
use super::types::{Anchor, Expr, SheetQualifier, StoredAxis, StoredCell};
use crate::logic::document::{Line, SheetIndex};

/// A block of cells moved from one place to another, in positions.
#[derive(Debug, Clone, Copy)]
pub struct Relocation<'a> {
    pub from_sheet: &'a Id<Sheet>,
    pub from: CellRect,
    pub to_sheet: &'a Id<Sheet>,
    /// The same extent as `from`, inside the grid.
    pub to: CellRect,
    /// The layout of `to_sheet` once it holds the lines the block lands on.
    pub to_index: &'a SheetIndex,
    /// The rows of `from` that close over those that go. `to` is then `from`.
    pub closing: Option<&'a Closing>,
}

impl Relocation<'_> {
    fn by_rows(&self) -> Delta<Row> {
        self.to.top_left.row - self.from.top_left.row
    }

    fn by_cols(&self) -> Delta<Col> {
        self.to.top_left.col - self.from.top_left.col
    }

    /// Where the cell at `at` of the block lands, `None` for one that goes.
    pub fn landing(&self, at: CellPos) -> Option<CellPos> {
        if let Some(closing) = self.closing {
            return Some(CellPos::new(closing.landing(at.row)?, at.col));
        }
        Some(CellPos::new(
            at.row.checked_offset(self.by_rows())?,
            at.col.checked_offset(self.by_cols())?,
        ))
    }
}

impl Relocation<'_> {
    /// Where `rect`, wholly in the block, lands.
    pub fn landing_block(&self, rect: CellRect) -> Option<CellRect> {
        if let Some(closing) = self.closing {
            let (first, last) = closing.run(rect.top_left.row, rect.bottom_right.row)?;
            return Some(CellRect::spanning(
                CellPos::new(first, rect.top_left.col),
                CellPos::new(last, rect.bottom_right.col),
            ));
        }
        let first = self.landing(rect.top_left)?;
        Some(CellRect::spanning(first, self.landing(rect.bottom_right)?))
    }

    /// Where a note on the cell at `at` of the block goes.
    pub fn note_landing(&self, at: CellPos) -> Option<CellPos> {
        match self.closing {
            Some(closing) => Some(CellPos::new(closing.joining(at.row)?, at.col)),
            None => self.landing(at),
        }
    }
}

/// Where a formula sits, and which cells its text stands for.
#[derive(Debug, Clone, Copy)]
pub struct Reader<'a> {
    /// The sheet a reference with no qualifier read before the move.
    /// `None` for a text whose references are all qualified.
    pub before: Option<&'a Id<Sheet>>,
    /// The sheet it reads after. It differs once the formula moved to another
    /// sheet: each reference that stays behind then takes a qualifier.
    pub after: Option<&'a Id<Sheet>>,
    /// The cells one text serves from its own on. A cell serves one. The
    /// operand of a rule serves the extent of the rule, and its relative axes
    /// move across it.
    pub serves: MergeSpan,
}

impl<'a> Reader<'a> {
    /// The formula of one cell, on `before` and then on `after`.
    pub fn cell(before: &'a Id<Sheet>, after: &'a Id<Sheet>) -> Self {
        Self {
            before: Some(before),
            after: Some(after),
            serves: MergeSpan::CELL,
        }
    }
}

/// What the move makes of one reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fate {
    /// It reads the cells it read.
    Stays,
    /// The paste wrote over every cell it read.
    Breaks,
    /// It reads this rectangle of the sheet the block lands on.
    Reads(CellRect),
}

/// The cells one reference reads, before the move.
struct Read<'a> {
    sheet: &'a Id<Sheet>,
    /// The cells its text names.
    named: CellRect,
    /// The cells it reads for every cell its text serves.
    served: CellRect,
    rows: Extent,
    cols: Extent,
    shape: NodeShape,
}

/// Whether a reference names the lines it reads on one axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Extent {
    Named,
    /// The whole axis, `A:C`. It has no end a move could take.
    Whole,
}

/// The first and the last line of a run, both included.
type Run<L> = (Pos<L>, Pos<L>);

/// Whether `outer` holds every line of `inner`.
fn holds<L: Line>(outer: Run<L>, inner: Run<L>) -> bool {
    outer.0 <= inner.0 && inner.1 <= outer.1
}

fn rows_of(rect: CellRect) -> Run<Row> {
    (rect.top_left.row, rect.bottom_right.row)
}

fn cols_of(rect: CellRect) -> Run<Col> {
    (rect.top_left.col, rect.bottom_right.col)
}

/// Whether `outer` holds every cell of `inner`.
pub fn covers(outer: CellRect, inner: CellRect) -> bool {
    holds(rows_of(outer), rows_of(inner)) && holds(cols_of(outer), cols_of(inner))
}

/// What is left of `run` once `taken` goes from one end of it. `None` when
/// `taken` reaches no end, or all of it.
#[inline(never)]
fn without<L: Line>(run: Run<L>, taken: Run<L>) -> Option<Run<L>> {
    let (first, last) = (
        taken.0 <= run.0 && run.0 <= taken.1,
        taken.0 <= run.1 && run.1 <= taken.1,
    );
    match (first, last) {
        (true, false) => Some((taken.1.next(), run.1)),
        (false, true) => Some((run.0, taken.0.prev()?)),
        _ => None,
    }
}

/// `run` once the end `taken` holds moved by `by`: the smallest run that
/// reads both what stayed and what moved. So no value the range read leaves
/// it (`TRAME-384`).
#[inline(never)]
fn carried<L: Line>(run: Run<L>, taken: Run<L>, by: Delta<L>) -> Option<Run<L>> {
    let rest = without(run, taken)?;
    let first = run.0.max(taken.0).checked_offset(by)?;
    let last = run.1.min(taken.1).checked_offset(by)?;
    Some((rest.0.min(first), rest.1.max(last)))
}

/// What the move makes of the reference that reads `read`. The block wins
/// over the paste: a cell that moved and is written over follows.
fn fate(read: &Read<'_>, by: &Relocation<'_>) -> Fate {
    if let Some(closing) = by.closing {
        return closed(read, by, closing);
    }
    let from_here = read.sheet == by.from_sheet;
    let to_here = read.sheet == by.to_sheet;
    if from_here && covers(by.from, read.served) {
        // It lies wholly in the block and lands with it.
        let ends = (
            by.landing(read.named.top_left),
            by.landing(read.named.bottom_right),
        );
        let (Some(first), Some(last)) = ends else {
            return Fate::Stays;
        };
        return Fate::Reads(CellRect::spanning(first, last));
    }
    let meets_source = from_here && by.from.overlaps(read.served);
    if !meets_source && to_here && covers(by.to, read.served) {
        return Fate::Breaks;
    }
    if read.shape == NodeShape::Single || read.served != read.named || !to_here {
        return Fate::Stays;
    }
    let (rows, cols) = (rows_of(read.named), cols_of(read.named));
    let (new_rows, new_cols) = if meets_source {
        // The end moves along the range, and only whole.
        let along_rows = by.by_cols() == Delta::<Col>::ZERO && holds(cols_of(by.from), cols);
        let along_cols = by.by_rows() == Delta::<Row>::ZERO && holds(rows_of(by.from), rows);
        (
            along_rows.then(|| carried(rows, rows_of(by.from), by.by_rows())),
            along_cols.then(|| carried(cols, cols_of(by.from), by.by_cols())),
        )
    } else if by.to.overlaps(read.named) {
        (
            holds(cols_of(by.to), cols).then(|| without(rows, rows_of(by.to))),
            holds(rows_of(by.to), rows).then(|| without(cols, cols_of(by.to))),
        )
    } else {
        return Fate::Stays;
    };
    let new_rows = new_rows.flatten().filter(|_| read.rows == Extent::Named);
    let new_cols = new_cols.flatten().filter(|_| read.cols == Extent::Named);
    if new_rows.is_none() && new_cols.is_none() {
        return Fate::Stays;
    }
    let (rows, cols) = (new_rows.unwrap_or(rows), new_cols.unwrap_or(cols));
    let after = CellRect::spanning(CellPos::new(rows.0, cols.0), CellPos::new(rows.1, cols.1));
    if after == read.named {
        Fate::Stays
    } else {
        Fate::Reads(after)
    }
}

/// What is left of the reference that reads `read` once the rows of the block
/// close. One that reads past the columns of the block stays, as the cells
/// beside it do.
fn closed(read: &Read<'_>, by: &Relocation<'_>, closing: &Closing) -> Fate {
    let serves_one = read.served == read.named;
    if read.sheet != by.from_sheet
        || read.rows == Extent::Whole
        || !holds(cols_of(by.from), cols_of(read.served))
        || !by.from.overlaps(read.served)
        || !(serves_one || covers(by.from, read.served))
    {
        return Fate::Stays;
    }
    let served = rows_of(read.served);
    let Some((first, last)) = closing.run(served.0, served.1) else {
        return Fate::Breaks;
    };
    let last = if serves_one {
        last
    } else {
        first + rows_of(read.named).1.len_from(rows_of(read.named).0)
    };
    let cols = cols_of(read.named);
    let after = CellRect::spanning(CellPos::new(first, cols.0), CellPos::new(last, cols.1));
    if after == read.named {
        Fate::Stays
    } else {
        Fate::Reads(after)
    }
}

/// The lines two corners span on one axis: those the text names, then those
/// it reads for the `serves` lines it stands for. `None` once a line is gone.
#[inline(never)]
fn spanned<L: CellAxis>(
    index: &SheetIndex,
    corners: (&StoredCell, &StoredCell),
    serves: Len<L>,
    last: Pos<L>,
) -> Option<(Run<L>, Run<L>, Extent)> {
    if L::get(corners.0) == StoredAxis::Whole {
        let all = (Pos::<L>::ZERO, last);
        return Some((all, all, Extent::Whole));
    }
    let mut ends = [corners.0, corners.1].map(|corner| {
        let at = position::<L>(index, L::get(corner))?;
        let mut corner = *corner;
        let reach = match L::anchor(&mut corner) {
            Anchor::Relative => at + serves.saturating_sub(Len::ONE),
            Anchor::Absolute => at,
        };
        Some((at, reach))
    });
    let (a, b) = (ends[0].take()?, ends[1].take()?);
    let named = (a.0.min(b.0), a.0.max(b.0));
    Some((named, (named.0, a.1.max(b.1)), Extent::Named))
}

/// Put one axis of both corners on `run` of the layout `to`, each with its
/// anchor. The corners change places when a peer's edit crossed them in
/// `from`, the layout they read.
#[inline(never)]
fn put<L: CellAxis>(
    (from, to): (&SheetIndex, &SheetIndex),
    start: &mut StoredCell,
    end: &mut StoredCell,
    run: Run<L>,
) {
    if L::get(start) == StoredAxis::Whole {
        return;
    }
    if position::<L>(from, L::get(start)) > position::<L>(from, L::get(end)) {
        std::mem::swap(L::anchor(start), L::anchor(end));
    }
    L::set(start, bind_at(to, run.0));
    L::set(end, bind_at(to, run.1));
}

/// A sheet a qualifier reads, with its layout.
type SheetRead<'i> = (&'i Id<Sheet>, &'i SheetIndex);

/// Rewrite the references of `expr`, the text `reader` places, for the move
/// `by`. `index_of` answers the sheet a qualifier reads, with its layout.
/// `None` when no reference changed, so the caller writes nothing.
pub fn relocate<'i>(
    expr: Expr,
    by: &Relocation<'_>,
    reader: Reader<'_>,
    index_of: &dyn Fn(Option<&SheetQualifier>) -> Option<SheetRead<'i>>,
) -> Option<Expr> {
    let changed = Cell::new(Changed::No);
    let after = map_nodes(expr, &|qualifier, node| {
        let Some((sheet, index)) = index_of(qualifier.as_ref()) else {
            return qualified(qualifier, node);
        };
        let (node, landed) = match relocate_node(&node, sheet, index, by, reader.serves) {
            None => (node, sheet),
            Some(Expr::Literal(broken)) => {
                changed.set(Changed::Yes);
                return Expr::Literal(broken);
            }
            Some(after) => {
                changed.set(Changed::Yes);
                (after, by.to_sheet)
            }
        };
        // A qualifier the user wrote stays while it names the right sheet.
        let keeps = match &qualifier {
            Some(_) => landed == sheet,
            None => reader.after == Some(landed),
        };
        if keeps {
            return qualified(qualifier, node);
        }
        changed.set(Changed::Yes);
        let qualifier = (reader.after != Some(landed)).then(|| SheetQualifier::Id(landed.clone()));
        qualified(qualifier, node)
    });
    (changed.get() == Changed::Yes).then_some(after)
}

/// Whether a walk changed a reference of the formula it read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Changed {
    No,
    Yes,
}

/// `node` under `qualifier`, bare with none.
fn qualified(qualifier: Option<SheetQualifier>, node: Expr) -> Expr {
    match qualifier {
        None => node,
        Some(sheet) => Expr::SheetRef {
            sheet,
            inner: Box::new(node),
        },
    }
}

/// What the move makes of the reference `node`, which reads `sheet`. `None`
/// when it stays. A changed one reads the sheet the block lands on, or is the
/// literal `#REF!`.
fn relocate_node(
    node: &Expr,
    sheet: &Id<Sheet>,
    index: &SheetIndex,
    by: &Relocation<'_>,
    serves: MergeSpan,
) -> Option<Expr> {
    // A move to and from other sheets costs this reference no placing.
    if sheet != by.from_sheet && sheet != by.to_sheet {
        return None;
    }
    let (mut start, mut end) = corners(node)?;
    let ends = (&start, &end);
    // A reference whose line is gone already reads `#REF!`.
    let (rows, served_rows, whole_rows) =
        spanned::<Row>(index, ends, serves.rows, crate::LAST_ROW)?;
    let (cols, served_cols, whole_cols) =
        spanned::<Col>(index, ends, serves.cols, crate::LAST_COL)?;
    let rect = |rows: Run<Row>, cols: Run<Col>| {
        CellRect::spanning(CellPos::new(rows.0, cols.0), CellPos::new(rows.1, cols.1))
    };
    let shape = shape_of(node);
    let read = Read {
        sheet,
        named: rect(rows, cols),
        served: rect(served_rows, served_cols),
        rows: whole_rows,
        cols: whole_cols,
        shape,
    };
    match fate(&read, by) {
        Fate::Stays => None,
        Fate::Breaks => Some(broken()),
        Fate::Reads(after) => {
            put::<Row>((index, by.to_index), &mut start, &mut end, rows_of(after));
            put::<Col>((index, by.to_index), &mut start, &mut end, cols_of(after));
            Some(stored_node(start, end, shape))
        }
    }
}

/// The unit tests of the relocation.
#[cfg(test)]
#[path = "relocate_tests.rs"]
mod tests;
