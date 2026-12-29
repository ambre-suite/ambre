// ambre-trame/src/logic/merges.rs.rs
// Merge / unmerge and merge rebuild
//
// Part of the `TrameState` impl, split out of the original logic.rs by concern.
// Submodule of `logic`, so it reaches the private fields/helpers of the parent
// module through the `use super::*` glob.

use super::*;
use crate::message::{MergeLines, TrameRefusal};
use ambre_core::id::{Id, Sheet};
use ambre_core::{Cells, Count};

impl TrameState {
    /// Merge `rect` into one cell. Rejected locally if a covered cell is
    /// non-empty (`trame-cell-merges`); otherwise records the master->extent
    /// entry in `merges_{sheet}` keyed by stable ids.
    pub(super) fn merge_cells(&mut self, rect: CellRect) -> TrameOutcome {
        // A single cell is not a merge. Nor is one past the bound every peer
        // holds the merges of a sheet to (`TRAME-315`): its entry would place
        // nothing, so none is written.
        if rect.is_single_cell() || merge_area(rect) > SHEET_MERGED_MAX_CELLS {
            return TrameOutcome::display_only(vec![]);
        }
        // Client-side rule: every covered cell (excluding the master) must be
        // empty locally, matching Excel/Sheets. Cannot prevent a later
        // concurrent conflict -- that path masks instead (rebuild_merges).
        let full = rect
            .cells()
            .filter(|&at| at != rect.top_left)
            .find(|&at| self.cell_has_raw(at));
        if let Some(at) = full {
            return TrameOutcome::display_only(vec![TrameEvent::MergeRejected { at }]);
        }
        if let Err(why) = self.insert_merge_entry(rect) {
            return TrameOutcome::display_only(vec![why.notice()]);
        }
        self.doc.commit();
        self.after_merge_change()
    }

    /// Merge the live selection into one block, or each of its `lines` into a
    /// block. Whole lines join their used cells, and say so when they hold no
    /// two (`TRAME-UI-339`).
    pub(super) fn merge_selection(&mut self, lines: Option<MergeLines>) -> TrameOutcome {
        let rect = self.selected_in_use();
        if self.selected().is_endless() && rect.is_single_cell() {
            return TrameOutcome::display_only(vec![TrameEvent::Error {
                refusal: crate::message::TrameRefusal::NothingToMerge,
            }]);
        }
        match lines {
            None => self.merge_cells(rect),
            Some(lines) => self.merge_lines(rect, lines),
        }
    }

    /// Merge each row, or each column, of `rect` into a block of its own
    /// (`TRAME-318`). The blocks share one commit, so they are one undo item
    /// and reach a peer as one delta (`TRAME-319`, `TRAME-322`). Each block is an ordinary
    /// merge entry. A concurrent edit under it is masked, and an overlap with
    /// another merge resolves by master key, as for a whole-range merge
    /// (`TRAME-321`, `TRAME-029`, `TRAME-126`). A line of one cell is no
    /// merge; a non-empty covered cell of any block refuses the whole gesture
    /// (`TRAME-320`).
    pub(super) fn merge_lines(&mut self, rect: CellRect, lines: MergeLines) -> TrameOutcome {
        let blocks: Vec<CellRect> = match lines {
            MergeLines::Rows => rect
                .rows()
                .into_iter()
                .map(|row| {
                    CellRect::spanning(
                        CellPos::new(row, rect.top_left.col),
                        CellPos::new(row, rect.bottom_right.col),
                    )
                })
                .collect(),
            MergeLines::Cols => rect
                .cols()
                .into_iter()
                .map(|col| {
                    CellRect::spanning(
                        CellPos::new(rect.top_left.row, col),
                        CellPos::new(rect.bottom_right.row, col),
                    )
                })
                .collect(),
        };
        // The blocks tile `rect`, so the area bound of the sheet reads the
        // rectangle once (`TRAME-315`).
        if blocks.iter().all(|b| b.is_single_cell()) || merge_area(rect) > SHEET_MERGED_MAX_CELLS {
            return TrameOutcome::display_only(vec![]);
        }
        let full = blocks
            .iter()
            .flat_map(|&block| block.cells().filter(move |&at| at != block.top_left))
            .find(|&at| self.cell_has_raw(at));
        if let Some(at) = full {
            return TrameOutcome::display_only(vec![TrameEvent::MergeRejected { at }]);
        }
        // Every corner lies inside `rect`: once its last cell has lines, no
        // block can fail to resolve, so a refusal writes no entry at all.
        if let Err(why) = self.materialize(rect.bottom_right) {
            return TrameOutcome::display_only(vec![why.notice()]);
        }
        let mut refused = None;
        for block in blocks.into_iter().filter(|b| !b.is_single_cell()) {
            if let Err(why) = self.insert_merge_entry(block) {
                refused = Some(why.notice());
                break;
            }
        }
        self.doc.commit();
        let mut outcome = self.after_merge_change();
        outcome.display.extend(refused);
        outcome
    }

    /// Record one master->extent merge entry in `merges_{sheet}` for `rect`. Shared
    /// by the context-menu merge and the merge-aware autofill
    /// (`trame-autofill`); does not
    /// commit or rebuild the derived caches -- the caller batches those.
    /// Refused, writing no entry, when the rectangle gets no lines.
    pub(super) fn insert_merge_entry(&mut self, rect: CellRect) -> Result<(), Unmaterialized> {
        // Materialize the bottom-right corner so the whole rectangle has ids.
        self.materialize(rect.bottom_right)?;
        let (Some(master), Some(extent)) = (
            self.index.key_at(rect.top_left),
            self.index.key_at(rect.bottom_right),
        ) else {
            return Err(Unmaterialized::Unwritten);
        };
        let _ = self
            .sheet_map(SheetRoot::Merges, &self.active_sheet)
            .insert(master.as_str(), extent.as_str());
        Ok(())
    }

    /// Split every merge intersecting the tracked selection rectangle. The
    /// context-menu intent resolves against the whole selection, not just the
    /// active cell, so one step splits every merge the selection touches.
    pub(super) fn unmerge_selection(&mut self) -> TrameOutcome {
        // Bounding box of every selected rectangle (`TRAME-UI-129`).
        let mut freed = self.selection_bounds();
        // Masters whose rectangle intersects the selection. Snapshot first: the
        // deletion mutates the CRDT, but `self.merges` stays put until rebuild.
        let blocks: Vec<CellRect> = self
            .merges
            .iter()
            .map(|(&master, &end)| CellRect::spanning(master, end))
            .filter(|block| block.overlaps(freed))
            .collect();
        let mut deleted = false;
        for block in blocks {
            if self.delete_merge_at(block.top_left) {
                deleted = true;
                // Grow the post-unmerge selection over every freed block. A
                // merge straddling the selection edge extends past it, and the
                // user needs every cell the split exposed, not the drag rect.
                freed = freed.union(block);
            }
        }
        if !deleted {
            return super::filter_views::refused(TrameRefusal::NothingToSplit);
        }
        self.doc.commit();
        let mut outcome = self.after_merge_change();
        outcome
            .display
            .push(TrameEvent::SelectRange { rect: freed });
        outcome
    }

    /// Delete the merge entry whose rectangle contains `at` from the
    /// `merges_{sheet}` map. Returns whether an entry was removed; does not
    /// commit or rebuild the derived caches -- the caller batches those.
    fn delete_merge_at(&mut self, at: CellPos) -> bool {
        let Some(master) = self.merges.iter().find_map(|(&master, &end)| {
            CellRect::spanning(master, end)
                .contains(at)
                .then_some(master)
        }) else {
            return false;
        };
        // The entry may sit under any live element of the master's lines.
        let map = self.sheet_map(SheetRoot::Merges, &self.active_sheet);
        let mut deleted = false;
        for key in self.index.keys_at(master) {
            if map.get(key.as_str()).is_some() {
                deleted |= map.delete(key.as_str()).is_ok();
            }
        }
        deleted
    }

    /// Shared tail of merge/unmerge. It rebuilds the derived merge cache (which
    /// also re-evaluates masking) and reseeds the formula engine, so unmasked
    /// cells rejoin the DAG. It then flushes the delta and asks the UI to
    /// re-fetch. Conflict events from the rebuild ride along with the
    /// `DataReset`.
    pub(super) fn after_merge_change(&mut self) -> TrameOutcome {
        let mut display = self.rebuild_merges();
        self.reseed_engine();
        display.push(TrameEvent::DataReset);
        let update = self.flush_delta();
        TrameOutcome {
            display,
            update,
            ephemeral: None,
        }
    }

    /// Whether the grid cell `at` holds a non-empty string value in the CRDT.
    /// Resolves the position to its stable id pair; a virtual cell has no value.
    pub(super) fn cell_has_raw(&self, at: CellPos) -> bool {
        has_raw_value(super::cells::cell_value(
            &self.sheet_map(SheetRoot::Cells, &self.active_sheet),
            &self.index,
            at,
        ))
    }

    /// Rebuild the derived merge caches ([`Self::merges`], [`Self::covered`],
    /// [`Self::masked_cells`]) from the active sheet's `merges_{sheet}` map.
    /// Requires [`Self::index`] to be current (keys are stable id pairs mapped
    /// back to grid positions). Returns one [`TrameEvent::MergeConflictDetected`]
    /// per masked cell.
    ///
    /// Overlap resolution is deterministic: the walk places rectangles in
    /// ascending master-key order and skips any that intersects one already
    /// placed. That order derives from the stable keys alone, so every peer
    /// reaches one layout and mutates nothing -- no corrective op, no conflict
    /// loop (`trame-cell-merges`).
    pub(super) fn rebuild_merges(&mut self) -> Vec<TrameEvent> {
        self.merges.clear();
        self.covered.clear();
        self.masked_cells.clear();
        let placed = self.resolved_merges(&self.active_sheet, &self.index);

        let mut events = Vec::new();
        for block in placed {
            let master = block.top_left;
            self.merges.insert(master, block.bottom_right);
            for at in block.cells().filter(|&at| at != master) {
                self.covered.insert(at);
                // Mask a covered cell that still holds a value (concurrent
                // conflict): keep the data, exclude it from the engine.
                if self.cell_has_raw(at) {
                    self.masked_cells.insert(at);
                    events.push(TrameEvent::MergeConflictDetected {
                        master_row: master.row,
                        master_col: master.col,
                        covered_row: at.row,
                        covered_col: at.col,
                    });
                }
            }
        }
        events
    }

    /// Derive the masked cells again after a local write, and return a notice
    /// for each cell the write masked, never for one masked before
    /// (`TRAME-138`).
    pub(super) fn new_merge_conflicts(&mut self) -> Vec<TrameEvent> {
        if self.covered.is_empty() {
            return Vec::new();
        }
        let before = std::mem::take(&mut self.masked_cells);
        let mut events = self.rebuild_merges();
        events.retain(|event| match event {
            TrameEvent::MergeConflictDetected {
                covered_row,
                covered_col,
                ..
            } => !before.contains(&CellPos::new(*covered_row, *covered_col)),
            _ => true,
        });
        events
    }

    /// The merge rectangles of `sheet_id` that survive overlap resolution, in
    /// placement order, in grid positions. The walk
    /// takes entries in ascending master-key order and skips any rectangle
    /// meeting one already placed. That key is stable and that order derives
    /// from the document alone. Every peer resolves one layout, and none
    /// mutates the CRDT -- no corrective op, no conflict loop
    /// (`trame-cell-merges`, `TRAME-126`, `TRAME-144`).
    ///
    /// Sheet-parametric and side-effect-free. Both consumers -- the display
    /// caches ([`Self::rebuild_merges`]) and the formula feed
    /// ([`Self::masked_cells_for`]) -- therefore read one answer instead of
    /// each deriving its own. A second copy of this precedence would let a
    /// masked cell differ from the block the grid draws.
    pub(super) fn resolved_merges(
        &self,
        sheet_id: &Id<Sheet>,
        index: &SheetIndex,
    ) -> Vec<CellRect> {
        let LoroValue::Map(entries) = self.sheet_map(SheetRoot::Merges, sheet_id).get_value()
        else {
            return Vec::new();
        };
        // Collect resolvable rectangles tagged with their master key for a
        // deterministic, peer-independent overlap precedence.
        let mut rects: Vec<(String, CellRect)> = entries
            .iter()
            .filter_map(|(master_key, value)| {
                let LoroValue::String(extent_key) = value else {
                    return None;
                };
                // A key no build writes is said, never read in silence
                // (`TRAME-248`).
                if parse_cell_key(master_key).is_none() || parse_cell_key(extent_key).is_none() {
                    self.note_unreadable_key();
                    return None;
                }
                let rect =
                    CellRect::spanning(index.place(master_key)?.0, index.place(extent_key)?.0);
                // A peer may write an entry of one cell. It is no merge
                // (`TRAME-128`), so it masks nothing and draws no block.
                (!rect.is_single_cell()).then(|| (master_key.to_string(), rect))
            })
            .collect();
        rects.sort_by(|a, b| a.0.cmp(&b.0));

        // A peer writes the entries, so their count and their area are
        // bounded here, in key order, the same on every peer (`TRAME-315`).
        // An overlap is a comparison of two rectangles, never a list of
        // cells, so a skipped entry costs one pass of the placed ones.
        let mut placed: Vec<CellRect> = Vec::new();
        let mut covered = Count::<Cells>::ZERO;
        for (_, rect) in rects
            .into_iter()
            .take(usize::try_from(MERGE_MAX_ENTRIES.get()).unwrap_or(usize::MAX))
        {
            let area = merge_area(rect);
            let total = covered.plus(area);
            if total > SHEET_MERGED_MAX_CELLS {
                continue;
            }
            if placed.iter().any(|block| block.overlaps(rect)) {
                continue;
            }
            covered = total;
            placed.push(rect);
        }
        placed
    }

    /// Compute the masked-cell key set for an arbitrary sheet, using `index` for
    /// position<->id resolution. The masking half of the merge rebuild, over the
    /// same [`Self::resolved_merges`] the display caches read: it touches no
    /// active-sheet cache and emits no event. The formula engine feed
    /// ([`Self::reseed_engine`]) uses it to exclude masked cells uniformly on
    /// every sheet, not only the displayed one. A cross-sheet reference to a
    /// masked conflicted cell therefore reads the same value regardless of the
    /// active tab (`trame-cell-merges`, `TRAME-020`). For the active sheet (fed
    /// with [`Self::index`]) it returns exactly [`Self::masked_cells`].
    pub(super) fn masked_cells_for(
        &self,
        sheet_id: &Id<Sheet>,
        index: &SheetIndex,
    ) -> HashSet<CellPos> {
        let cells = self.sheet_map(SheetRoot::Cells, sheet_id);
        self.resolved_merges(sheet_id, index)
            .into_iter()
            .flat_map(|block| {
                block
                    .cells()
                    // The master carries the value; only what it covers is masked.
                    .filter(move |&at| at != block.top_left)
            })
            // A covered cell that still holds a value is a concurrent conflict:
            // mask it (keep the data, exclude it from the DAG).
            .filter(|&at| has_raw_value(super::cells::cell_value(&cells, index, at)))
            .collect()
    }
}

/// How many merge entries a sheet holds.
pub(super) enum MergeEntries {}

impl ambre_core::NarrowCount for MergeEntries {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("MergeEntryCount");
}

/// The merge entries of one sheet read in key order. An entry past it is
/// skipped on every peer, so the overlap test compares at most this many
/// rectangles to each other (`TRAME-315`, `ambre-spec-budgets.md section 6`).
pub(super) const MERGE_MAX_ENTRIES: Count<MergeEntries> = Count::<MergeEntries>::new(8_192);

/// The cells the merges of one sheet cover, all merges together. An entry
/// that would take the sum past it is skipped on every peer. So the derived
/// caches list at most this many cells (`TRAME-315`,
/// `ambre-spec-budgets.md section 6`).
pub(super) const SHEET_MERGED_MAX_CELLS: Count<Cells> = Count::<Cells>::new(262_144);

/// The cells `rect` spans, counted without listing them.
fn merge_area(rect: CellRect) -> Count<Cells> {
    Count::<Cells>::new(u64::from(rect.row_count().get()) * u64::from(rect.col_count().get()))
}

/// Whether a stored cell value counts as holding something. The one place that
/// test lives. The display path ([`TrameState::cell_has_raw`]) and the formula
/// feed ([`TrameState::masked_cells_for`]) therefore cannot disagree about
/// which covered cell is a concurrent conflict.
fn has_raw_value(value: Option<LoroValue>) -> bool {
    value.is_some_and(|v| matches!(v, LoroValue::String(s) if !s.is_empty()))
}
