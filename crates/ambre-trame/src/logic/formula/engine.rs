//! Formula engine -- orchestrates parsing, compilation, dependency tracking,
//! and evaluation for all formula cells in a Trame document.
//!
//! Owns the `DependencyGraph` (petgraph), `BytecodeCache`, formula result cache,
//! and the `dirty` set. `compute_all_dirty()` is the single entry point for
//! recomputation: topological sort on the cell DAG -> recompile stale bytecode
//! -> evaluate via the stack VM. All state is keyed by the uid-anchored
//! [`CellId`]; the host passes the current per-sheet indices on every call so
//! references resolve against live positions.

use crate::logic::formula::text::CellText;
use crate::logic::hash::{HashMap, HashSet};
use std::cell::RefCell;

use petgraph::visit::Topo;

use super::cache::BytecodeCache;
use super::dag::DependencyGraph;
use super::placed::{Placed, Touch, Touched};
use super::text::StoredForm;
use super::types::{AxisId, CellId, CellValue, EngineSheet, FormulaCtx};
use super::vm::{EvalContext, FilteredRows};
use crate::logic::document::SheetIndex;
use ambre_bus::{Col, Row};
use ambre_core::index::Pos;
use ambre_core::{Instant, Seq, SheetDateTime, TimeSpan};

/// Whether the engine holds what a reseed would, once a group of writes is
/// computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Writes {
    /// The dirty cells say all that is left to compute.
    Followed,
    /// Only a reseed can tell: a write reached a cell the engine must not
    /// hold.
    NeedReseed,
}

/// What a step does with the formulas of the lines it removes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Removal {
    /// Drop them: a peer's step, which no local undo writes back.
    Drop,
    /// Park each one for the undo that writes its text back (`TRAME-300`):
    /// a local edit, or a step of the local history.
    Park,
}

/// A state of the values and of the lines they stand on.
pub enum EngineRevision {}

impl ambre_core::SeqKind for EngineRevision {
    type IssueRight = ();
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("EngineRevision");
}

/// Central orchestrator for the Trame formula engine.
pub struct FormulaEngine {
    /// Two-level dependency graph (cell-to-cell + ranges).
    pub deps: DependencyGraph,
    /// Compiled bytecode cache with incremental recompilation.
    pub bytecode: BytecodeCache,
    /// Persisted evaluation results keyed by `CellId`.
    pub formula_cache: RefCell<HashMap<CellId, CellValue>>,
    /// Cells that need re-evaluation (directly edited or downstream of an edit).
    pub dirty: HashSet<CellId>,
    /// Every cell whose text or value the engine took or computed since the
    /// caller last cleared the set. The caller names them to the view
    /// (`TRAME-284`).
    pub changed: HashSet<CellId>,
    /// The rows the shared filter hides on each sheet, which `SUBTOTAL`
    /// skips (`TRAME-061`).
    filtered: FilteredRows,
    /// What the writes since [`take_writes`](Self::take_writes) leave to do.
    writes: Writes,
    /// The state of the values, for a reader that keeps what it computed over
    /// many of them (`TRAME-434`). Each change of a value or of a line moves
    /// it on.
    revision: Seq<EngineRevision>,
    /// The cells the tables work out (`PIVOT-012`).
    pub(in crate::logic) placed: Placed,
    /// The cells that changed since the tables last looked.
    pub(super) touched: Touched,
}

impl FormulaEngine {
    pub fn new() -> Self {
        Self {
            deps: DependencyGraph::new(),
            bytecode: BytecodeCache::new(),
            formula_cache: RefCell::new(HashMap::default()),
            dirty: HashSet::default(),
            changed: HashSet::default(),
            filtered: FilteredRows::default(),
            writes: Writes::Followed,
            revision: Seq::ZERO,
            placed: Placed::default(),
            touched: Touched::default(),
        }
    }

    /// Drop all formula state. Used before a full reseed. What the writes
    /// leave to do stays: a batch may reseed between two of its writes.
    pub fn reset(&mut self) {
        *self = Self {
            writes: self.writes,
            revision: self.revision.next(),
            ..Self::new()
        };
    }

    /// Notify the engine that `cell`'s raw text changed.
    pub fn on_cell_changed(
        &mut self,
        cell: CellId,
        raw: CellText<StoredForm>,
        indices: &HashMap<Pos<EngineSheet>, SheetIndex>,
        ctx: &dyn FormulaCtx,
    ) {
        // The same text compiles to the same bytecode and computes the same
        // value: nothing downstream changes either (`TRAME-212`).
        if self.bytecode.compiled_from(cell, &raw) {
            return;
        }
        let downstream = self.deps.collect_dirty(cell, indices);
        self.dirty.extend(downstream);
        self.take_text(cell, raw, indices, ctx);
    }

    /// The state of the values and of the lines.
    pub fn revision(&self) -> Seq<EngineRevision> {
        self.revision
    }

    /// Note that a value changed, or a line of the sheet on screen.
    pub fn moved(&mut self) {
        self.revision = self.revision.next();
    }

    /// The finite numbers the cells of `rows` and `cols` hold, row by row. The
    /// caller reads each line once, not once per cell (`TRAME-434`).
    pub fn numbers(
        &self,
        sheet: Pos<EngineSheet>,
        rows: impl ExactSizeIterator<Item = AxisId<Pos<Row>>>,
        cols: &[AxisId<Pos<Col>>],
    ) -> Vec<f64> {
        let cache = self.formula_cache.borrow();
        let mut numbers = Vec::with_capacity(cache.len().min(rows.len() * cols.len()));
        for row in rows {
            for col in cols {
                if let Some(CellValue::Number(n)) = cache.get(&CellId::new(sheet, row, *col))
                    && n.is_finite()
                {
                    numbers.push(*n);
                }
            }
        }
        numbers
    }

    /// Note a write the engine cannot follow, so the caller reseeds.
    pub fn need_reseed(&mut self) {
        self.writes = Writes::NeedReseed;
    }

    /// What the writes since the last call leave to do.
    pub fn take_writes(&mut self) -> Writes {
        std::mem::replace(&mut self.writes, Writes::Followed)
    }

    /// Feed `cell` its text in a reseed, after [`Self::reset`]. Every cell of
    /// the workbook is fed and marked dirty, so no cell walks its readers. A
    /// walk per cell made an open cost the cells fed times the ranges
    /// registered (`TRAME-342`, audit `W438`).
    pub fn seed_cell(
        &mut self,
        cell: CellId,
        raw: CellText<StoredForm>,
        indices: &HashMap<Pos<EngineSheet>, SheetIndex>,
        ctx: &dyn FormulaCtx,
    ) {
        self.take_text(cell, raw, indices, ctx);
    }

    /// Take the text `raw` of `cell` and mark the cell dirty, with no walk of
    /// the cells it dirties. The caller walks them, and has checked that
    /// `raw` is not the text the cell compiled from.
    fn take_text(
        &mut self,
        cell: CellId,
        raw: CellText<StoredForm>,
        indices: &HashMap<Pos<EngineSheet>, SheetIndex>,
        ctx: &dyn FormulaCtx,
    ) {
        self.changed.insert(cell);
        self.touched.note(cell, Touch::Text);
        self.bytecode.invalidate(cell);
        self.dirty.insert(cell);

        // Plain (non-formula) cells never go through the VM, so their value must
        // be published here for formula references to resolve. It is read
        // before the cache takes the text.
        let plain = (!raw.is_formula()).then(|| (!raw.is_empty()).then(|| literal_value(&raw)));
        let rejected = self
            .bytecode
            .recompile_if_stale(cell, raw, indices, &mut self.deps, ctx);

        self.moved();
        if let Some(literal) = plain {
            let mut cache = self.formula_cache.borrow_mut();
            match literal {
                Some(value) => cache.insert(cell, value),
                None => cache.remove(&cell),
            };
        } else if let Some(err @ CellValue::Error(_)) = rejected {
            // A formula that does not parse has no bytecode, so the VM
            // pass will not overwrite the cache. Publish the error here, else the
            // cell keeps displaying the result of its previous text.
            self.formula_cache.borrow_mut().insert(cell, err);
        }
    }

    /// Mark every formula cell and every cached plain cell dirty. Used after a
    /// structural reorder (sort) that keeps the uid-anchored bytecode intact. The
    /// references resolve to fresh positions, so a recompute makes results follow
    /// the moved data without re-parsing any cell text.
    pub fn mark_all_dirty(&mut self) {
        let cells: Vec<CellId> = self
            .bytecode
            .cells()
            .copied()
            .chain(self.formula_cache.borrow().keys().copied())
            .collect();
        self.dirty.extend(cells);
    }

    /// The formulas a structural edit must re-read, given the cells it removed.
    ///
    /// Two kinds qualify. A formula that reads a removed cell names a line that
    /// is gone, so its text and its value change. A formula that reads
    /// positions may move with any edit ([`BytecodeCache::positional`]). Any
    /// other formula reads its cells by their lines, which the edit leaves in
    /// place, so neither its text nor its value changes. The search costs the
    /// edges out of the removed cells and the positional formulas, never the
    /// whole graph (`TRAME-280`).
    pub fn structural_reach(&self, removed: &HashSet<CellId>) -> Vec<CellId> {
        let mut reach: HashSet<CellId> = HashSet::default();
        for cell in removed {
            let Some(&node) = self.deps.cell_to_node.get(cell) else {
                continue;
            };
            reach.extend(
                self.deps
                    .cell_dag
                    .neighbors_directed(node, petgraph::Direction::Outgoing)
                    .map(|n| self.deps.cell_dag[n]),
            );
        }
        reach.extend(self.bytecode.positional().copied());
        reach.retain(|cell| !removed.contains(cell));
        reach.into_iter().collect()
    }

    /// The formulas a write that added lines to `sheet` binds. Each one reads
    /// a cell of `sheet` by a position past the used range. `index`, the
    /// layout after the write, now holds a line there. A full reseed binds
    /// that position to the line, so each one compiles again (`TRAME-289`).
    /// The search costs the formulas that read a virtual axis, never the
    /// whole cache.
    pub fn bound_by_growth(&self, sheet: Pos<EngineSheet>, index: &SheetIndex) -> Vec<CellId> {
        self.bytecode
            .unbound()
            .filter(|cell| {
                self.bytecode.get(cell).is_some_and(|bc| {
                    bc.cell_deps
                        .iter()
                        .any(|dep| dep.sheet == sheet && dep.binds_in(index))
                })
            })
            .copied()
            .collect()
    }

    /// Carry the engine across one structural edit, without a reseed.
    ///
    /// `removed` are the cells of the lines the edit removed, and `reread` the
    /// formulas [`structural_reach`](Self::structural_reach) named, each with
    /// its text after the edit. Each removed cell is cleared, each formula of
    /// `reread` compiles again from its text, and the dirty cells recompute.
    pub fn apply_structural(
        &mut self,
        removed: &HashSet<CellId>,
        reread: &[(CellId, CellText<StoredForm>)],
        indices: &HashMap<Pos<EngineSheet>, SheetIndex>,
        ctx: &dyn FormulaCtx,
    ) {
        self.apply_remote(removed, reread, &[], Removal::Park, indices, ctx);
    }

    /// Carry the engine across a remote batch, without a reseed
    /// (`TRAME-282`).
    ///
    /// `removed` and `reread` are what a structural edit of the batch leaves,
    /// as for [`apply_structural`](Self::apply_structural). `written` are the
    /// cells the batch wrote, each with the text it now shows, which no
    /// formula of `reread` repeats. A written cell compiles from its text as
    /// a local write does, so a text it already compiled from costs nothing
    /// (`TRAME-212`). `removal` says whether the formulas of `removed` stay
    /// parked for an undo (`TRAME-300`).
    pub fn apply_remote(
        &mut self,
        removed: &HashSet<CellId>,
        reread: &[(CellId, CellText<StoredForm>)],
        written: &[(CellId, CellText<StoredForm>)],
        removal: Removal,
        indices: &HashMap<Pos<EngineSheet>, SheetIndex>,
        ctx: &dyn FormulaCtx,
    ) {
        self.clear_cells(removed, removal, indices, ctx);
        for (cell, _) in reread {
            self.bytecode.forget_source(*cell);
        }
        // Each cell takes its text, then one walk dirties what they all
        // reach. The walk reads the graph once every cell compiled. A compile
        // changes only the edges into a cell it took, and that cell is dirty
        // already. So the walk reaches what a walk per cell reached.
        let mut taken = Vec::with_capacity(reread.len() + written.len());
        for (cell, raw) in reread.iter().chain(written) {
            // The same text compiles to the same bytecode (`TRAME-212`).
            if self.bytecode.compiled_from(*cell, raw) {
                continue;
            }
            taken.push(*cell);
            self.take_text(*cell, raw.clone(), indices, ctx);
        }
        let downstream = self.deps.collect_dirty_from(&taken, indices);
        self.dirty.extend(downstream);
        // A removed cell kept its node while a formula still read it. Each of
        // those formulas compiled again above and reads it no more.
        for &cell in removed {
            self.deps.drop_if_isolated(cell);
        }
        self.compute_dirty_closure(indices);
    }

    /// Clear each cell of `removed` the engine knows, as an empty write to
    /// each would. The cells their removal dirties are walked once for the
    /// whole set, not once per cell. The walk reads the graph before any cell
    /// is cleared. A clear drops only the edges into a cleared cell. The walk
    /// from that cell reaches what lies past it all the same. Under
    /// [`Removal::Park`] each formula is parked before it is cleared.
    fn clear_cells(
        &mut self,
        removed: &HashSet<CellId>,
        removal: Removal,
        indices: &HashMap<Pos<EngineSheet>, SheetIndex>,
        ctx: &dyn FormulaCtx,
    ) {
        let known: Vec<CellId> = removed
            .iter()
            .copied()
            .filter(|cell| self.knows(*cell))
            .collect();
        if known.is_empty() {
            return;
        }
        self.moved();
        let downstream = self.deps.collect_dirty_from(&known, indices);
        for cell in known {
            self.changed.insert(cell);
            self.touched.note(cell, Touch::Text);
            self.dirty.insert(cell);
            if removal == Removal::Park {
                self.bytecode.park(cell);
            }
            // The empty text drops the bytecode, the source and the
            // dependencies, as the edit path does.
            self.bytecode.invalidate(cell);
            let _ = self.bytecode.recompile_if_stale(
                cell,
                CellText::new(String::new()),
                indices,
                &mut self.deps,
                ctx,
            );
            self.formula_cache.get_mut().remove(&cell);
        }
        self.dirty.extend(downstream);
    }

    /// Whether the engine holds anything for `cell`: a value, bytecode or a
    /// node of the graph.
    fn knows(&self, cell: CellId) -> bool {
        self.formula_cache.borrow().contains_key(&cell)
            || self.bytecode.get(&cell).is_some()
            || self.deps.cell_to_node.contains_key(&cell)
    }

    /// Recompute the `dirty` set in topological order of the graph that the
    /// dirty cells induce, never walking the rest of the graph.
    ///
    /// The evaluation pass reads each cell it needs on demand and keeps what
    /// it computed, so the order changes no value. It is still topological, so
    /// a cell reads each dependency computed once. No such order reaches a
    /// loop: its cells, and those past it, are evaluated last.
    pub(super) fn compute_dirty_closure(
        &mut self,
        indices: &HashMap<Pos<EngineSheet>, SheetIndex>,
    ) {
        let dag = &self.deps.cell_dag;
        let mut nodes: Vec<petgraph::graph::NodeIndex> = self
            .dirty
            .iter()
            .filter_map(|cell| self.deps.cell_to_node.get(cell))
            .copied()
            .collect();
        nodes.sort_unstable();
        let inside: HashSet<petgraph::graph::NodeIndex> = nodes.iter().copied().collect();
        let mut waiting: HashMap<petgraph::graph::NodeIndex, usize> = nodes
            .iter()
            .map(|&n| {
                let deps = dag
                    .neighbors_directed(n, petgraph::Direction::Incoming)
                    .filter(|d| inside.contains(d))
                    .count();
                (n, deps)
            })
            .collect();
        let mut ready: Vec<_> = nodes
            .iter()
            .rev()
            .copied()
            .filter(|n| waiting.get(n) == Some(&0))
            .collect();

        let mut results: Vec<(CellId, CellValue)> = Vec::new();
        {
            let cache_ref = self.formula_cache.borrow();
            let mut ctx = EvalContext::new(&self.bytecode, &cache_ref, indices, now_serial());
            ctx.filtered = Some(&self.filtered);
            ctx.placed = Some(&self.placed);
            while let Some(node) = ready.pop() {
                let cell = dag[node];
                if self.bytecode.get(&cell).is_some() {
                    results.push((cell, ctx.eval_cell(cell)));
                }
                for next in dag.neighbors_directed(node, petgraph::Direction::Outgoing) {
                    if let Some(left) = waiting.get_mut(&next) {
                        *left = left.saturating_sub(1);
                        if *left == 0 {
                            ready.push(next);
                        }
                    }
                }
            }
            for node in nodes {
                let cell = dag[node];
                if waiting.get(&node).is_some_and(|left| *left > 0)
                    && self.bytecode.get(&cell).is_some()
                {
                    results.push((cell, ctx.eval_cell(cell)));
                }
            }
        }

        if !results.is_empty() {
            self.moved();
        }
        let mut cache = self.formula_cache.borrow_mut();
        for (cell, value) in results {
            self.changed.insert(cell);
            note_value(&mut self.touched, &mut cache, cell, value);
        }
        self.dirty.clear();
    }

    /// The rows the shared filter hides on each sheet, as last taken.
    pub fn filtered_rows(&self) -> &FilteredRows {
        &self.filtered
    }

    /// Take the rows the shared filter hides on each sheet. When they change,
    /// every formula that totals shown rows, and every cell downstream of
    /// one, is marked dirty (`TRAME-061`). A pass costs one scan of the
    /// compiled formulas, and only on a change.
    pub fn set_filtered_rows(
        &mut self,
        rows: FilteredRows,
        indices: &HashMap<Pos<EngineSheet>, SheetIndex>,
    ) {
        if rows == self.filtered {
            return;
        }
        self.filtered = rows;
        let totals: Vec<CellId> = self
            .bytecode
            .cells()
            .copied()
            .filter(|cell| {
                self.bytecode
                    .get(cell)
                    .is_some_and(|code| code.reads_shown_rows())
            })
            .collect();
        for cell in totals {
            let downstream = self.deps.collect_dirty(cell, indices);
            self.dirty.extend(downstream);
            self.dirty.insert(cell);
        }
    }

    /// Recompute every cell in the `dirty` set in topological order.
    pub fn compute_all_dirty(&mut self, indices: &HashMap<Pos<EngineSheet>, SheetIndex>) {
        if self.dirty.is_empty() {
            return;
        }

        let mut results: Vec<(CellId, CellValue)> = Vec::new();

        {
            let cache_ref = self.formula_cache.borrow();
            let mut ctx = EvalContext::new(&self.bytecode, &cache_ref, indices, now_serial());
            ctx.filtered = Some(&self.filtered);
            ctx.placed = Some(&self.placed);

            let mut topo = Topo::new(&self.deps.cell_dag);
            while let Some(node) = topo.next(&self.deps.cell_dag) {
                let cell = self.deps.cell_dag[node];
                if !self.dirty.remove(&cell) {
                    continue;
                }
                let value = ctx.eval_cell(cell);
                results.push((cell, value));
            }
            // No topological order reaches a loop, nor what lies past it.
            for &cell in &self.dirty {
                if self.bytecode.get(&cell).is_some() {
                    results.push((cell, ctx.eval_cell(cell)));
                }
            }
        }

        if !results.is_empty() {
            self.moved();
        }
        let mut cache = self.formula_cache.borrow_mut();
        for (cell, value) in results {
            if self.bytecode.get(&cell).is_some() {
                self.changed.insert(cell);
                note_value(&mut self.touched, &mut cache, cell, value);
            }
        }

        // Whatever is left has no node in `cell_dag` and no formula: a plain
        // literal nobody references. Its cached value was published by
        // `on_cell_changed` and needs no recomputation, so just drop it from the
        // dirty set. (Re-reading and re-inserting it, as this loop once did, was
        // a no-op that read like a fixup.)
        self.dirty.clear();
    }

    /// Get the display text for a cell, or `None` if it has no cached result.
    pub fn evaluated_text(&self, cell: CellId) -> Option<String> {
        self.formula_cache
            .borrow()
            .get(&cell)
            .map(|v| v.to_display())
    }

    /// Get the evaluated [`CellValue`] for a cell (formula result or parsed
    /// literal), or `None` for a virtual/empty cell.
    pub fn evaluated_value(&self, cell: CellId) -> Option<CellValue> {
        self.formula_cache.borrow().get(&cell).cloned()
    }

    /// The value of `ast`, a positional formula of `sheet`, over the values
    /// the engine holds. It runs as a cell no other cell reads: no bytecode is
    /// kept, no dependency is noted and no value is cached. A conditional
    /// format tests a cell this way, its references already moved to that
    /// cell (`TRAME-FEAT-019`). A name or a sheet no tab carries reads as the
    /// parse error a cell would show.
    pub fn evaluate_detached(
        &self,
        ast: super::types::Expr,
        sheet: Pos<EngineSheet>,
        indices: &HashMap<Pos<EngineSheet>, SheetIndex>,
        resolve: &dyn FormulaCtx,
    ) -> CellValue {
        let resolved = match super::parser::resolve_refs(ast, sheet, resolve) {
            Ok(resolved) => resolved,
            Err(why) => return CellValue::Error(super::types::FormulaError::ParseError(why)),
        };
        let bytecode = super::compile::compile(&resolved, indices);
        let cache = self.formula_cache.borrow();
        let mut ctx = EvalContext::new(&self.bytecode, &cache, indices, now_serial());
        ctx.filtered = Some(&self.filtered);
        ctx.placed = Some(&self.placed);
        ctx.execute(&bytecode)
    }

    /// Whether `cell` has a formula (as opposed to plain text).
    pub fn is_formula_cell(&self, cell: CellId) -> bool {
        self.bytecode.get(&cell).is_some()
    }
}

/// Current wall-clock time as an Excel serial number. The integer part is the
/// day; the fractional part is the time of day.
///
/// Private to the engine: a recomputation reads it once and hands it to every
/// call, so no function can read the clock for itself (`TRAME-194`).
fn now_serial() -> Instant<SheetDateTime> {
    #[cfg(target_arch = "wasm32")]
    {
        // js_sys::Date::now() returns milliseconds since the Unix epoch.
        Instant::<SheetDateTime>::from_unix_days(TimeSpan::new(js_sys::Date::now() / 86_400_000.0))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::time::{SystemTime, UNIX_EPOCH};
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        Instant::<SheetDateTime>::from_unix_days(TimeSpan::new(secs / 86_400.0))
    }
}

/// Keep the value a pass computed for `cell`, and note it when it is another
/// one.
fn note_value(
    touched: &mut Touched,
    cache: &mut HashMap<CellId, CellValue>,
    cell: CellId,
    value: CellValue,
) {
    if !cache.get(&cell).is_some_and(|held| held.is_same(&value)) {
        touched.note(cell, Touch::Value);
    }
    cache.insert(cell, value);
}

/// Parse a plain cell's raw text into a literal [`CellValue`]. Text that
/// spells no finite number stays text (`TRAME-245`). A text after its quote
/// prefix is that text, even one that spells a number (`TRAME-IO-110`).
fn literal_value(raw: &CellText<StoredForm>) -> CellValue {
    if raw.literal() != raw.as_str() {
        return CellValue::Text(raw.literal().to_owned());
    }
    match super::types::finite_number(raw.as_str()) {
        Some(n) => CellValue::Number(n),
        None => CellValue::Text(raw.as_str().to_owned()),
    }
}

impl Default for FormulaEngine {
    fn default() -> Self {
        Self::new()
    }
}

/// The unit tests of the engine module.
#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
