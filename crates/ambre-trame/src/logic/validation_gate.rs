// ambre-trame/src/logic/validation_gate.rs
// The gate every local write path takes (`trame-cell-editing`, section 3).
//
// A typed write, an edit commit, a paste, a fill and a replace-all judge each
// value against the validations read once for the batch. A `ListRange` rule
// reads the values its range shows, once per batch and only when a value
// meets it.

use super::following::FollowingRange;
use super::protections::Protected;
use super::validations::{Validation, Verdict, hold_notice};
use super::*;
use crate::logic::formula::ACTIVE_SHEET;
use crate::logic::formula::functions::{range_cells, values_equal_ci};
use crate::logic::formula::types::{RangeDep, SheetQualifier};
use crate::message::{ValidationKind, ValidationOnInvalid, literal_of};
use std::cell::OnceCell;

/// The most cells the range of a `ListRange` rule covers (`TRAME-FEAT-086`).
/// A test reads every one of them, once per batch of writes.
pub(super) const LIST_RANGE_MAX_CELLS: u64 = 10_000;

/// The validations of one sheet and its ranges closed to this user, read
/// once for a batch of writes. The values of each list from a range are read
/// on first use.
pub(super) struct Gate {
    entries: Vec<Entry>,
    closed: Vec<Protected>,
}

/// One rule of a gate, with the values of its range once read.
struct Entry {
    rule: Validation,
    list: OnceCell<Vec<CellValue>>,
}

impl Gate {
    /// Leave out each rule that lies wholly in `block`. The rules of a block
    /// that moves go with it, and judge no cell it leaves or lands on.
    pub(super) fn leave_out(&mut self, block: CellRect) {
        self.entries
            .retain(|e| !super::formula::relocate::covers(block, e.rule.rect));
    }

    /// Whether no rule and no protection covers any cell, so every write
    /// passes.
    pub(super) fn is_open(&self) -> bool {
        self.entries.is_empty() && self.closed.is_empty()
    }

    /// Whether a rule covers a cell.
    pub(super) fn has_rules(&self) -> bool {
        !self.entries.is_empty()
    }

    /// The protection that closes a cell of `rect` to this user.
    pub(super) fn closing(&self, rect: CellRect) -> Option<&Protected> {
        self.closed.iter().find(|p| p.rect.overlaps(rect))
    }

    /// The entry whose rule covers `at`: the first in key order.
    fn covering(&self, at: CellPos) -> Option<&Entry> {
        self.entries.iter().find(|e| e.rule.rect.contains(at))
    }
}

impl TrameState {
    /// The gate of the active sheet.
    pub(super) fn gate(&self) -> Gate {
        self.gate_of(&self.active_sheet, &self.index)
    }

    /// The gate of `sheet`, its rules placed through `index`.
    pub(super) fn gate_of(&self, sheet: &Id<Sheet>, index: &SheetIndex) -> Gate {
        let entries = self
            .validations_of(sheet, index)
            .into_iter()
            .map(|rule| Entry {
                rule,
                list: OnceCell::new(),
            })
            .collect();
        Gate {
            entries,
            closed: self.closed_to_me(sheet, index),
        }
    }

    /// Judge a local write of `text` at `at` against the rule of `gate`
    /// that covers the cell (`TRAME-FEAT-020`, `TRAME-FEAT-021`). A cleared
    /// cell and a formula pass: the rule reads what the user types. A cell
    /// closed to this user takes no value at all (`TRAME-FEAT-048`).
    pub(super) fn judge(&self, gate: &Gate, at: CellPos, text: &str) -> Verdict {
        if let Some(by) = gate.closing(CellRect::cell(at)) {
            return Verdict::Closed(by.clone());
        }
        let Some(entry) = gate.covering(at) else {
            return Verdict::Pass;
        };
        if text.is_empty() || text.starts_with('=') || self.admits(entry, literal_of(text)) {
            return Verdict::Pass;
        }
        let rule = &entry.rule;
        match rule.on_invalid {
            ValidationOnInvalid::Reject => Verdict::Reject(rule.message_or_rule()),
            ValidationOnInvalid::Warn | ValidationOnInvalid::Info => Verdict::Warn(rule.notice()),
        }
    }

    /// The first rule of `gate` that covers `at` and refuses its literal
    /// `text`, whatever it does with a failure. A peer's write is judged so
    /// (`TRAME-FEAT-050`).
    pub(super) fn broken_rule<'g>(
        &self,
        gate: &'g Gate,
        at: CellPos,
        text: &str,
    ) -> Option<&'g Validation> {
        let entry = gate.covering(at)?;
        (!self.admits(entry, text)).then_some(&entry.rule)
    }

    /// Whether the rule of `entry` admits the literal `text`.
    fn admits(&self, entry: &Entry, text: &str) -> bool {
        match &entry.rule.kind {
            ValidationKind::ListRange { sheet, range } => {
                let values = entry.list.get_or_init(|| self.list_values(sheet, *range));
                list_admits(values, text)
            }
            _ => entry.rule.admits(text),
        }
    }

    /// Judge one cell of a paste, a fill or a replace-all, and say whether
    /// to write it. A `Reject` rule keeps the cell as it was and records the
    /// refusal (`TRAME-FEAT-081`). A `Warn` rule writes it, and the first
    /// warning of the batch is kept, before any notice of an `Info` rule
    /// (`TRAME-FEAT-082`).
    pub(super) fn pass_gate(&mut self, gate: &Gate, at: CellPos, text: &str) -> bool {
        if gate.is_open() {
            return true;
        }
        match self.judge(gate, at, text) {
            Verdict::Pass => true,
            Verdict::Warn(notice) => {
                hold_notice(&mut self.write_warning, at, notice);
                true
            }
            Verdict::Reject(message) => {
                self.write_refusals
                    .push(WriteRefusal::Invalid { at, message });
                false
            }
            Verdict::Closed(by) => {
                self.write_refusals.push(WriteRefusal::Protected { at, by });
                false
            }
        }
    }

    /// Whether `gate` lets this user write in every cell of `rect`. The
    /// refusal is recorded otherwise.
    pub(super) fn opens(&mut self, gate: &Gate, rect: CellRect) -> bool {
        let Some(by) = gate.closing(rect) else {
            return true;
        };
        self.write_refusals.push(WriteRefusal::Protected {
            at: rect.top_left,
            by: by.clone(),
        });
        false
    }

    /// The values the cells of `range` on `sheet` show, as the engine
    /// computes them, blanks left out (`TRAME-FEAT-084`).
    pub(super) fn list_values(&self, sheet: &Id<Sheet>, range: CellRect) -> Vec<CellValue> {
        let indices = self.engine_indices();
        let ctx = super::formula_ctx::TrameCtx {
            engine_sheet_by_name: &self.engine_sheet_by_name,
            engine_sheet_by_id: &self.engine_sheet_by_id,
            named: &self.named,
        };
        let value =
            self.engine
                .evaluate_detached(list_expr(sheet, range), ACTIVE_SHEET, &indices, &ctx);
        range_cells(&value)
            .filter(|v| !matches!(v, CellValue::Empty))
            .cloned()
            .collect()
    }

    /// The source a `ListRange` rule stores (`TRAME-FEAT-085`). `None` for a
    /// sheet no tab carries or a range past `LIST_RANGE_MAX_CELLS`
    /// (`TRAME-FEAT-086`).
    pub(super) fn list_source(&self, sheet: &Id<Sheet>, range: CellRect) -> Option<FollowingRange> {
        let cells = u64::from(range.row_count().get()) * u64::from(range.col_count().get());
        if cells > LIST_RANGE_MAX_CELLS {
            return None;
        }
        let lines = self.sheet_lines();
        Some(FollowingRange::on(sheet, range, lines.of(sheet, None)?))
    }

    /// Where the source of a `ListRange` rule stands today: its sheet and its
    /// range. `None` once a corner line is gone.
    pub(super) fn list_place(&self, source: &FollowingRange) -> Option<(Id<Sheet>, CellRect)> {
        let sheet = source.sheet()?;
        let range = source.place(self.sheet_lines().of(&sheet, None)?)?;
        Some((sheet, range))
    }
}

/// The reference to `range` on `sheet`, qualified by the sheet's id.
fn list_expr(sheet: &Id<Sheet>, range: CellRect) -> Expr {
    Expr::SheetRef {
        sheet: SheetQualifier::Id(sheet.clone()),
        inner: Box::new(Expr::Range(RangeDep::new(
            range.top_left.row,
            range.bottom_right.row,
            range.top_left.col,
            range.bottom_right.col,
        ))),
    }
}

/// Whether one of `values` equals the literal `text`: a number by value, a
/// text with its case folded, as a lookup matches.
fn list_admits(values: &[CellValue], text: &str) -> bool {
    let typed = match crate::logic::formula::types::finite_number(text) {
        Some(n) => CellValue::Number(n),
        None => CellValue::Text(text.to_owned()),
    };
    values.iter().any(|v| values_equal_ci(v, &typed))
}
