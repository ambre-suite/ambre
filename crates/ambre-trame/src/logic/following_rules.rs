//! The walk that carries the rules of the sheets across a structural edit:
//! the protections, the validations and the conditional formats
//! (`TRAME-407`, `TRAME-408`).
//!
//! Every write joins the step of the edit, uncommitted, so one undo takes back
//! both.

use loro::LoroValue;

use super::cells::SheetLines;
use super::cut::Mark;
use super::following::Carried;
use super::formula::identity::{self, AxisEdit, LineEdit, Placement};
use super::formula::shift::shift_expr;
use super::formula::types::SheetQualifier;
use super::structural::may_qualify;
use super::*;
use crate::CellRect;
use ambre_core::index::Delta;

/// One structural edit of the active sheet, between its two layouts.
#[derive(Clone, Copy)]
struct Step<'a> {
    edit: AxisEdit,
    old: &'a SheetIndex,
    new: &'a SheetIndex,
}

impl TrameState {
    /// Carry each rule that covers or reads the active sheet across `edit`.
    pub(super) fn reanchor_rules(&self, edit: AxisEdit, new: &SheetIndex) {
        let step = Step {
            edit,
            old: &self.index,
            new,
        };
        let lines = self.sheet_lines();
        self.reanchor_protections(edit, new);
        self.reanchor_floating(edit, new);
        self.reanchor_pivots(edit, new);
        for sheet in &self.sheets_by_idx {
            for root in [SheetRoot::Validations, SheetRoot::CondFormats] {
                let map = self.sheet_map(root, sheet);
                if map.is_empty() {
                    continue;
                }
                let LoroValue::Map(entries) = map.get_value() else {
                    continue;
                };
                // One edit writes the same operations on every run.
                let mut entries: Vec<_> = entries.iter().collect();
                entries.sort_unstable_by_key(|(key, _)| *key);
                for (key, value) in entries {
                    let Some(mark) = Mark::read(root, value) else {
                        continue;
                    };
                    match self.carried_mark(mark, sheet, step, &lines) {
                        After::Same => {}
                        After::Changed(mark) => {
                            if let Some(value) = mark.stored() {
                                let _ = map.insert(key, value);
                            }
                        }
                        After::Gone => {
                            let _ = map.delete(key);
                        }
                    }
                }
            }
        }
    }

    /// What `step` makes of `mark`, a rule of `sheet`.
    fn carried_mark(
        &self,
        mut mark: Mark,
        sheet: &Id<Sheet>,
        step: Step<'_>,
        lines: &SheetLines<'_>,
    ) -> After {
        let own = *sheet == self.active_sheet;
        let edited = |q: Option<&SheetQualifier>| match q {
            None => own,
            Some(q) => self.names_active(q),
        };
        let mut changed = false;
        let mut by = Rebase::NONE;
        if own && let Some(range) = mark.range_mut() {
            let before = range.place(step.old);
            match range.followed(step.old, step.new, step.edit) {
                Carried::Same => {}
                Carried::To(after) => {
                    *range = after;
                    changed = true;
                }
                Carried::Gone(_) => return After::Gone,
            }
            if let Some((before, after)) = before.zip(range.place(step.new)) {
                by = step.rebase(before, after);
            }
        }
        if let Some(source) = mark.source_mut() {
            // A source with no line left keeps its old text, which names no
            // cell: the rule comes back with the undo.
            if let Carried::To(after) = source.carried(&edited, step.old, step.new, step.edit) {
                *source = after;
                changed = true;
            }
        }
        for operand in mark.operands() {
            let Some(body) = operand.strip_prefix('=') else {
                continue;
            };
            if !own && !may_qualify(body) {
                continue;
            }
            let Ok(ast) = parse_formula(body) else {
                continue;
            };
            let after = if step.sorts() {
                // The rule keeps its rectangle, so its formula keeps the
                // positions it reads from there.
                let on = |index| move |q: Option<&SheetQualifier>| edited(q).then_some(index);
                let placed = identity::unbind(ast, &on(step.old));
                identity::bind(placed, &on(step.new))
            } else {
                let rebased = if by == Rebase::NONE {
                    ast
                } else {
                    let of = |q: Option<&SheetQualifier>| lines.of(sheet, q);
                    let shifted = shift_expr(identity::unbind(ast, &of), by.rows, by.cols);
                    identity::bind(shifted, &of)
                };
                identity::reanchor(
                    rebased.clone(),
                    &edited,
                    step.old,
                    step.new,
                    step.edit,
                    Placement::Placed,
                )
                .unwrap_or(rebased)
            };
            let after = format!("={}", render::render(&after));
            if after != *operand {
                *operand = after;
                changed = true;
            }
        }
        if changed {
            After::Changed(mark)
        } else {
            After::Same
        }
    }
}

/// What an edit makes of a rule.
enum After {
    Same,
    Changed(Mark),
    /// No cell of the rule is left.
    Gone,
}

/// How far the first cell of a rule stands, before the edit, from the cell its
/// formula was written at. A formula is written at the first cell of its rule.
/// A rule that loses that cell moves its formula to the next one left
/// (`TRAME-408`).
#[derive(Clone, Copy, PartialEq, Eq)]
struct Rebase {
    rows: Delta<Row>,
    cols: Delta<Col>,
}

impl Rebase {
    const NONE: Self = Self {
        rows: Delta::ZERO,
        cols: Delta::ZERO,
    };
}

impl Step<'_> {
    const fn sorts(self) -> bool {
        matches!(
            self.edit,
            AxisEdit::Rows(LineEdit::Sort) | AxisEdit::Cols(LineEdit::Sort)
        )
    }

    /// How far a rule over `before` moves its formula once it covers `after`.
    fn rebase(self, before: CellRect, after: CellRect) -> Rebase {
        let (from, to) = (before.top_left, after.top_left);
        match self.edit {
            AxisEdit::Rows(edit) => Rebase {
                rows: self.first_line::<Row>(edit, from.row, to.row) - from.row,
                ..Rebase::NONE
            },
            AxisEdit::Cols(edit) => Rebase {
                cols: self.first_line::<Col>(edit, from.col, to.col) - from.col,
                ..Rebase::NONE
            },
        }
    }

    /// Where the line now at `to`, the first one of a rule, stood before the
    /// edit. `from` was the first line of the rule.
    fn first_line<L: SheetLine>(self, edit: LineEdit<L>, from: Pos<L>, to: Pos<L>) -> Pos<L> {
        match edit {
            LineEdit::Delete { at, n } if from >= at && from < at + n => at + n,
            LineEdit::Move => L::element(self.new, to)
                .and_then(|line| L::pos_of_element(self.old, &line))
                .unwrap_or(from),
            LineEdit::Delete { .. } | LineEdit::Insert { .. } | LineEdit::Sort => from,
        }
    }
}
