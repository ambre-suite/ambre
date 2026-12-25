//! The move of a block: its checks, its one commit and its tail.

use ambre_bus::CopyTicket;
use ambre_core::Count;

use super::super::cells::SheetLines;
use super::super::formula::relocate::{Relocation, covers};
use super::super::validations::Verdict;
use super::super::*;
use super::cells::used_part;
use super::held::Placed;
use crate::message::{SelectionKind, TrameRefusal};

impl TrameState {
    /// Paste the block of the cut `ticket` with its top-left on `target`. The
    /// paste is a move, or a copy of `payload` once the block left
    /// (`TRAME-386`).
    pub(in crate::logic) fn paste_cut(
        &mut self,
        ticket: CopyTicket,
        target: CellPos,
        payload: ClipboardPayload,
    ) -> TrameOutcome {
        let placed = self
            .cut
            .as_ref()
            .filter(|cut| cut.answers(ticket))
            .and_then(|cut| self.place_cut(cut));
        match placed {
            Some(placed) => self.move_block(&placed, target),
            None => {
                self.cut = None;
                self.paste_range(target, payload)
            }
        }
    }

    /// Move the block `placed` so its top-left lands on `target`, or refuse
    /// it whole and write nothing (`TRAME-387`).
    fn move_block(&mut self, placed: &Placed, target: CellPos) -> TrameOutcome {
        // Whole columns stay whole while their first row lands on the first
        // row. They then carry the references to the columns themselves.
        let mut from = placed.used;
        if placed.kind == SelectionKind::Cols && target.row == Pos::<Row>::ZERO {
            from.bottom_right.row = crate::LAST_ROW;
        }
        if placed.kind == SelectionKind::Rows && target.col == Pos::<Col>::ZERO {
            from.bottom_right.col = crate::LAST_COL;
        }
        let to = from.extent().block_at(target);
        if to.bottom_right.row > crate::LAST_ROW || to.bottom_right.col > crate::LAST_COL {
            let held = placed.used.extent();
            let cells = held.rows.to_usize() * held.cols.to_usize();
            return refused(TrameRefusal::BeyondCap(Count::of(cells)));
        }
        let to_sheet = self.active_sheet.clone();
        if placed.sheet == to_sheet && from == to {
            return TrameOutcome::display_only(Vec::new());
        }
        if let Some(refusal) = self.refuse_move(placed, from, to) {
            return refusal;
        }
        // Every line the block lands on exists before the first write, so the
        // move is one commit (`TRAME-385`).
        let landing = {
            let lines = self.sheet_lines();
            lines
                .of(&placed.sheet, None)
                .and_then(|index| used_part(index, from))
                .map(|held| held.extent().last_from(target))
        };
        if let Some(corner) = landing
            && let Err(why) = self.materialize(corner)
        {
            self.write_warning = None;
            return TrameOutcome::display_only(vec![why.notice()]);
        }
        self.cut = None;
        drop(self.take_imported());
        self.engine.changed.clear();
        self.note_local(remote::LocalNote::Noted);
        {
            let lines = self.sheet_lines();
            let by = Relocation {
                from_sheet: &placed.sheet,
                from,
                to_sheet: &to_sheet,
                to,
                to_index: &self.index,
            };
            self.write_move(&by, &lines);
        }
        self.doc.commit();
        self.note_local(remote::LocalNote::Ignored);
        let written = self.take_imported();
        self.after_move(&written)
    }

    /// Write the move `by`, uncommitted. Each half reads the layouts and the
    /// texts from before the move, so it reads before it writes.
    fn write_move(&self, by: &Relocation<'_>, lines: &SheetLines<'_>) {
        let Some(from_index) = lines.of(by.from_sheet, None) else {
            return;
        };
        let readers = self.relocated_readers(by, from_index, lines);
        self.move_cells(by, from_index, lines);
        for (sheet, key, text) in readers {
            let _ = self
                .doc
                .get_map(SheetContainer::of(SheetRoot::Cells, &sheet).as_str())
                .insert(key.as_str(), text.as_str());
        }
        self.move_merges(by, from_index);
        self.move_rules(by, lines);
        self.move_cond_formats(by, lines);
        self.move_names(by, lines);
        self.move_threads(by, from_index);
    }

    /// Why the move from `from` to `to` cannot land, answered before
    /// anything is written (`TRAME-387`).
    fn refuse_move(
        &mut self,
        placed: &Placed,
        from: CellRect,
        to: CellRect,
    ) -> Option<TrameOutcome> {
        let to_sheet = self.active_sheet.clone();
        let within = placed.sheet == to_sheet;
        let warning = {
            let lines = self.sheet_lines();
            let from_index = lines.of(&placed.sheet, None)?;
            // A merge moves whole or goes whole. One that an edge of either
            // rectangle cuts can do neither.
            let cut_by =
                |edge: CellRect, block: CellRect| edge.overlaps(block) && !covers(edge, block);
            let splits = self
                .resolved_merges(&placed.sheet, from_index)
                .into_iter()
                .any(|block| cut_by(from, block))
                || self
                    .resolved_merges(&to_sheet, &self.index)
                    .into_iter()
                    .filter(|&block| !(within && covers(from, block)))
                    .any(|block| cut_by(to, block));
            if splits {
                return Some(refused(TrameRefusal::MoveSplitsMerge));
            }
            // The rules of the block move with it, so none of them judges it.
            let mut gate = self.gate();
            if within {
                gate.leave_out(from);
            }
            if gate.is_open() {
                None
            } else {
                let mut warning = None;
                let offset = |at: CellPos| {
                    CellPos::new(
                        to.top_left.row + at.row.len_from(from.top_left.row),
                        to.top_left.col + at.col.len_from(from.top_left.col),
                    )
                };
                for (at, text) in self.texts_in(&placed.sheet, from_index, from) {
                    let at = offset(at);
                    match self.judge(&gate, at, &text) {
                        Verdict::Pass => {}
                        Verdict::Reject(message) => return Some(self.refuse_write(at, message)),
                        Verdict::Warn(message) => {
                            warning.get_or_insert((at, message));
                        }
                    }
                }
                warning
            }
        };
        self.write_warning = warning.map(|(at, message)| self.warn_write(at, message));
        None
    }

    /// The tail of a committed move. The engine takes the cells the move
    /// wrote as it takes a remote batch, and reseeds where it could not carry
    /// one. No line moved, so a formula that reads positions compiles again
    /// only when the move wrote it. A recompile of each one costs seconds on
    /// ten thousand ranges. The filter then follows the values it tests.
    fn after_move(&mut self, written: &remote::Imported) -> TrameOutcome {
        let mut display = if self.history_carries(written) {
            let removal = super::super::formula::engine::Removal::Park;
            self.carry_imported(written, remote::Readers::OnMove, removal)
                .0
        } else {
            let conflicts = self.rebuild_merges();
            self.reseed_engine();
            self.reseed_styles();
            conflicts
        };
        self.recompute_active_filter();
        display.push(TrameEvent::DataReset);
        if written.rules_of(&self.active_sheet) {
            display.push(self.data_rules_event());
        }
        display.extend(self.write_warning.take());
        TrameOutcome {
            display,
            update: self.flush_delta(),
            ephemeral: None,
        }
    }
}

/// An outcome that answers `why` and writes nothing.
fn refused(why: TrameRefusal) -> TrameOutcome {
    TrameOutcome::display_only(vec![TrameEvent::Error { refusal: why }])
}
