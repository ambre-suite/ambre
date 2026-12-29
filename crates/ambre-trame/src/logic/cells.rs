// ambre-trame/src/logic/cells.rs.rs
// Cell read/write, materialization, the stable-id index
//
// Part of the `TrameState` impl, split out of the original logic.rs by concern.
// Submodule of `logic`, so it reaches the private fields/helpers of the parent
// module through the `use super::*` glob.

use crate::logic::formula::ACTIVE_SHEET;
use crate::logic::formula::text::CellText;
use crate::logic::unwritten::{ids_exhausted, unwritten};
use ambre_core::id::{Id, Sheet};
use ambre_core::index::Len;
use std::cell::OnceCell;

use super::*;
use crate::logic::document::{Axes, CellRank, ElementId, LineRead};
use crate::logic::formula::SheetQualifier;
use crate::logic::formula::identity;

/// The lines of the sheets by their engine index: what the engine resolves a
/// reference with.
pub(super) type EngineLayouts = HashMap<Pos<EngineSheet>, SheetIndex>;

impl TrameState {
    /// Display text for a cell. The formula evaluation result if it's a formula
    /// cell, otherwise the edited value from the CRDT if present, otherwise
    /// empty. A virtual or cleared cell renders blank.
    pub(super) fn cell_text(&self, at: CellPos) -> String {
        let cell = self.active_cell_id(at);
        // Formula cells: return cached evaluation result. Plain cells also have
        // a cached literal value now, so formula references resolve. Their raw
        // CRDT string is rendered verbatim, to avoid normalizing user input.
        if self.engine.is_formula_cell(cell)
            && let Some(text) = self.engine.evaluated_text(cell)
        {
            return text;
        }
        // Plain-text cells: resolve the grid position to its stable id pair and
        // read the CRDT value. A virtual (never-written) cell, or one cleared
        // back to empty, has no stored value and renders blank.
        let map = self.sheet_map(SheetRoot::Cells, &self.active_sheet);
        if let Some(LoroValue::String(s)) = cell_value(&map, &self.index, at) {
            // A formula Trame cannot run shows its Excel text, without the
            // marker it is stored behind (`TRAME-IO-011`).
            // A plain text shows past its quote prefix (`TRAME-IO-110`).
            return match s.strip_prefix(super::xlsx_cells::VERBATIM_MARKER) {
                Some(excel) => excel.to_owned(),
                None => crate::message::literal_of(&s).to_owned(),
            };
        }
        // A cell with nothing stored may hold a figure of a pivot table.
        self.figure_at(at)
            .map_or_else(String::new, |value| value.to_display())
    }

    /// The value of the cell `at`: the stored one, or the one a pivot table
    /// works out there (`PIVOT-012`).
    pub(super) fn value_at(&self, at: CellPos) -> Option<CellValue> {
        self.engine.value_at(ACTIVE_SHEET, &self.index, at)
    }

    /// The value a pivot table works out at `at`.
    pub(super) fn figure_at(&self, at: CellPos) -> Option<CellValue> {
        self.engine.placed.at(ACTIVE_SHEET, at)
    }

    /// The cells in use, those of the pivot tables among them.
    pub(super) fn used_range(&self) -> Option<CellRect> {
        self.engine
            .placed
            .around(ACTIVE_SHEET, self.index.used_range())
    }

    /// Raw cell text as stored in the CRDT (the formula source for a formula
    /// cell, the literal otherwise). Empty for virtual/cleared cells.
    pub(super) fn cell_raw(&self, at: CellPos) -> CellText<StoredForm> {
        let map = self.sheet_map(SheetRoot::Cells, &self.active_sheet);
        if let Some(LoroValue::String(s)) = cell_value(&map, &self.index, at) {
            return CellText::<StoredForm>::new(s.to_string());
        }
        CellText::<StoredForm>::default()
    }

    /// The text of an active-sheet cell with a formula's references at their
    /// positions ([`formula_source`](Self::formula_source)). A fill or a copy
    /// shifts this text, never the stored one (`TRAME-228`).
    pub(super) fn cell_source(&self, at: CellPos) -> CellText<SourceForm> {
        self.formula_source(&self.cell_raw(at), &self.active_sheet, &self.sheet_lines())
    }

    /// Rewrite user-entered formula text into its canonical CRDT form, for a
    /// cell of `sheet_id`. Each cross-sheet qualifier is bound to the stable
    /// `sheet_id` (`Sheet2!A1` -> `#s0!A1`), so a rename or a reorder never
    /// invalidates it (`trame-sheets`). Each position is bound to the row and
    /// column now at it, so an insert or a delete never moves it
    /// (`TRAME-228`). Plain text, and formulas that fail to parse, are stored
    /// verbatim (the user's exact input).
    ///
    /// # Errors
    ///
    /// The display name of a sheet the formula qualifies and no tab carries
    /// (`TRAME-211`). Stored by name, it would resolve the day such a sheet
    /// appears and break the day that sheet is renamed.
    pub(super) fn canonicalize_input(
        &self,
        text: &CellText<SourceForm>,
        sheet_id: &Id<Sheet>,
        lines: &SheetLines<'_>,
    ) -> Result<CellText<StoredForm>, SheetName> {
        let verbatim = || CellText::<StoredForm>::new(text.as_str().to_owned());
        let Some(body) = text.formula_body() else {
            return Ok(verbatim());
        };
        let name_to_id = |name: &SheetName| {
            self.engine_sheet_by_name
                .get(&name.key())
                .and_then(|idx| self.sheets_by_idx.get(idx.to_usize()))
                .cloned()
        };
        let Ok(ast) = parse_formula(body) else {
            return Ok(verbatim());
        };
        let canonical = render::canonicalize(ast, &name_to_id);
        if let Some(unknown) = render::first_name_qualifier(&canonical) {
            return Err(unknown);
        }
        let bound = identity::bind(canonical, &|q| lines.of(sheet_id, q));
        Ok(CellText::<StoredForm>::new(format!(
            "={}",
            render::render(&bound)
        )))
    }

    /// The source of a stored formula with each reference back at its position
    /// in today's layout, its qualifiers still sheet ids (`#s0!A2`). A line
    /// that is gone reads `#REF!` (`TRAME-008`). This is the text a paste or a
    /// fill shifts, and what a copy carries. Plain text passes through.
    pub(super) fn formula_source(
        &self,
        stored: &CellText<StoredForm>,
        sheet_id: &Id<Sheet>,
        lines: &SheetLines<'_>,
    ) -> CellText<SourceForm> {
        let verbatim = || CellText::<SourceForm>::new(stored.as_str().to_owned());
        let Some(body) = stored.formula_body() else {
            return verbatim();
        };
        // A stored line is the only `{` the canonical form writes outside a
        // string; a formula without one is already positional.
        if !body.contains('{') {
            return verbatim();
        }
        match parse_formula(body) {
            Ok(ast) => CellText::<SourceForm>::new(format!(
                "={}",
                render::render(&identity::unbind(ast, &|q| lines.of(sheet_id, q)))
            )),
            Err(_) => verbatim(),
        }
    }

    /// Reconstruct the formula-bar text for a stored CRDT value of a cell of
    /// `sheet_id`. Each line is rendered at its position
    /// ([`formula_source`](Self::formula_source)), and each `#id` qualifier
    /// through the current `sheet_id -> name` map (`#s0!A1` -> `Data!A1`). A
    /// rename or an insert is then reflected immediately, with no CRDT
    /// mutation. A deleted sheet stays in `#id` form, signalling the dangling
    /// reference. Plain text passes through.
    pub(super) fn formula_display(
        &self,
        stored: &CellText<StoredForm>,
        sheet_id: &Id<Sheet>,
        lines: &SheetLines<'_>,
    ) -> CellText<DisplayForm> {
        let source = self.formula_source(stored, sheet_id, lines);
        let verbatim = || CellText::<DisplayForm>::new(source.as_str().to_owned());
        let Some(body) = source.formula_body() else {
            return verbatim();
        };
        // The canonical id qualifier is the only other `#` we persist in `v`.
        if !body.contains('#') {
            return verbatim();
        }
        let id_to_name = |id: &Id<Sheet>| self.sheet_id_to_name.get(id).cloned();
        match parse_formula(body) {
            Ok(ast) => CellText::<DisplayForm>::new(format!(
                "={}",
                render::render(&render::to_display_form(ast, &id_to_name))
            )),
            Err(_) => verbatim(),
        }
    }

    /// The key and the text the engine was fed for `cell` of `sheet`, laid out
    /// as `index`. It is the first key the map holds, as every reader takes it
    /// (`TRAME-279`).
    pub(super) fn fed_text(
        &self,
        cell: CellId,
        sheet: &Id<Sheet>,
        index: &SheetIndex,
    ) -> Option<(document::CellKey, String)> {
        let at = index.pos_of(&cell.row_uid()?, &cell.col_uid()?)?;
        let map = self.sheet_map(SheetRoot::Cells, sheet);
        index
            .keys_at(at)
            .into_iter()
            .find_map(|key| text_at(&map, &key).map(|text| (key, text)))
    }

    /// The map `root` of `sheet`. One copy serves every reader and writer: it
    /// stays out of line for the size of the Main instance.
    #[inline(never)]
    pub(super) fn sheet_map(&self, root: SheetRoot, sheet: &Id<Sheet>) -> loro::LoroMap {
        self.doc.get_map(SheetContainer::of(root, sheet).as_str())
    }

    /// The row and column order of every sheet, built on first use (see
    /// [`SheetLines`]).
    pub(super) fn sheet_lines(&self) -> SheetLines<'_> {
        SheetLines {
            state: self,
            built: self.sheets_by_idx.iter().map(|_| OnceCell::new()).collect(),
        }
    }

    /// Mint a fresh, peer-scoped row/column [`Uid`] (`trame-rows-and-columns`).
    /// The pair
    /// `(document PeerID, per-session counter)` is unique across peers, so
    /// concurrent materialize/insert ops never collide. `None` once the session
    /// has minted its last counter: a repeated uid would make two lines one.
    pub(super) fn mint_uid(&mut self) -> Option<Uid> {
        let Some(counter) = self.uid_counter else {
            tracing::warn!("[Logic] the session has no fresh row or column uid; write dropped");
            return None;
        };
        self.uid_counter = counter.next();
        Some(Uid {
            peer: ambre_core::PeerId::new(self.doc.peer_id()),
            counter,
        })
    }

    /// Ensure the cell `at` is materialized (its row and column exist in the
    /// `rows_/cols_` lists) and return the `(row_lid, col_lid)` pair to key the
    /// cell with. Extends the dense used range by pushing one element per new
    /// line, each line under a uid derived from the line before it. The write is refused when the
    /// jump past the high-water mark exceeds [`MATERIALIZE_ROWS`]. It is refused
    /// too when the session cannot mint every uid the cell needs. Every uid is minted
    /// before the first push, so a refusal for want of one pushes no line.
    pub(super) fn materialize(&mut self, at: CellPos) -> Result<(Uid, Uid), Unmaterialized> {
        let (rows, cols) = (self.index.row_len(), self.index.col_len());
        if at.row.len_from(rows.as_end()) >= MATERIALIZE_ROWS
            || at.col.len_from(cols.as_end()) >= MATERIALIZE_COLS
        {
            tracing::warn!(
                "[Logic] materialize {at:?} exceeds cap past hwm \
                 (rows {rows:?}, cols {cols:?}); write dropped",
            );
            return Err(Unmaterialized::BeyondCap);
        }
        let before = self.uid_counter;
        let mut row_uids = Vec::new();
        let mut next_row = rows.as_end();
        let mut col_uids = Vec::new();
        let mut next_col = cols.as_end();
        let minted = loop {
            if next_row <= at.row {
                let Some(uid) = self.mint_uid() else {
                    break false;
                };
                row_uids.push(uid);
                next_row += Len::<Row>::ONE;
            } else if next_col <= at.col {
                let Some(uid) = self.mint_uid() else {
                    break false;
                };
                col_uids.push(uid);
                next_col += Len::<Col>::ONE;
            } else {
                break true;
            }
        };
        if !minted {
            // No uid minted here reached the document: hand them back.
            self.uid_counter = before;
            return Err(Unmaterialized::IdsExhausted);
        }
        let grew = !row_uids.is_empty() || !col_uids.is_empty();
        // Each minted id names the element that carries a line, never the line
        // itself. The line takes a uid derived from the line before it. So two
        // peers writing at once in one new line add one line (`TRAME-261`).
        let row_ids: Vec<ElementId> = row_uids.into_iter().map(ElementId::minted).collect();
        let col_ids: Vec<ElementId> = col_uids.into_iter().map(ElementId::minted).collect();
        let axes = Axes::of(&self.doc, &self.active_sheet);
        let (Some(rows), Some(cols)) = (
            axes.plan::<Row>(&self.index, &row_ids),
            axes.plan::<Col>(&self.index, &col_ids),
        ) else {
            self.uid_counter = before;
            return Err(Unmaterialized::IdsExhausted);
        };
        // A refused push leaves the index as the lines that landed; the resolve
        // below then answers the refusal.
        let _ = axes
            .grow(&mut self.index, rows)
            .and_then(|()| axes.grow(&mut self.index, cols));
        // A formula that read a position past the used range now reads a
        // line, as a reseed would bind it (`TRAME-289`).
        if grew {
            self.bind_grown_readers();
        }
        // Commit the implicit scaffolding under the excluded origin so it stays
        // OUT of the undo stack (see `CommitOrigin::Materialize`). A cell edit's intent
        // is the value, not the row/column placeholders it forced into existence.
        // Keeping those off the stack means undo reverts only the value. On redo,
        // the cell's key then still resolves to the same (never-removed) list
        // element ids. Without this split, Loro would recreate those elements with
        // fresh ids on redo and orphan the cell. A no-op when nothing grew.
        if grew {
            self.doc
                .set_next_commit_origin(ambre_core::crdt::CommitOrigin::Materialize.as_str());
            self.doc.commit();
        }
        self.index.resolve(at).ok_or(Unmaterialized::Unwritten)
    }

    /// Add every line the cells of `lands` need, before the first is written.
    /// A growth reads the whole record of the lines, so one per line would cost
    /// the square of the lines of a paste (`TRAME-442`). A cell too far past
    /// the lines the ones before it need adds none, as [`Self::materialize`]
    /// refuses it. Its own write reports that.
    pub(super) fn add_lines_for(&mut self, lands: impl Iterator<Item = CellPos>) {
        let (rows, cols) = (self.index.row_len(), self.index.col_len());
        let (mut next_row, mut next_col) = (rows.as_end(), cols.as_end());
        for at in lands {
            if at.row.len_from(next_row) < MATERIALIZE_ROWS
                && at.col.len_from(next_col) < MATERIALIZE_COLS
            {
                next_row = next_row.max(at.row + Len::<Row>::ONE);
                next_col = next_col.max(at.col + Len::<Col>::ONE);
            }
        }
        // One growth takes no more lines than the cap, so a longer paste takes
        // several.
        loop {
            let (rows, cols) = (self.index.row_len(), self.index.col_len());
            let row_end = next_row.min(rows.as_end() + MATERIALIZE_ROWS);
            let col_end = next_col.min(cols.as_end() + MATERIALIZE_COLS);
            if row_end == rows.as_end() && col_end == cols.as_end() {
                return;
            }
            let (Some(row), Some(col)) = (row_end.prev(), col_end.prev()) else {
                return;
            };
            if self.materialize(CellPos::new(row, col)).is_err() {
                return;
            }
        }
    }

    /// Compile again each formula that reads, by a position, a line the
    /// active sheet just gained. The compile binds the position to the line,
    /// as a full reseed does. The next edit then finds the dependency on the
    /// line's cell, and not on a position (`TRAME-289`). A compile that meets
    /// a cycle reseeds, so the feed order decides which cell is refused.
    fn bind_grown_readers(&mut self) {
        let bound = self.engine.bound_by_growth(ACTIVE_SHEET, &self.index);
        if bound.is_empty() {
            return;
        }
        let mut indices = self.other_engine_indices();
        let mut reread = Vec::with_capacity(bound.len());
        for cell in bound {
            let index = if cell.sheet == ACTIVE_SHEET {
                &self.index
            } else {
                let Some(index) = indices.get(&cell.sheet) else {
                    continue;
                };
                index
            };
            let Some((_, text)) = self
                .sheets_by_idx
                .get(cell.sheet.to_usize())
                .and_then(|sheet| self.fed_text(cell, sheet, index))
            else {
                continue;
            };
            reread.push((cell, CellText::<StoredForm>::new(text)));
        }
        // The active sheet's layout is lent to the engine for the call, not
        // copied, as the structural step lends it.
        indices.insert(ACTIVE_SHEET, std::mem::take(&mut self.index));
        let ctx = TrameCtx {
            engine_sheet_by_name: &self.engine_sheet_by_name,
            engine_sheet_by_id: &self.engine_sheet_by_id,
            named: &self.named,
        };
        self.engine
            .apply_structural(&HashSet::default(), &reread, &indices, &ctx);
        if let Some(index) = indices.remove(&ACTIVE_SHEET) {
            self.index = index;
        }
    }

    /// Rebuild [`Self::index`] from the active sheet's `rows_/cols_` lists.
    /// Called after any import, where peers' (or our own persisted) structural
    /// ops may have added rows/columns the cache does not yet know about.
    pub(super) fn rebuild_index(&mut self) {
        self.index = self.axes().index();
        self.engine.moved();
        self.note_index_read(&self.index);
    }

    /// Build the per-sheet position<->uid index map the formula engine needs to
    /// resolve references. The active sheet is local index 0 (reusing the
    /// maintained [`Self::index`]); other sheets are rebuilt on demand. Local
    /// indices match [`Self::sheets_by_idx`] (active pinned first).
    pub(super) fn engine_indices(&self) -> EngineLayouts {
        let mut m = HashMap::default();
        for (idx, id) in self.sheets_by_idx.iter().enumerate() {
            let index = if idx == ACTIVE_SHEET.to_usize() {
                self.index.clone()
            } else {
                self.build_sheet_index(id)
            };
            m.insert(Pos::<EngineSheet>::from_usize(idx), index);
        }
        m
    }

    /// Engine [`CellId`] for the cell `at` on the active sheet (local index
    /// 0). Each axis binds to its row/column `Uid` when materialized, else stays
    /// a virtual grid position.
    pub(super) fn active_cell_id(&self, at: CellPos) -> CellId {
        CellId::new(
            ACTIVE_SHEET,
            self.active_line(at.row),
            self.active_line(at.col),
        )
    }

    /// The engine id of one line of the active sheet: its own, or its place
    /// past the used range.
    pub(super) fn active_line<L: document::Line>(&self, at: Pos<L>) -> AxisId<Pos<L>> {
        L::uid(&self.index, at).map_or(AxisId::Virtual(at), AxisId::Bound)
    }

    /// One [`TrameEvent::Error`] per kind of refused write since the last call,
    /// the refusals cleared.
    pub(super) fn take_write_refusals(&mut self) -> Vec<TrameEvent> {
        let refusals = std::mem::take(&mut self.write_refusals);
        let beyond_cap = refusals
            .iter()
            .filter(|r| **r == WriteRefusal::BeyondCap)
            .count();
        let spent = refusals.contains(&WriteRefusal::IdsExhausted);
        let unwritten_lines = refusals.contains(&WriteRefusal::Unwritten);
        let past_largest = refusals.contains(&WriteRefusal::PastLargestNumber);
        // The first cell a rule refused names that rule (`TRAME-FEAT-081`).
        let invalid = refusals.iter().find_map(|r| match r {
            WriteRefusal::Invalid { at, message } => Some(TrameEvent::ValidationError {
                version: self.served_version,
                row: at.row,
                col: at.col,
                message: message.clone(),
            }),
            _ => None,
        });
        // The first protection names the range, with the count of every cell
        // left (`TRAME-FEAT-102`).
        let left = ambre_core::Count::of(
            refusals
                .iter()
                .filter(|r| matches!(r, WriteRefusal::Protected { .. }))
                .count(),
        );
        let denied = refusals.iter().find_map(|r| match r {
            WriteRefusal::Protected { at, by } => Some(self.denied(*at, by, left)),
            _ => None,
        });
        let mut unknown: Vec<SheetName> = refusals
            .into_iter()
            .filter_map(|r| match r {
                WriteRefusal::UnknownSheet(name) => Some(name),
                WriteRefusal::BeyondCap
                | WriteRefusal::IdsExhausted
                | WriteRefusal::Unwritten
                | WriteRefusal::PastLargestNumber
                | WriteRefusal::Invalid { .. }
                | WriteRefusal::Protected { .. } => None,
            })
            .collect();
        unknown.sort_unstable();
        unknown.dedup();
        let mut events = Vec::new();
        if beyond_cap > 0 {
            events.push(TrameEvent::Error {
                refusal: crate::message::TrameRefusal::BeyondCap(ambre_core::Count::of(beyond_cap)),
            });
        }
        if spent {
            events.push(ids_exhausted());
        }
        if unwritten_lines {
            events.push(unwritten());
        }
        if past_largest {
            events.push(TrameEvent::Error {
                refusal: crate::message::TrameRefusal::PastLargestNumber,
            });
        }
        events.extend(unknown.into_iter().map(|name| TrameEvent::Error {
            refusal: crate::message::TrameRefusal::UnknownSheet(name),
        }));
        events.extend(invalid);
        events.extend(denied);
        events
    }
}

/// The row and column order of every sheet, for the rewrites between a stored
/// formula and its positions (`TRAME-228`). The active sheet reads the
/// maintained index. Another sheet's index is built from its lists on first
/// read, then kept for the life of this value.
pub(super) struct SheetLines<'a> {
    state: &'a TrameState,
    built: Vec<OnceCell<SheetIndex>>,
}

impl SheetLines<'_> {
    /// The index a reference of a formula on `sheet_id` reads: its qualifier's
    /// sheet, else the formula's own. `None` for a sheet that does not exist.
    pub(super) fn of(
        &self,
        sheet_id: &Id<Sheet>,
        q: Option<&SheetQualifier>,
    ) -> Option<&SheetIndex> {
        let state = self.state;
        let idx = match q {
            None => state.engine_sheet_by_id.get(sheet_id),
            Some(SheetQualifier::Id(id)) => state.engine_sheet_by_id.get(id),
            Some(SheetQualifier::Name(name)) => state.engine_sheet_by_name.get(&name.key()),
        }
        .copied()?;
        if idx == ACTIVE_SHEET {
            return Some(&state.index);
        }
        let id = state.sheets_by_idx.get(idx.to_usize())?;
        let cell = self.built.get(idx.to_usize())?;
        Some(cell.get_or_init(|| state.build_sheet_index(id)))
    }
}

/// The text the key `key` of `map` holds. `None` for no value, or one that is
/// no text.
#[inline(never)]
pub(super) fn text_at(map: &loro::LoroMap, key: &document::CellKey) -> Option<String> {
    match map.get(key.as_str())?.get_deep_value() {
        LoroValue::String(text) => Some(text.to_string()),
        _ => None,
    }
}

/// The value a reader shows for the cell at `at` of `map`: the first key of
/// [`SheetIndex::keys_at`] the map holds (`TRAME-279`).
pub(super) fn cell_value(
    map: &loro::LoroMap,
    index: &SheetIndex,
    at: CellPos,
) -> Option<LoroValue> {
    index
        .keys_at(at)
        .iter()
        .find_map(|key| map.get(key.as_str()))
        .map(|v| v.get_deep_value())
}

/// The entries of a cell, style or merge map a reader shows (`TRAME-279`).
/// Each key reads on the cell of its two elements, and a key whose element is
/// gone reads nowhere. Of two keys on one cell, the smaller [`CellRank`] wins:
/// the one written under the visible element of each line. The other stays in
/// the document, unseen. The entries come back in key order, so a caller that
/// feeds them to the engine feeds them alike on every peer. The flag says
/// whether a key no build writes was skipped (`SCHEMA-003`).
pub(super) fn shown_cells<'a>(
    index: &SheetIndex,
    entries: impl IntoIterator<Item = (&'a String, &'a LoroValue)>,
) -> (Vec<(CellPos, &'a String, &'a LoroValue)>, LineRead) {
    let mut read = LineRead::Clean;
    let mut best: HashMap<CellPos, (CellRank, &'a String, &'a LoroValue)> = HashMap::default();
    for (key, value) in entries {
        if parse_cell_key(key).is_none() {
            read = LineRead::Skipped;
            continue;
        }
        let Some((at, rank)) = index.place(key) else {
            continue;
        };
        match best.get(&at) {
            Some((held, ..)) if *held <= rank => {}
            _ => {
                best.insert(at, (rank, key, value));
            }
        }
    }
    let mut cells: Vec<_> = best
        .into_iter()
        .map(|(at, (_, key, value))| (at, key, value))
        .collect();
    cells.sort_unstable_by(|a, b| a.1.cmp(b.1));
    (cells, read)
}
