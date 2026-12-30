//! The write of a cell's text: the document, then the engine, then the tail
//! every write shares.

use super::cells::EngineLayouts;
use super::*;
use crate::logic::formula::ACTIVE_SHEET;
use crate::logic::formula::engine::Writes;
use crate::logic::formula::text::CellText;

impl TrameState {
    /// Apply a single cell write to the CRDT and the formula engine, without
    /// committing, recomputing, or touching the undo group. Shared by the
    /// single-cell [`CommitCellEdit`](TrameCommand::CommitCellEdit) path and the
    /// multi-cell [`SetCellsBatch`](TrameCommand::SetCellsBatch) path so a batch
    /// can wrap many writes in one undo group. An empty `text` clears the cell; a
    /// write beyond the materialization cap is silently dropped.
    ///
    /// Does not commit -- the caller commits once after the write(s). The batch
    /// path must pre-materialize every cell first (see [`write_cells`](Self::write_cells)).
    /// A `materialize` commit carries the excluded [`CommitOrigin::Materialize`](ambre_core::crdt::CommitOrigin::Materialize). An
    /// excluded commit interleaved between two value commits splits them into
    /// separate undo items. Materializing up front keeps all value writes in one
    /// final commit, hence one undo item.
    pub(super) fn write_cell(&mut self, at: CellPos, text: &CellText<SourceForm>) {
        let mut others = self.other_engine_indices();
        self.write_cell_of(at, text, &mut others);
    }

    /// One [`write_cell`](Self::write_cell) of a batch. `others` is the layout
    /// of the other sheets: the caller builds it once for all its writes
    /// (`TRAME-442`).
    pub(super) fn write_cell_of(
        &mut self,
        at: CellPos,
        text: &CellText<SourceForm>,
        others: &mut EngineLayouts,
    ) {
        // The document keeps a value under a merge, and no formula reads it
        // (`TRAME-020`). The tail of the write derives the masked cells again.
        if self.covered.contains(&at) {
            self.engine.need_reseed();
        }
        if text.is_empty() {
            // Clearing: only touch the CRDT if the cell was materialized. The
            // cell goes under every live element of its lines, so no value a
            // hidden element holds shows through (`TRAME-279`).
            let map = self.sheet_map(SheetRoot::Cells, &self.active_sheet);
            for key in self.index.keys_at(at) {
                if map.get(key.as_str()).is_some() {
                    let _ = map.delete(key.as_str());
                }
            }
            let cell = self.active_cell_id(at);
            self.feed_engine(cell, CellText::<StoredForm>::default(), others);
        } else {
            // Persist the canonical form: sheet ids, so cross-sheet references
            // survive rename/reorder (`trame-sheets`), and lines, so references
            // survive an insert or a delete (`TRAME-228`).
            let sheet = self.active_sheet.clone();
            let refused = self
                .canonicalize_input(text, &sheet, &self.sheet_lines())
                .err();
            if let Some(unknown) = refused {
                self.write_refusals
                    .push(WriteRefusal::UnknownSheet(unknown));
                return;
            }
            let (rl, cl) = match self.materialize(at) {
                Ok(lines) => lines,
                Err(refused) => {
                    // The write is refused, and `finish_cell_writes` says so
                    // (`TRAME-UI-164`).
                    self.write_refusals.push(WriteRefusal::from(refused));
                    return;
                }
            };
            // Bound once the cell's own lines exist, so a reference to its row
            // or column names that line rather than a position.
            let stored = self
                .canonicalize_input(text, &sheet, &self.sheet_lines())
                .unwrap_or_else(|_| CellText::<StoredForm>::new(text.as_str().to_owned()));
            // The cell is keyed by the element of each line this peer sees. A
            // concurrent delete of another element then spares it (`TRAME-265`).
            let Some(key) = self.index.key_at(at) else {
                return;
            };
            let map = self.sheet_map(SheetRoot::Cells, &self.active_sheet);
            let _ = map.insert(key.as_str(), stored.as_str());
            // A value a peer wrote under a hidden element of the same lines
            // stays (`TRAME-279`), and the cell then sits under two keys. A
            // reseed leaves such a cell out and marks the engine, so the next
            // structural edit reseeds too (`TRAME-280`). The write marks it
            // the same way.
            if self
                .index
                .keys_at(at)
                .iter()
                .filter(|k| map.get(k.as_str()).is_some())
                .nth(1)
                .is_some()
            {
                self.engine_skipped = true;
            }
            let cell = CellId::bound(ACTIVE_SHEET, rl, cl);
            self.feed_engine(cell, stored, others);
        }
    }

    /// Hand the engine the text a write leaves in `cell`. The active sheet's
    /// layout is lent for the call, not copied.
    fn feed_engine(
        &mut self,
        cell: CellId,
        text: CellText<StoredForm>,
        others: &mut EngineLayouts,
    ) {
        others.insert(ACTIVE_SHEET, std::mem::take(&mut self.index));
        let ctx = TrameCtx {
            engine_sheet_by_name: &self.engine_sheet_by_name,
            engine_sheet_by_id: &self.engine_sheet_by_id,
            named: &self.named,
        };
        self.engine.on_cell_changed(cell, text, others, &ctx);
        if let Some(index) = others.remove(&ACTIVE_SHEET) {
            self.index = index;
        }
        // The view drew the write already, and an answer clears its mark.
        self.engine.changed.insert(cell);
    }

    /// Write each text of `cells` on the active sheet, as one undo item.
    pub(super) fn write_cells(&mut self, mut cells: Vec<(CellPos, String)>) -> TrameOutcome {
        let gate = self.gate();
        cells.retain(|(at, _)| self.opens(&gate, CellRect::cell(*at)));
        // Pre-materialize every written cell so all the excluded-origin
        // `materialize` commits happen up front. Interleaving them between
        // the value commits would split the batch into one undo item per
        // cell (see `write_cell`). Doing them first leaves the value writes
        // in a single trailing commit -> one undo item for the batch.
        let written = cells.iter().filter(|(_, text)| !text.is_empty());
        self.add_lines_for(written.map(|(at, _)| *at));
        let mut others = self.other_engine_indices();
        for (at, text) in cells {
            self.write_text(at, text, &mut others);
        }
        self.finish_cell_writes()
    }

    /// Write `text` at `at` as if it was typed there, with the format it was
    /// typed in. The caller commits.
    pub(super) fn write_text(&mut self, at: CellPos, text: String, others: &mut EngineLayouts) {
        let typed = self.typed_source(at, CellText::<SourceForm>::new(text));
        if let Some(format) = &typed.format {
            self.format_typed(at, format);
        }
        self.write_cell_of(at, &typed.text, others);
    }

    /// Commit the pending cell write(s), recompute the dirty formula closure and
    /// the active filter, then return the standard write outcome. That outcome
    /// names the cells the writes and their readers changed, so the UI
    /// re-fetches those alone (`TRAME-284`), plus the CRDT delta. Shared tail
    /// of the single-cell and batch write paths.
    pub(super) fn finish_cell_writes(&mut self) -> TrameOutcome {
        self.doc.commit();
        let writes = self.engine.take_writes();
        let conflicts = match writes {
            Writes::Followed => {
                let indices = self.engine_indices();
                self.engine.compute_all_dirty(&indices);
                Vec::new()
            }
            Writes::NeedReseed => {
                let conflicts = self.new_merge_conflicts();
                self.reseed_engine();
                conflicts
            }
        };
        // The edit may change the filtered column's value: recompute the active
        // filter so the row's hidden status tracks the data
        // (`trame-shared-filter`).
        let hidden = self.hidden_rows.clone();
        self.recompute_active_filter();
        let update = self.flush_delta();
        // The written cells and every formula they feed render their computed
        // result at once, without waiting for the network echo. A refused write
        // puts back what the UI drew optimistically. A row the filter hid or
        // showed moves every row below it. Both re-fetch the whole window.
        let refusals = self.take_write_refusals();
        let repaint =
            if refusals.is_empty() && hidden == self.hidden_rows && writes == Writes::Followed {
                self.take_engine_changes(repaint::Repaint::Cells(None))
            } else {
                self.engine.changed.clear();
                repaint::Repaint::Whole
            };
        let repaint = self.repaint_with_heights(repaint);
        let mut display: Vec<TrameEvent> = self.repaint_event(repaint).into_iter().collect();
        display.extend(refusals);
        display.extend(conflicts);
        display.extend(self.take_notice());
        TrameOutcome {
            display,
            update,
            ephemeral: None,
        }
    }
}
