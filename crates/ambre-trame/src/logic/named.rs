//! The engine reseed and the named ranges (`trame-sheets`).
//!
//! Part of the `TrameState` impl. Submodule of `logic`, so it reaches the
//! private fields and helpers of the parent module through the `use super::*`
//! glob.

use super::sheets::is_formula;
use super::*;
use crate::logic::formula::ACTIVE_SHEET;
use crate::logic::formula::text::CellText;
use crate::logic::formula::types::{Anchors, CellRef, RangeDep, SheetQualifier};
use ambre_core::Validated;
use ambre_core::id::{Id, Sheet};
use ambre_core::index::Pos;

/// The target a defined name stores: a cell or range reference qualified by
/// the id of a live sheet (`TRAME-062`). Only
/// [`TrameState::name_target`] builds one, from the text a `DefineName`
/// carries.
pub(super) struct StoredNameTarget(Expr);

impl TrameState {
    /// Reset the positional formula engine and re-feed it from the active
    /// sheet's cells at their current grid positions (resolved through the
    /// freshly rebuilt [`Self::index`]). Required after any structural op or
    /// import, where a cell's grid position may have changed under stable keys.
    pub(super) fn reseed_engine(&mut self) {
        #[cfg(test)]
        {
            self.reseeds += 1;
        }
        self.engine.reset();
        // Sheet maps and named ranges must be current before feeding cells, so
        // that `Sheet2!A1` and named references resolve while compiling.
        self.rebuild_sheet_maps();
        self.rebuild_named();

        // Feed every sheet's cells under a uid-anchored [`CellId`], tagged with
        // the sheet's local index. The active sheet is index 0 (see
        // `sheets_by_idx`), so its cells address the same keys the single-sheet
        // read paths use. Each cell's stable key already carries its `(row_uid,
        // col_uid)`, so feeding is a direct `CellId::bound`. A cell whose
        // row/column uid is absent from the sheet index (a deleted line) is
        // skipped.
        let indices = self.engine_indices();
        self.engine_skipped = false;
        self.unplaced.clear();
        let sheets: Vec<(Id<Sheet>, Pos<EngineSheet>)> = self
            .sheets_by_idx
            .iter()
            .enumerate()
            .map(|(idx, id)| (id.clone(), Pos::<EngineSheet>::from_usize(idx)))
            .collect();
        for (sheet_id, idx) in sheets {
            let Some(index) = indices.get(&idx) else {
                continue;
            };
            let LoroValue::Map(cells) = self
                .doc
                .get_map(SheetContainer::of(SheetRoot::Cells, &sheet_id).as_str())
                .get_value()
            else {
                continue;
            };
            // Masking is derived per sheet from that sheet's `merges_{sheet}` map.
            // A masked conflicted cell is therefore excluded from the DAG on
            // *every* sheet. A cross-sheet reference to it converges regardless of
            // the active tab (`trame-cell-merges`). For the active sheet this
            // equals `self.masked_cells`.
            let unplaced: HashSet<crate::logic::document::CellKey> = cells
                .iter()
                .filter(|(key, value)| {
                    index.place(key).is_none() && !index.conceals(key) && is_formula(value)
                })
                .filter_map(|(key, _)| parse_cell_key(key))
                .map(|(row, col)| crate::logic::document::CellKey::of(row, col))
                .collect();
            if !unplaced.is_empty() {
                self.unplaced.insert(sheet_id.clone(), unplaced);
            }
            let masked = self.masked_cells_for(&sheet_id, index);
            // Feed the cells in stable key order. The map iterates in hash order,
            // and the feed order decides which cell of a cycle gets rejected. A
            // document where `A1=B1` and `B1=A1` met through a CRDT merge would
            // otherwise flag a different culprit on each reseed.
            // Each key reads on the cell of its elements, and of two keys on
            // one cell the visible elements' wins (`TRAME-279`).
            let placed = cells
                .keys()
                .filter(|key| index.place(key.as_str()).is_some())
                .count();
            let (shown, read) = super::cells::shown_cells(index, cells.iter());
            // A cell under a second key is a formula no dependency names.
            if placed > shown.len() || !masked.is_empty() {
                self.engine_skipped = true;
            }
            if read == crate::logic::document::LineRead::Skipped {
                // A key no build writes, a crafted peer's among them, is said,
                // never read in silence (`SCHEMA-003`).
                self.note_unreadable_key();
            }
            for (at, _, value) in shown {
                let LoroValue::String(text) = value else {
                    continue;
                };
                // Masked cells (covered by a merge, conflicting value) stay out
                // of the DAG.
                if masked.contains(&at) {
                    continue;
                }
                let Some((rl, cl)) = index.resolve(at) else {
                    continue;
                };
                let ctx = TrameCtx {
                    engine_sheet_by_name: &self.engine_sheet_by_name,
                    engine_sheet_by_id: &self.engine_sheet_by_id,
                    named: &self.named,
                };
                self.engine.seed_cell(
                    CellId::bound(idx, rl, cl),
                    CellText::<StoredForm>::new(text.as_str().to_owned()),
                    &indices,
                    &ctx,
                );
            }
        }
        // The reset dropped the filtered rows: the totals of shown rows read
        // them again before the pass (`TRAME-061`).
        self.sync_engine_filter();
        self.engine.compute_all_dirty(&indices);
    }

    /// Rebuild [`Self::sheets_by_idx`] and [`Self::engine_sheet_by_name`] from the
    /// `sheets` CRDT map. The active sheet is pinned to local index 0; remaining
    /// sheets follow in sorted-id order. The mapping is local-only (computed
    /// values never leave this client), so the exact ordering need not match
    /// peers -- only stability within this session matters.
    pub(super) fn rebuild_sheet_maps(&mut self) {
        // Collect {id -> name}, each name unique (`TRAME-078`).
        let mut entries: Vec<(Id<Sheet>, SheetName)> = self.sheet_names().into_iter().collect();
        // Active sheet first (index 0), then the rest by id for determinism.
        entries.sort_by(|a, b| {
            let a_active = a.0 == self.active_sheet;
            let b_active = b.0 == self.active_sheet;
            b_active.cmp(&a_active).then_with(|| a.0.cmp(&b.0))
        });

        self.sheets_by_idx.clear();
        self.engine_sheet_by_name.clear();
        self.engine_sheet_by_id.clear();
        self.sheet_id_to_name.clear();
        for (idx, (id, name)) in entries.into_iter().enumerate() {
            let sheet = Pos::<EngineSheet>::from_usize(idx);
            self.engine_sheet_by_name.insert(name.key(), sheet);
            self.engine_sheet_by_id.insert(id.clone(), sheet);
            self.sheet_id_to_name.insert(id.clone(), name);
            self.sheets_by_idx.push(id);
        }
        // A document always has at least the active sheet at index 0.
        if self.sheets_by_idx.is_empty() {
            self.sheets_by_idx.push(self.active_sheet.clone());
        }
    }

    /// Rebuild [`Self::named`] from the `named_ranges` CRDT map: parse each stored
    /// A1-syntax reference into a concrete cell/range target, resolving any
    /// sheet qualifier against [`Self::engine_sheet_by_name`]. A reference that
    /// fails to parse is dropped (the formula using it surfaces `#PARSE!`).
    pub(super) fn rebuild_named(&mut self) {
        self.named.clear();
        let LoroValue::Map(names) = self.doc.get_map(Root::NamedRanges.as_str()).get_value() else {
            return;
        };
        // Names cannot reference other names: resolve sheet qualifiers only.
        let no_names: HashMap<Validated<DefinedName>, NameTarget> = HashMap::default();
        // Resolved on first need. Reading the order list registers its root
        // container in the snapshot, and a workbook with no legacy definition
        // must not pay for it.
        let mut legacy_sheet: Option<Pos<EngineSheet>> = None;
        for (name, reference) in names.iter() {
            // A key without a name's shape is one no formula can write.
            let (Ok(name), LoroValue::String(reference)) =
                (Validated::<DefinedName>::parse(name), reference)
            else {
                continue;
            };
            let ctx = TrameCtx {
                engine_sheet_by_name: &self.engine_sheet_by_name,
                engine_sheet_by_id: &self.engine_sheet_by_id,
                named: &no_names,
            };
            // `define_name` stores a qualified reference. An older build stored
            // some unqualified. Such a definition binds to the first sheet of the
            // strip, which every reader agrees on. It never binds to the sheet a
            // reader is looking at (`TRAME-062`).
            let target = parse_formula(reference)
                .and_then(|ast| {
                    let default_sheet = match (&ast, legacy_sheet) {
                        (Expr::SheetRef { .. }, _) => ACTIVE_SHEET,
                        (_, Some(sheet)) => sheet,
                        (_, None) => {
                            let sheet = self
                                .sheet_order_ids()
                                .first()
                                .and_then(|id| self.engine_sheet_by_id.get(id))
                                .copied()
                                .unwrap_or(ACTIVE_SHEET);
                            legacy_sheet = Some(sheet);
                            sheet
                        }
                    };
                    resolve_refs(ast, default_sheet, &ctx)
                })
                .ok()
                .and_then(expr_to_name_target);
            if let Some(target) = target {
                self.named.insert(name, target);
            }
        }
    }

    /// Build a fresh [`SheetIndex`] for an arbitrary sheet id (the cross-sheet
    /// reseed needs each sheet's position<->id map, not just the active one).
    pub(super) fn build_sheet_index(&self, sheet_id: &Id<Sheet>) -> SheetIndex {
        let index = crate::logic::document::Axes::of(&self.doc, sheet_id).index();
        self.note_index_read(&index);
        index
    }

    /// The target `reference` names for the name `name`, both checked, or
    /// the refusal said.
    ///
    /// A name no formula can read is refused (`TRAME-155`). So is a definition
    /// that is not a cell or range reference (`TRAME-069`). The name is
    /// checked first.
    pub(super) fn name_target(
        &self,
        name: &Validated<DefinedName>,
        reference: &str,
    ) -> Result<StoredNameTarget, TrameOutcome> {
        // The grammar tries a bareword as a name last, after a function call, a
        // reference and a boolean. `A1` or `TRUE` have a name's shape and parse
        // as something else. The parse is the one rule that decides.
        let readable =
            matches!(parse_formula(name.as_str()), Ok(Expr::Name(parsed)) if parsed == *name);
        if !readable {
            return Err(TrameOutcome::display_only(vec![TrameEvent::Error {
                refusal: crate::message::TrameRefusal::NameUnreadable,
            }]));
        }
        self.canonical_name_reference(reference).ok_or_else(|| {
            TrameOutcome::display_only(vec![TrameEvent::Error {
                refusal: crate::message::TrameRefusal::NotAReference,
            }])
        })
    }

    /// Define or redefine a named range, persist it to the CRDT, and reseed so
    /// formulas using the name pick it up immediately. The target is stored in
    /// canonical form: see
    /// [`canonical_name_reference`](Self::canonical_name_reference).
    pub(super) fn define_name(
        &mut self,
        name: &Validated<DefinedName>,
        target: &StoredNameTarget,
    ) -> TrameOutcome {
        let stored = &target.0;
        let _ = self
            .doc
            .get_map(Root::NamedRanges.as_str())
            .insert(name.as_str(), render::render(stored).as_str());
        self.doc.commit();
        self.reseed_engine();
        let update = self.flush_delta();
        TrameOutcome {
            display: vec![TrameEvent::DataReset],
            update,
            ephemeral: None,
        }
    }

    /// The reference a name's definition stores, written out as its text. It
    /// is `None` when `reference` is not a cell or range reference on a live
    /// sheet. The qualifier is always a
    /// stable sheet id. An unqualified reference takes the sheet the user is on
    /// when defining it, so every reader resolves one target (`TRAME-062`). A
    /// display name becomes its id, so a rename leaves the name resolving
    /// (`TRAME-067`). A name names its cells whatever the formula that reads
    /// it, so its definition drops each `$` (`TRAME-373`).
    fn canonical_name_reference(&self, reference: &str) -> Option<StoredNameTarget> {
        let body = reference.trim().trim_start_matches('=');
        let qualified = match without_anchors(parse_formula(body).ok()?) {
            bare @ (Expr::CellRef(_) | Expr::Range(_)) => Expr::SheetRef {
                sheet: SheetQualifier::Id(self.active_sheet.clone()),
                inner: Box::new(bare),
            },
            Expr::SheetRef { sheet, inner } => {
                let sheet = match sheet {
                    SheetQualifier::Name(name) => SheetQualifier::Id(
                        self.engine_sheet_by_name
                            .get(&name.key())
                            .and_then(|idx| self.sheets_by_idx.get(idx.to_usize()))
                            .cloned()?,
                    ),
                    SheetQualifier::Id(id) => SheetQualifier::Id(id),
                };
                Expr::SheetRef { sheet, inner }
            }
            _ => return None,
        };
        // The target must resolve now: the qualifier names a live sheet, and the
        // inner node is a reference and not, say, a nested name.
        let no_names: HashMap<Validated<DefinedName>, NameTarget> = HashMap::default();
        let ctx = TrameCtx {
            engine_sheet_by_name: &self.engine_sheet_by_name,
            engine_sheet_by_id: &self.engine_sheet_by_id,
            named: &no_names,
        };
        resolve_refs(qualified.clone(), ACTIVE_SHEET, &ctx)
            .ok()
            .and_then(expr_to_name_target)?;
        Some(StoredNameTarget(qualified))
    }

    /// Remove a named range and reseed. A no-op if the name is undefined.
    pub(super) fn delete_name(&mut self, name: &Validated<DefinedName>) -> TrameOutcome {
        let map = self.doc.get_map(Root::NamedRanges.as_str());
        if map.get(name.as_str()).is_none() {
            return TrameOutcome::display_only(vec![]);
        }
        let _ = map.delete(name.as_str());
        self.doc.commit();
        self.reseed_engine();
        let update = self.flush_delta();
        TrameOutcome {
            display: vec![TrameEvent::DataReset],
            update,
            ephemeral: None,
        }
    }
}

/// The reference `expr` with no anchor on either axis.
fn without_anchors(expr: Expr) -> Expr {
    match expr {
        Expr::CellRef(cell) => Expr::CellRef(CellRef {
            anchors: Anchors::NONE,
            ..cell
        }),
        Expr::Range(range) => Expr::Range(RangeDep {
            start_anchors: Anchors::NONE,
            end_anchors: Anchors::NONE,
            ..range
        }),
        Expr::SheetRef { sheet, inner } => Expr::SheetRef {
            sheet,
            inner: Box::new(without_anchors(*inner)),
        },
        other => other,
    }
}
