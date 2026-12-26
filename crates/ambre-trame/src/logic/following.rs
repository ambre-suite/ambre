//! A range that follows its cells (`trame-schema`, section 3). A defined name,
//! a protection, a validation, a conditional format and the source of a list
//! all store this form.
//!
//! The text is the reference a formula stores. Each corner names the row and
//! the column it stands on, so a line inserted or deleted elsewhere moves the
//! range with no write. A corner past the used range has no line, and stays a
//! position. A range over whole lines names them whole.
//!
//! What an edit of the lines makes of it:
//!
//! | edit | the range |
//! |---|---|
//! | an insert before it | shifts |
//! | an insert between two of its lines | widens |
//! | an insert after it | stays |
//! | a delete of an end | shrinks to the nearest line left |
//! | a delete of all its lines | is gone |
//! | a sort | keeps its rectangle |
//! | the move of one line | [`followed`](FollowingRange::followed) or [`carried`](FollowingRange::carried) says |

use ambre_core::index::Len;
use serde::{Deserialize, Serialize};

use super::formula::identity::{self, AxisEdit, LineEdit, Placement};
use super::formula::types::{Anchor, AxisSpan, Expr, RangeDep, SheetQualifier, SpanLines};
use super::*;

/// A range that follows its cells, as the document stores it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(in crate::logic) struct FollowingRange(String);

/// What an edit makes of a range.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::logic) enum Carried {
    Same,
    To(FollowingRange),
    /// Every line of the range went. Holds the reference that says so.
    Gone(FollowingRange),
}

impl FollowingRange {
    /// `rect` of the sheet that stores the range. A rectangle over whole lines
    /// names them whole, so no edit cuts its far end.
    pub(in crate::logic) fn over(rect: CellRect, index: &SheetIndex) -> Self {
        Self::of(&identity::bind(node(rect), &|_| Some(index)))
    }

    /// `rect` of `sheet`, laid out by `index`, for a range stored elsewhere.
    pub(in crate::logic) fn on(sheet: &Id<Sheet>, rect: CellRect, index: &SheetIndex) -> Self {
        let qualified = Expr::SheetRef {
            sheet: SheetQualifier::Id(sheet.clone()),
            inner: Box::new(node(rect)),
        };
        Self::of(&identity::bind(qualified, &|_| Some(index)))
    }

    /// The reference `expr`, already bound to its lines.
    pub(in crate::logic) fn of(expr: &Expr) -> Self {
        Self(render::render(expr))
    }

    /// The text the document holds. No reader trusts it: [`Self::place`]
    /// answers `None` for a text no build writes.
    pub(in crate::logic) fn read(text: &str) -> Self {
        Self(text.to_owned())
    }

    pub(in crate::logic) fn as_str(&self) -> &str {
        &self.0
    }

    /// Its reference, `None` for a text no build writes.
    pub(in crate::logic) fn reference(&self) -> Option<Expr> {
        parse_formula(&self.0).ok()
    }

    /// The sheet it names, `None` for a range of the sheet that stores it.
    pub(in crate::logic) fn sheet(&self) -> Option<Id<Sheet>> {
        match self.reference()? {
            Expr::SheetRef {
                sheet: SheetQualifier::Id(id),
                ..
            } => Some(id),
            _ => None,
        }
    }

    /// Where it stands in `index`, the layout of its sheet. It costs one parse
    /// and one lookup per corner.
    ///
    /// A corner names a deleted line when two peers edit at once: one deletes
    /// the line, and the other writes the range. That corner then stands on the
    /// nearest line left inside the range (`TRAME-410`), found by one walk of
    /// the axis. `None` when none is left, and for a text no build writes.
    pub(in crate::logic) fn place(&self, index: &SheetIndex) -> Option<CellRect> {
        let stored = match self.reference()? {
            Expr::SheetRef { inner, .. } => *inner,
            bare => bare,
        };
        let placed = match identity::unbind(stored.clone(), &|_| Some(index)) {
            Expr::Literal(_) => identity::unbind_shrunk(&stored, index)?,
            placed => placed,
        };
        match placed {
            Expr::Range(dep) => Some(CellRect::spanning(
                CellPos::new(dep.row_start, dep.col_start),
                CellPos::new(
                    dep.row_end.min(crate::LAST_ROW),
                    dep.col_end.min(crate::LAST_COL),
                ),
            )),
            Expr::CellRef(cell) => Some(CellRect::cell(CellPos::new(cell.row, cell.col))),
            Expr::AxisSpan(span) => Some(match span.lines {
                SpanLines::Cols { first, last } => CellRect::spanning(
                    CellPos::new(Pos::ZERO, first),
                    CellPos::new(crate::LAST_ROW, last),
                ),
                SpanLines::Rows { first, last } => CellRect::spanning(
                    CellPos::new(first, Pos::ZERO),
                    CellPos::new(last, crate::LAST_COL),
                ),
            }),
            _ => None,
        }
    }

    /// The range after `edit`, as a formula that reads it follows it: the move
    /// of a line keeps its rectangle (`TRAME-227`). `edited` says which
    /// qualifier names the edited sheet.
    pub(in crate::logic) fn carried(
        &self,
        edited: &impl Fn(Option<&SheetQualifier>) -> bool,
        old: &SheetIndex,
        new: &SheetIndex,
        edit: AxisEdit,
    ) -> Carried {
        let Some(reference) = self.reference() else {
            return Carried::Same;
        };
        match identity::reanchor(reference, edited, old, new, edit, Placement::Placed) {
            None => Carried::Same,
            Some(gone @ Expr::Literal(_)) => Carried::Gone(Self::of(&gone)),
            // A write that changes nothing would still race the write of a peer
            // who points the range elsewhere.
            Some(after) => match Self::of(&after) {
                after if after == *self => Carried::Same,
                after => Carried::To(after),
            },
        }
    }

    /// A range of the edited sheet after `edit`, as a rule laid over cells
    /// follows them. The move of a line takes the range along
    /// ([`Self::line_moved`]).
    pub(in crate::logic) fn followed(
        &self,
        old: &SheetIndex,
        new: &SheetIndex,
        edit: AxisEdit,
    ) -> Carried {
        // A corner a peer deleted settles on the line it stands on.
        let settled = match self.place(old) {
            Some(rect) if self.names_a_gone_line(old) => Self::over(rect, old),
            _ => self.clone(),
        };
        match settled.stepped(old, new, edit) {
            Carried::Same if settled != *self => Carried::To(settled),
            carried => carried,
        }
    }

    /// Whether a corner names a line `index` no longer shows.
    fn names_a_gone_line(&self, index: &SheetIndex) -> bool {
        self.reference().is_some_and(|reference| {
            matches!(
                identity::unbind(reference, &|_| Some(index)),
                Expr::Literal(_)
            )
        })
    }

    /// [`Self::followed`] for a range whose every corner shows.
    fn stepped(&self, old: &SheetIndex, new: &SheetIndex, edit: AxisEdit) -> Carried {
        match edit {
            AxisEdit::Rows(LineEdit::Move) => self.line_moved::<Row>(old, new),
            AxisEdit::Cols(LineEdit::Move) => self.line_moved::<Col>(old, new),
            // It keeps its rectangle, as a range of a formula does
            // (`TRAME-227`), and names the lines that now stand there.
            AxisEdit::Rows(LineEdit::Sort) | AxisEdit::Cols(LineEdit::Sort) => self
                .place(old)
                .map_or(Carried::Same, |rect| self.moved_to(rect, new)),
            _ => self.carried(&|_| true, old, new, edit),
        }
    }

    /// The range after the move of one line of the axis `L`.
    ///
    /// It keeps its lines when they still stand together, so a line moved past
    /// them shifts it. One line moved between them joins it. A line moved out
    /// of it scatters its lines, and the range keeps its rectangle.
    fn line_moved<L: SheetLine>(&self, old: &SheetIndex, new: &SheetIndex) -> Carried {
        let Some(rect) = self.place(old) else {
            return Carried::Same;
        };
        let (first, last) = L::bounds(rect);
        // The lines past the used range stay blank and in place.
        let Some(used) = L::len(old).last().filter(|used| *used >= first) else {
            return Carried::Same;
        };
        let lines = first.through(last.min(used));
        let stands = lines
            .into_iter()
            .filter_map(|at| L::pos_of_element(new, &L::element(old, at)?))
            .fold(None, |held: Option<(Pos<L>, Pos<L>)>, at| {
                Some(held.map_or((at, at), |(lo, hi)| (lo.min(at), hi.max(at))))
            });
        let kept = match stands {
            Some((lo, hi)) if lo.through(hi).len() <= lines.len() + Len::ONE => {
                (lo, if last > used { last } else { hi })
            }
            _ => (first, last),
        };
        self.moved_to(L::over(rect, kept.0, kept.1), new)
    }

    /// `rect` of `index` in place of this range.
    fn moved_to(&self, rect: CellRect, index: &SheetIndex) -> Carried {
        let after = Self::over(rect, index);
        if after == *self {
            Carried::Same
        } else {
            Carried::To(after)
        }
    }
}

/// The text the document holds.
impl From<FollowingRange> for LoroValue {
    fn from(range: FollowingRange) -> Self {
        range.0.into()
    }
}

/// The reference to `rect` in positions.
fn node(rect: CellRect) -> Expr {
    let (a, b) = (rect.top_left, rect.bottom_right);
    if a.row == Pos::ZERO && b.row >= crate::LAST_ROW {
        Expr::AxisSpan(AxisSpan::cols(
            (a.col, Anchor::Relative),
            (b.col, Anchor::Relative),
        ))
    } else if a.col == Pos::ZERO && b.col >= crate::LAST_COL {
        Expr::AxisSpan(AxisSpan::rows(
            (a.row, Anchor::Relative),
            (b.row, Anchor::Relative),
        ))
    } else {
        Expr::Range(RangeDep::new(a.row, b.row, a.col, b.col))
    }
}

/// The unit tests of the ranges that follow their cells.
#[cfg(test)]
#[path = "following_tests.rs"]
mod tests;
