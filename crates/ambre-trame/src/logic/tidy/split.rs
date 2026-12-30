//! The split of the texts of a column.

use ambre_core::Count;
use ambre_core::index::Len;
use ambre_xlsx::book::QUOTE_PREFIX;

use crate::logic::filter_views::refused;
use crate::logic::formula::text::CellText;
use crate::logic::formula::types::CellValue;
use crate::logic::validations::{Verdict, hold_notice};
use crate::logic::{TrameOutcome, TrameState};
use crate::message::{
    CellPos, CellRect, Col, PartOver, Separator, SplitPart, SplitView, Tidied, TrameEvent,
    TrameRefusal,
};

impl TrameState {
    /// The cells to split: the first column of the selection.
    pub(super) fn texts_to_split(&self) -> CellRect {
        let mut range = self.tidy_selection();
        range.bottom_right.col = range.top_left.col;
        range
    }

    /// The separator the texts of `range` hold most often. A space beside
    /// another separator is not counted.
    pub(super) fn likely_separator(&self, range: CellRect) -> Separator {
        let texts = self.texts_of(range);
        let held = |separator: Separator| -> usize {
            let count = |text: &String| cuts(text, separator).len().saturating_sub(1);
            texts.iter().map(|(_, text)| count(text)).sum()
        };
        let alone = |text: &String| {
            let others = |c: char| c != ' ' && Separator::ALL.iter().any(|s| s.as_char() == c);
            let pieces = text.split(others);
            pieces
                .map(|piece| cuts(piece, Separator::Space).len().saturating_sub(1))
                .sum::<usize>()
        };
        let mut best = (Separator::default(), 0);
        for separator in Separator::ALL {
            let count = match separator {
                Separator::Space => texts.iter().map(|(_, text)| alone(text)).sum(),
                _ => held(separator),
            };
            if count > best.1 {
                best = (separator, count);
            }
        }
        best.0
    }

    /// The parts of each text of `range` that `separator` cuts.
    pub(super) fn split_of(&self, range: CellRect, separator: Separator) -> SplitView {
        let mut parts = Vec::new();
        for (from, text) in self.texts_of(range) {
            let cut = cuts(&text, separator);
            if cut.len() < 2 {
                continue;
            }
            for (n, part) in cut.into_iter().enumerate() {
                let at = CellPos::new(from.row, from.col + Len::<Col>::of(n));
                let filled = at != from && self.engine.is_filled(self.active_cell_id(at));
                parts.push(SplitPart {
                    at,
                    text: part.to_owned(),
                    over: if filled {
                        PartOver::Filled
                    } else {
                        PartOver::Free
                    },
                });
            }
        }
        SplitView {
            sheet: self.active_sheet.clone(),
            range,
            separator,
            parts,
        }
    }

    /// The texts of `range` a split reads. A formula, a number and a cell a
    /// filter hides are not among them (`TRAME-466`).
    fn texts_of(&self, range: CellRect) -> Vec<(CellPos, String)> {
        range
            .cells()
            .filter(|at| !self.hidden_rows.contains(&at.row) && !self.covered.contains(at))
            .filter_map(|at| {
                let cell = self.active_cell_id(at);
                if self.engine.is_formula_cell(cell) {
                    return None;
                }
                match self.engine.evaluated_value(cell)? {
                    CellValue::Text(text) => Some((at, text)),
                    _ => None,
                }
            })
            .collect()
    }

    /// Write the parts of `view`, in one undo, or none of them
    /// (`TRAME-467`).
    pub(super) fn split_texts(&mut self, view: SplitView) -> TrameOutcome {
        if view.parts.is_empty() {
            return TrameOutcome::display_only(Vec::new());
        }
        let past = |part: &&SplitPart| part.at.col > crate::LAST_COL;
        let past = view.parts.iter().filter(past).count();
        if past > 0 {
            return refused(TrameRefusal::BeyondCap(Count::of(past)));
        }
        let merges = self.resolved_merges(&self.active_sheet, &self.index);
        let on_merge = |part: &SplitPart| merges.iter().any(|merge| merge.contains(part.at));
        if view.parts.iter().any(on_merge) {
            return refused(TrameRefusal::TidyMeetsMerge);
        }
        let gate = self.gate();
        let mut warning = None;
        for part in &view.parts {
            let typed = self.typed_source(part.at, CellText::new(typed_part(&part.text)));
            match self.judge(&gate, part.at, typed.text.as_str()) {
                Verdict::Pass => {}
                Verdict::Reject(message) => return self.refuse_write(part.at, message),
                Verdict::Closed(by) => return self.deny_write(part.at, &by),
                Verdict::Warn(notice) => hold_notice(&mut warning, part.at, notice),
            }
        }
        self.write_warning = warning;
        self.add_lines_for(view.parts.iter().map(|part| part.at));
        let mut others = self.other_engine_indices();
        for part in &view.parts {
            self.write_text(part.at, typed_part(&part.text), &mut others);
        }
        let mut outcome = self.finish_cell_writes();
        outcome.display.push(TrameEvent::Tidied(Tidied::Split));
        outcome
    }
}

/// `part` as a user types it. One that starts as a formula stays a text.
fn typed_part(part: &str) -> String {
    if part.starts_with(['=', QUOTE_PREFIX]) {
        format!("{QUOTE_PREFIX}{part}")
    } else {
        part.to_owned()
    }
}

/// The parts of `text`, trimmed. Spaces that follow each other cut once, and
/// two commas leave an empty part.
fn cuts(text: &str, separator: Separator) -> Vec<&str> {
    let parts = text.split(separator.as_char()).map(str::trim);
    match separator {
        Separator::Space => parts.filter(|part| !part.is_empty()).collect(),
        _ => parts.collect(),
    }
}
