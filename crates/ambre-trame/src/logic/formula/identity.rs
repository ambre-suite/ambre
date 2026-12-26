//! The stored form of a reference (`TRAME-228`).
//!
//! A user types positions: `=A2`. The document keeps the lines at those
//! positions when the formula was written: `={row_uid|col_uid}`. So an insert,
//! a delete or a peer's concurrent edit cannot move the reference off its cell.
//! Three rewrites of the AST carry a formula between the two forms:
//!
//! - [`bind`] turns each position into the line now at it, before a write;
//! - [`unbind`] turns each line back into its position, for the editor and the
//!   engine. A line that no longer exists reads `#REF!` (`TRAME-008`);
//! - [`reanchor`] follows a structural edit: a range keeps its rectangle of
//!   positions through a sort, widens on an insert and shrinks on a delete.
//!
//! A position past the used range names no line, and stays a position
//! (`TRAME-006`). Each rewrite takes the host's answer for "which sheet index
//! does this reference read": `None` for the formula's own sheet, else its
//! qualifier. A sheet the host cannot index is left untouched.

use ambre_bus::{Col, Row};
use ambre_core::index::Len;
use ambre_core::index::Pos;

use crate::logic::document::{Element, Line, SheetIndex, Side};

use super::types::{
    Anchor, Anchors, AxisSpan, CellValue, EngineSheet, Expr, FormulaError, RangeDep,
    SheetQualifier, SpanLines, StoredAxis, StoredCell,
};

/// Where the formula a [`reanchor`] reads sits. It decides what a reference to
/// a line the sheet lacks becomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    /// On a cell: the reference freezes into `#REF!` (`TRAME-277`).
    Placed,
    /// Under a removed line: the reference stays as it is, since both lines may
    /// come back (`TRAME-382`).
    Unplaced,
}

/// The structural edit a [`reanchor`] follows on one axis, in positions of the
/// old layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEdit<L: Line> {
    /// `n` lines inserted before position `at`.
    Insert { at: Pos<L>, n: Len<L> },
    /// The `n` lines from position `at` removed.
    Delete { at: Pos<L>, n: Len<L> },
    /// The lines permuted, with none added or removed: a sort or a move.
    Sort,
    /// One line, taken from its place and put at another.
    Move,
}

/// A structural edit and the axis it changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisEdit {
    Rows(LineEdit<Row>),
    Cols(LineEdit<Col>),
}

/// Rewrite every reference of `expr` through `f`, which receives the reference
/// node and its qualifier. A qualified reference that `f` turns into an error
/// drops its qualifier, so the text renders as `#REF!` rather than `#s1!#REF!`.
fn map_refs(expr: Expr, f: &dyn Fn(Option<&SheetQualifier>, Expr) -> Expr) -> Expr {
    map_nodes(expr, &|sheet, node| {
        let after = f(sheet.as_ref(), node);
        match (sheet, after) {
            (None, after) | (Some(_), after @ Expr::Literal(_)) => after,
            (Some(sheet), inner) => Expr::SheetRef {
                sheet,
                inner: Box::new(inner),
            },
        }
    })
}

/// Replace every reference of `expr`, its qualifier included, by what `f`
/// makes of the two. One walk serves every rewrite: a copy per caller weighed
/// 5 KB in the Main instance.
pub(super) fn map_nodes(expr: Expr, f: &dyn Fn(Option<SheetQualifier>, Expr) -> Expr) -> Expr {
    match expr {
        node @ (Expr::CellRef(_)
        | Expr::Range(_)
        | Expr::AxisSpan(_)
        | Expr::StoredCell(_)
        | Expr::StoredRange(..)) => f(None, node),
        Expr::SheetRef { sheet, inner } => f(Some(sheet), *inner),
        Expr::BinOp { kind, lhs, rhs } => Expr::BinOp {
            kind,
            lhs: Box::new(map_nodes(*lhs, f)),
            rhs: Box::new(map_nodes(*rhs, f)),
        },
        Expr::UnaryOp { kind, operand } => Expr::UnaryOp {
            kind,
            operand: Box::new(map_nodes(*operand, f)),
        },
        Expr::FnCall { name, args } => Expr::FnCall {
            name,
            args: args.into_iter().map(|a| map_nodes(a, f)).collect(),
        },
        leaf => leaf,
    }
}

/// The two corners of a reference node, or `None` for a node that is not one.
pub(super) fn corners(node: &Expr) -> Option<(StoredCell, StoredCell)> {
    match node {
        Expr::CellRef(r) => Some((StoredCell::at(*r), StoredCell::at(*r))),
        Expr::Range(r) => {
            let (start, end) = r.corners();
            Some((StoredCell::at(start), StoredCell::at(end)))
        }
        Expr::AxisSpan(s) => Some(match s.lines {
            SpanLines::Cols { first, last } => {
                let corner = |col, anchor| StoredCell {
                    row: StoredAxis::Whole,
                    col: StoredAxis::At(col),
                    anchors: Anchors {
                        col: anchor,
                        ..Anchors::NONE
                    },
                };
                (corner(first, s.first_anchor), corner(last, s.last_anchor))
            }
            SpanLines::Rows { first, last } => {
                let corner = |row, anchor| StoredCell {
                    row: StoredAxis::At(row),
                    col: StoredAxis::Whole,
                    anchors: Anchors {
                        row: anchor,
                        ..Anchors::NONE
                    },
                };
                (corner(first, s.first_anchor), corner(last, s.last_anchor))
            }
        }),
        Expr::StoredCell(c) => Some((*c, *c)),
        Expr::StoredRange(a, b) => Some((*a, *b)),
        _ => None,
    }
}

/// The range of whole lines two corners name, when neither names a line.
fn span_of(start: StoredCell, end: StoredCell) -> Option<AxisSpan> {
    use StoredAxis::{At, Whole};
    match (start.row, start.col, end.row, end.col) {
        (Whole, At(a), Whole, At(b)) => {
            Some(AxisSpan::cols((a, start.anchors.col), (b, end.anchors.col)))
        }
        (At(a), Whole, At(b), Whole) => {
            Some(AxisSpan::rows((a, start.anchors.row), (b, end.anchors.row)))
        }
        _ => None,
    }
}

/// The node for a cell or a range in stored form, plain `A1` or `A:C` when no
/// axis names a line.
pub(super) fn stored_node(start: StoredCell, end: StoredCell, shape: NodeShape) -> Expr {
    if shape == NodeShape::Single {
        return match start.as_position() {
            Some(at) => Expr::CellRef(at),
            None => Expr::StoredCell(start),
        };
    }
    match (start.as_position(), end.as_position()) {
        (Some(a), Some(b)) => Expr::Range(RangeDep::between(a, b)),
        _ => span_of(start, end).map_or(Expr::StoredRange(start, end), Expr::AxisSpan),
    }
}

/// Whether a reference node names one cell or a range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NodeShape {
    Single,
    Range,
}

pub(super) fn shape_of(node: &Expr) -> NodeShape {
    if matches!(node, Expr::CellRef(_) | Expr::StoredCell(_)) {
        NodeShape::Single
    } else {
        NodeShape::Range
    }
}

pub(super) fn broken() -> Expr {
    Expr::Literal(CellValue::Error(FormulaError::BrokenRef))
}

/// One axis of a stored cell, read and written by its position type.
pub(super) trait CellAxis: Line {
    /// The axis a structural edit of this one leaves in place.
    type Other: CellAxis;
    fn get(cell: &StoredCell) -> StoredAxis<Pos<Self>>;
    fn set(cell: &mut StoredCell, value: StoredAxis<Pos<Self>>);
    fn anchor(cell: &mut StoredCell) -> &mut Anchor;
}

impl CellAxis for Row {
    type Other = Col;
    fn get(cell: &StoredCell) -> StoredAxis<Pos<Self>> {
        cell.row
    }
    fn set(cell: &mut StoredCell, value: StoredAxis<Pos<Self>>) {
        cell.row = value;
    }
    fn anchor(cell: &mut StoredCell) -> &mut Anchor {
        &mut cell.anchors.row
    }
}

impl CellAxis for Col {
    type Other = Row;
    fn get(cell: &StoredCell) -> StoredAxis<Pos<Self>> {
        cell.col
    }
    fn set(cell: &mut StoredCell, value: StoredAxis<Pos<Self>>) {
        cell.col = value;
    }
    fn anchor(cell: &mut StoredCell) -> &mut Anchor {
        &mut cell.anchors.col
    }
}

/// The visible element of the line at `pos`, or the position itself past the
/// used range.
pub(super) fn bind_at<L: Line>(index: &SheetIndex, pos: Pos<L>) -> StoredAxis<Pos<L>> {
    L::element(index, pos).map_or(StoredAxis::At(pos), StoredAxis::Line)
}

/// The position of a stored axis, `None` for a line that is gone. The whole
/// axis has no single position, so it is `None` too.
pub(super) fn position<L: Line>(index: &SheetIndex, axis: StoredAxis<Pos<L>>) -> Option<Pos<L>> {
    match axis {
        StoredAxis::Line(element) => L::pos_of_element(index, &element),
        StoredAxis::At(pos) => Some(pos),
        StoredAxis::Whole => None,
    }
}

/// A stored axis in today's layout: a line becomes its position, and `None`
/// once it is gone. A position and the whole axis stay as they are.
fn place<L: Line>(index: &SheetIndex, axis: StoredAxis<Pos<L>>) -> Option<StoredAxis<Pos<L>>> {
    match axis {
        StoredAxis::Line(element) => L::pos_of_element(index, &element).map(StoredAxis::At),
        other => Some(other),
    }
}

/// Whether axis `L` of `cell` names an element `index` no longer holds.
fn gone<L: CellAxis>(index: &SheetIndex, cell: &StoredCell) -> bool {
    match L::get(cell) {
        StoredAxis::Line(element) => L::pos_of_element(index, &element).is_none(),
        StoredAxis::At(_) | StoredAxis::Whole => false,
    }
}

/// Name each position of one axis of both corners by the line now at it.
fn bind_axis<L: CellAxis>(index: &SheetIndex, start: &mut StoredCell, end: &mut StoredCell) {
    for cell in [start, end] {
        if let StoredAxis::At(pos) = L::get(cell) {
            L::set(cell, bind_at(index, pos));
        }
    }
}

/// Name each position of `expr` by the line now at it (`TRAME-228`). A position
/// past the used range stays a position.
pub fn bind<'a>(
    expr: Expr,
    index_of: &dyn Fn(Option<&SheetQualifier>) -> Option<&'a SheetIndex>,
) -> Expr {
    map_refs(expr, &|q, node| {
        let (Some(index), Some((mut start, mut end))) = (index_of(q), corners(&node)) else {
            return node;
        };
        bind_axis::<Row>(index, &mut start, &mut end);
        bind_axis::<Col>(index, &mut start, &mut end);
        stored_node(start, end, shape_of(&node))
    })
}

/// Turn each line of `expr` back into its position. A reference naming a line
/// that is gone reads `#REF!` (`TRAME-008`).
pub fn unbind<'a>(
    expr: Expr,
    index_of: &dyn Fn(Option<&SheetQualifier>) -> Option<&'a SheetIndex>,
) -> Expr {
    map_refs(expr, &|q, node| {
        if !matches!(node, Expr::StoredCell(_) | Expr::StoredRange(..)) {
            return node;
        }
        let (Some(index), Some((start, end))) = (index_of(q), corners(&node)) else {
            return node;
        };
        let at = |c: StoredCell| {
            Some(StoredCell {
                row: place(index, c.row)?,
                col: place(index, c.col)?,
                ..c
            })
        };
        let (Some(a), Some(b)) = (at(start), at(end)) else {
            return broken();
        };
        stored_node(a, b, shape_of(&node))
    })
}

/// The reference `node`, of one sheet laid out by `index`, in positions. Each
/// corner on a deleted line takes the nearest line left inside the range.
/// `None` when none is left, and for a node that is no range.
pub fn unbind_shrunk(node: &Expr, index: &SheetIndex) -> Option<Expr> {
    let (mut start, mut end) = corners(node)?;
    if shape_of(node) == NodeShape::Single {
        return None;
    }
    shrink_axis::<Row>(index, &mut start, &mut end)?;
    shrink_axis::<Col>(index, &mut start, &mut end)?;
    Some(stored_node(start, end, NodeShape::Range))
}

/// [`unbind_shrunk`] on one axis.
fn shrink_axis<L: CellAxis>(
    index: &SheetIndex,
    start: &mut StoredCell,
    end: &mut StoredCell,
) -> Option<()> {
    if L::get(start) == StoredAxis::Whole {
        return Some(());
    }
    let near = |axis, side| match axis {
        StoredAxis::Line(element) => L::nearest(index, &element, side),
        StoredAxis::At(pos) => Some(pos),
        StoredAxis::Whole => None,
    };
    let first = near(L::get(start), Side::After)?;
    let last = near(L::get(end), Side::Before)?;
    if first > last {
        return None;
    }
    L::set(start, StoredAxis::At(first));
    L::set(end, StoredAxis::At(last));
    Some(())
}

/// One cell a formula names by its two lines. It holds the engine sheet the
/// cell sits on, and the element of each line as the stored text names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NamedCell {
    pub sheet: Pos<EngineSheet>,
    pub row: Element,
    pub col: Element,
}

impl NamedCell {
    /// Whether `index`, the layout of the cell's sheet, still places both
    /// lines on the elements the text names. A compile of the text then binds
    /// the cell to the same two uids (`TRAME-300`).
    pub fn placed_in(&self, index: &SheetIndex) -> bool {
        Row::pos_of_element(index, &self.row).is_some()
            && Col::pos_of_element(index, &self.col).is_some()
    }
}

/// The cells `expr` names, when a structural edit can change `expr`, its
/// compiled form or its value only through the cells it reads. `None`
/// otherwise.
///
/// That holds when each reference of `expr` names a cell by two lines that
/// `index_of` still holds, and `expr` calls neither `ROW` nor `COLUMN`. Such a
/// formula follows its cells. [`reanchor`] rewrites it only when one of those
/// lines goes, and its value moves only when a cell it reads does. Anything
/// else reads positions. That covers a range, a whole-line span, a position
/// past the used range, a defined name, its own position and a line already
/// gone. A structural edit re-reads each of those (`TRAME-280`).
///
/// `index_of` answers the engine sheet a qualifier reads, with its layout.
pub fn lines_it_names<'a>(
    expr: &Expr,
    index_of: &impl Fn(Option<&SheetQualifier>) -> Option<(Pos<EngineSheet>, &'a SheetIndex)>,
) -> Option<Vec<NamedCell>> {
    let mut named = Vec::new();
    follows_on(expr, None, index_of, &mut named).then_some(named)
}

/// [`lines_it_names`] under the qualifier `q` of the enclosing reference,
/// each cell named pushed onto `named`.
fn follows_on<'a>(
    expr: &Expr,
    q: Option<&SheetQualifier>,
    index_of: &impl Fn(Option<&SheetQualifier>) -> Option<(Pos<EngineSheet>, &'a SheetIndex)>,
    named: &mut Vec<NamedCell>,
) -> bool {
    match expr {
        Expr::Literal(_) => true,
        Expr::StoredCell(cell) => match (cell.row, cell.col, index_of(q)) {
            (StoredAxis::Line(row), StoredAxis::Line(col), Some((sheet, index))) => {
                let cell = NamedCell { sheet, row, col };
                named.push(cell);
                cell.placed_in(index)
            }
            _ => false,
        },
        Expr::SheetRef { sheet, inner } => follows_on(inner, Some(sheet), index_of, named),
        Expr::BinOp { lhs, rhs, .. } => {
            follows_on(lhs, q, index_of, named) && follows_on(rhs, q, index_of, named)
        }
        Expr::UnaryOp { operand, .. } => follows_on(operand, q, index_of, named),
        Expr::FnCall { name, args } => {
            !matches!(name.as_str(), "ROW" | "COLUMN")
                && args.iter().all(|a| follows_on(a, q, index_of, named))
        }
        Expr::CellRef(_)
        | Expr::Range(_)
        | Expr::StoredRange(..)
        | Expr::AxisSpan(_)
        | Expr::Name(_) => false,
    }
}

/// Carry the references of `expr` that read the edited sheet across one
/// structural edit, from the `old` layout to the `new` one.
///
/// A cell keeps naming its line, so it follows that line. It reads `#REF!` once
/// the line is gone. A position inside the old used range is bound to its line
/// first. A position past the used range moves as the lines before it do.
///
/// A range is a rectangle of positions. Through a reorder each corner is
/// re-anchored to the line now at its position (`TRAME-227`). Through an insert
/// each corner keeps its line, so lines inserted inside it widen it
/// (`TRAME-171`). Through a delete a removed corner moves to the nearest line
/// left inside it, and a range with none left reads `#REF!`.
///
/// A reference to a line the new layout lacks is frozen into a literal
/// `#REF!`. No element of a deleted line then stays in the text (`TRAME-277`).
/// A formula that places on no cell keeps it instead (`TRAME-382`).
///
/// Returns `None` when no reference moved, so the walk renders and writes
/// nothing for the formula (`TRAME-277`).
pub fn reanchor(
    expr: Expr,
    edited: &impl Fn(Option<&SheetQualifier>) -> bool,
    old: &SheetIndex,
    new: &SheetIndex,
    edit: AxisEdit,
    placement: Placement,
) -> Option<Expr> {
    let moved = std::cell::Cell::new(Moved::No);
    let after = match edit {
        AxisEdit::Rows(edit) => reanchor_on(expr, edited, old, new, edit, placement, &moved),
        AxisEdit::Cols(edit) => reanchor_on(expr, edited, old, new, edit, placement, &moved),
    };
    (moved.get() == Moved::Yes).then_some(after)
}

/// Whether a walk changed a reference of the formula it read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Moved {
    No,
    Yes,
}

/// Whether `before` and `after` name the same reference, by kind and corners.
fn same_reference(before: &Expr, after: &Expr) -> bool {
    std::mem::discriminant(before) == std::mem::discriminant(after)
        && corners(before) == corners(after)
}

/// The side a removed position moves to, to its nearest survivor.
#[derive(Clone, Copy)]
enum Survivor {
    /// The first survivor past the removed lines.
    After,
    /// The last survivor before the removed lines.
    Before,
}

/// Where a position of the old layout sits in the new one. A removed one moves
/// to the nearest survivor on the side `side` names.
fn moved<L: Line>(edit: LineEdit<L>, pos: Pos<L>, side: Survivor) -> Option<Pos<L>> {
    match edit {
        LineEdit::Sort | LineEdit::Move => Some(pos),
        LineEdit::Insert { at, n } => Some(if pos >= at { pos + n } else { pos }),
        LineEdit::Delete { at, n } if pos >= at + n => pos.checked_sub(n),
        LineEdit::Delete { at, .. } if pos >= at => match side {
            Survivor::After => Some(at),
            Survivor::Before => at.prev(),
        },
        LineEdit::Delete { .. } => Some(pos),
    }
}

/// [`reanchor`] on the axis whose positions are `P`.
fn reanchor_on<L: CellAxis>(
    expr: Expr,
    edited: &impl Fn(Option<&SheetQualifier>) -> bool,
    old: &SheetIndex,
    new: &SheetIndex,
    edit: LineEdit<L>,
    placement: Placement,
    moved: &std::cell::Cell<Moved>,
) -> Expr {
    map_refs(expr, &|q, node| {
        let before = node.clone();
        let after = reanchor_node(q, node, edited, old, new, edit);
        // A reference node turns into a literal only where it freezes.
        if placement == Placement::Unplaced && matches!(after, Expr::Literal(_)) {
            return before;
        }
        if !same_reference(&before, &after) {
            moved.set(Moved::Yes);
        }
        after
    })
}

/// [`reanchor_on`] for one reference node.
fn reanchor_node<L: CellAxis>(
    q: Option<&SheetQualifier>,
    node: Expr,
    edited: &impl Fn(Option<&SheetQualifier>) -> bool,
    old: &SheetIndex,
    new: &SheetIndex,
    edit: LineEdit<L>,
) -> Expr {
    {
        if !edited(q) {
            return node;
        }
        let Some((mut start, mut end)) = corners(&node) else {
            return node;
        };
        // A reference to a line the new layout lacks freezes into a literal
        // `#REF!`: the deleted line, or one a concurrent delete removed. A
        // formula then holds no element of a deleted line (`TRAME-277`).
        if [start, end].iter().any(|c| gone::<L::Other>(new, c)) {
            return broken();
        }
        if shape_of(&node) == NodeShape::Single {
            if gone::<L>(new, &start) {
                return broken();
            }
            let next = match L::get(&start) {
                // A line follows itself.
                StoredAxis::Line(_) | StoredAxis::Whole => return node,
                StoredAxis::At(pos) if pos < L::len(old).as_end() => bind_at(old, pos),
                StoredAxis::At(pos) => match moved(edit, pos, Survivor::After) {
                    Some(to) => StoredAxis::At(to),
                    None => return broken(),
                },
            };
            L::set(&mut start, next);
            return stored_node(start, end, NodeShape::Single);
        }
        // A range of whole lines on the edited axis keeps covering them all.
        if L::get(&start) == StoredAxis::Whole {
            return node;
        }
        let (Some(a), Some(b)) = (position(old, L::get(&start)), position(old, L::get(&end)))
        else {
            // A corner whose line was gone before this edit freezes too.
            return broken();
        };
        // The corners change places when a peer's edit crossed them, and each
        // takes its anchor along.
        if a > b {
            std::mem::swap(L::anchor(&mut start), L::anchor(&mut end));
        }
        let (lo, hi) = (a.min(b), a.max(b));
        let (Some(lo), Some(hi)) = (
            moved(edit, lo, Survivor::After),
            moved(edit, hi, Survivor::Before),
        ) else {
            return broken();
        };
        if lo > hi {
            return broken();
        }
        let encode = |pos: Pos<L>| {
            if pos < L::len(new).as_end() {
                bind_at(new, pos)
            } else {
                StoredAxis::At(pos)
            }
        };
        L::set(&mut start, encode(lo));
        L::set(&mut end, encode(hi));
        stored_node(start, end, NodeShape::Range)
    }
}

/// The unit tests of the identity module.
#[cfg(test)]
#[path = "identity_tests.rs"]
mod tests;
