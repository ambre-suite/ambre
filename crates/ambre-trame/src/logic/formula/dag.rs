//! Two-level dependency graph for spreadsheet formulas.
//!
//! Level 1 (`cell_dag`): cell-to-cell dependencies, loops included. Level 2
//! (`range_index`): range dependencies registered per sheet and scanned linearly. Each formula's range is tested for containment
//! of the changed cell through the current [`SheetIndex`] (MVP).
//!
//! Both levels are keyed by the uid-anchored [`CellId`], so that dependencies
//! survive structural reorder. A `=A1` edge points at the row/column `Uid`, not
//! a grid position.
//!
//! # Design rationale
//! If `=SUM(A1:A100)` created 100 edges in `petgraph`, an entire-column formula
//! would explode memory. Two-level resolution avoids this: ranges are stored
//! separately and checked for containment at dirty-collection time.

use crate::logic::hash::{HashMap, HashSet};
use ambre_bus::{CellPos, CellRect};
use ambre_core::index::Pos;

use petgraph::Direction;
use petgraph::stable_graph::StableGraph;
use petgraph::visit::EdgeRef;

use super::types::{AxisId, CellId, EngineSheet, RangeId};
use crate::logic::document::SheetIndex;

// -----------------------------------------------------------------------------
// DependencyGraph
// -----------------------------------------------------------------------------

pub struct DependencyGraph {
    /// Cell-to-cell graph. A directed edge `A -> B` means "B depends on A"
    /// (A is a dependency of B). It holds a cycle when a user wrote one, and
    /// a topological order then stops before it. Dirty propagation follows
    /// `A -> B` from a changed cell A to its dependents.
    pub cell_dag: StableGraph<CellId, ()>,
    /// Map from `CellId` to its node index in `cell_dag`.
    pub cell_to_node: HashMap<CellId, petgraph::graph::NodeIndex>,

    /// Range dependencies for each formula cell.
    pub range_deps: HashMap<CellId, Vec<RangeId>>,
    /// Reverse index: sheet ([`Pos<EngineSheet>`]) -> list of `(formula_cell, RangeId)`
    /// whose range lives on that sheet. MVP linear scan; Phase 2: 2D interval tree.
    pub range_index: HashMap<Pos<EngineSheet>, Vec<(CellId, RangeId)>>,
}

impl DependencyGraph {
    pub fn new() -> Self {
        Self {
            cell_dag: StableGraph::new(),
            cell_to_node: HashMap::default(),
            range_deps: HashMap::default(),
            range_index: HashMap::default(),
        }
    }

    /// Ensure a node exists for `cell` in `cell_dag`, returning its index.
    fn get_or_create_node(&mut self, cell: CellId) -> petgraph::graph::NodeIndex {
        *self
            .cell_to_node
            .entry(cell)
            .or_insert_with(|| self.cell_dag.add_node(cell))
    }

    /// Update the dependencies for `formula_cell`.
    ///
    /// Drops the previous dependencies, cell and range alike, then adds the
    /// new ones. The edges may close a loop: the graph keeps them, and the
    /// evaluation finds the cells on it (`TRAME-281`). So a write that opens
    /// the loop reaches each of them.
    pub fn update(
        &mut self,
        formula_cell: CellId,
        new_cell_deps: Vec<CellId>,
        new_range_deps: Vec<RangeId>,
    ) {
        let node = self.get_or_create_node(formula_cell);
        self.clear_incoming(node);
        self.clear_range_deps(formula_cell);

        // Add new cell edges: dep -> formula_cell (dependency points to the
        // formula that depends on it).
        for dep in &new_cell_deps {
            let dep_node = self.get_or_create_node(*dep);
            self.cell_dag.add_edge(dep_node, node, ());
        }

        if !new_range_deps.is_empty() {
            for dep in &new_range_deps {
                self.range_index
                    .entry(dep.sheet)
                    .or_default()
                    .push((formula_cell, dep.clone()));
            }
            self.range_deps.insert(formula_cell, new_range_deps);
        }
    }

    /// Drop the dependencies *of* `cell` -- the cells and ranges it reads --
    /// when it stops being a formula (cleared, or replaced by a literal).
    ///
    /// The node itself survives as long as something still points out of it. An
    /// edge `cell -> dependent` is owned by the *dependent*'s formula. Removing
    /// the node would silently unhook it, freezing that dependent on its last
    /// computed value. Only a node left with no edge at all is dropped.
    pub fn clear_deps(&mut self, cell: CellId) {
        if let Some(&node) = self.cell_to_node.get(&cell) {
            self.clear_incoming(node);
            if self.cell_dag.edges(node).next().is_none() {
                self.cell_dag.remove_node(node);
                self.cell_to_node.remove(&cell);
            }
        }
        self.clear_range_deps(cell);
    }

    /// Drop the node of `cell` once no edge touches it. A cell of a deleted
    /// line keeps its node while a formula still reads it. Once no formula
    /// reads it, the node goes: a full reseed never creates it.
    pub fn drop_if_isolated(&mut self, cell: CellId) {
        let Some(&node) = self.cell_to_node.get(&cell) else {
            return;
        };
        let touched = self
            .cell_dag
            .edges_directed(node, Direction::Incoming)
            .next()
            .is_some()
            || self.cell_dag.edges(node).next().is_some();
        if !touched {
            self.cell_dag.remove_node(node);
            self.cell_to_node.remove(&cell);
        }
    }

    /// Remove every edge pointing *into* `node`, that is, the dependencies its own
    /// formula declared. Outgoing edges (its dependents) are untouched.
    fn clear_incoming(&mut self, node: petgraph::graph::NodeIndex) {
        let incoming: Vec<_> = self
            .cell_dag
            .edges_directed(node, Direction::Incoming)
            .map(|e| e.id())
            .collect();
        for e in incoming {
            self.cell_dag.remove_edge(e);
        }
    }

    /// Unregister every range `cell` reads. Only the sheets its ranges sit
    /// on are walked, and a cell that reads no range walks none. A reseed
    /// clears each cell it feeds. A scan of every entry per cell made it cost
    /// the cells times the ranges (`TRAME-342`, audit `W438`).
    fn clear_range_deps(&mut self, cell: CellId) {
        let Some(deps) = self.range_deps.remove(&cell) else {
            return;
        };
        let sheets: HashSet<Pos<EngineSheet>> = deps.iter().map(|dep| dep.sheet).collect();
        for sheet in sheets {
            if let Some(entries) = self.range_index.get_mut(&sheet) {
                entries.retain(|(fc, _)| *fc != cell);
            }
        }
    }

    /// Collect all cells that must be marked dirty after `changed` is modified.
    ///
    /// Returns the transitive closure of downstream dependents across *both*
    /// levels. A single sweep does not suffice. A range dependent found at
    /// level 2 may itself sit inside another formula's range (`B1=SUM(A1:A3)`,
    /// `C1=SUM(B1:B3)`), a link the `cell_dag` does not carry. So newly dirtied
    /// cells are queued and re-expanded until the set reaches a fixpoint.
    ///
    /// Containment is tested per sheet: `indices` carries every sheet's index.
    /// A dependent reached through a cross-sheet edge lives on its own sheet,
    /// whose uids the edited cell's index knows nothing about.
    pub fn collect_dirty(
        &self,
        changed: CellId,
        indices: &HashMap<Pos<EngineSheet>, SheetIndex>,
    ) -> HashSet<CellId> {
        let mut dirty = self.collect_dirty_from(&[changed], indices);
        // `changed` is dirtied by its own caller; a formula sitting inside the
        // range it reads must not re-enter the set through level 2.
        dirty.remove(&changed);
        dirty
    }

    /// [`collect_dirty`](Self::collect_dirty) for every cell of `changed` in
    /// one walk, which may hold cells of `changed` too. Each cell is walked
    /// once, however many of `changed` reach it: a block of removed lines
    /// clears a thousand cells at once.
    pub fn collect_dirty_from(
        &self,
        changed: &[CellId],
        indices: &HashMap<Pos<EngineSheet>, SheetIndex>,
    ) -> HashSet<CellId> {
        let mut dirty = HashSet::default();
        // A reference typed past the used range kept its position, and the
        // line it named exists now. The edit reaches it under that position
        // too, else the formula keeps the value it read as empty (`TRAME-233`).
        let mut queue = Vec::with_capacity(changed.len());
        for cell in changed {
            queue.push(*cell);
            queue.extend(position_aliases(*cell, indices));
        }
        let mut seen: HashSet<CellId> = queue.iter().copied().collect();

        while let Some(cur) = queue.pop() {
            // Level 1: the cells that read `cur` directly. The queue walks
            // their own readers in turn, so the closure is complete. A `Dfs`
            // per cell clears a bit set over the whole graph. On a sheet of
            // 10k formulas, that is about 2 500 bytes per cell.
            if let Some(&node) = self.cell_to_node.get(&cur) {
                for n in self.cell_dag.neighbors(node) {
                    let Some(&cell) = self.cell_dag.node_weight(n) else {
                        continue;
                    };
                    if cell == cur {
                        continue;
                    }
                    dirty.insert(cell);
                    if seen.insert(cell) {
                        queue.push(cell);
                    }
                }
            }

            // Level 2: formulas on the same sheet whose range contains `cur`.
            // A range is keyed by row/column `Uid`s, so containment needs the
            // cell's bound uids; a virtual cell cannot be inside a range.
            if let (Some(row), Some(col)) = (cur.row_uid(), cur.col_uid())
                && let Some(entries) = self.range_index.get(&cur.sheet)
                && let Some(index) = indices.get(&cur.sheet)
            {
                for (formula_cell, dep) in entries {
                    if *formula_cell == cur || !dep.contains(row, col, index) {
                        continue;
                    }
                    dirty.insert(*formula_cell);
                    if seen.insert(*formula_cell) {
                        queue.push(*formula_cell);
                    }
                }
            }
        }
        dirty
    }

    /// The formulas that read a cell of `rect` themselves.
    pub(super) fn readers_in(
        &self,
        sheet: Pos<EngineSheet>,
        rect: CellRect,
        index: &SheetIndex,
    ) -> Vec<CellId> {
        let mut readers: HashSet<CellId> = HashSet::default();
        for (cell, &node) in &self.cell_to_node {
            let inside = cell.sheet == sheet
                && matches!(
                    (cell.row.pos(index), cell.col.pos(index)),
                    (Some(row), Some(col)) if rect.contains(CellPos::new(row, col))
                );
            if inside {
                readers.extend(
                    self.cell_dag
                        .neighbors(node)
                        .filter_map(|n| self.cell_dag.node_weight(n)),
                );
            }
        }
        for (cell, range) in self.range_index.get(&sheet).into_iter().flatten() {
            if range.meets(rect, index) {
                readers.insert(*cell);
            }
        }
        readers.into_iter().collect()
    }

    /// Number of nodes in the cell-level DAG. Only the tests read it.
    #[cfg(test)]
    pub fn node_count(&self) -> usize {
        self.cell_to_node.len()
    }
}

/// The ids a reference may hold for the bound cell `cell`: each axis kept as
/// the position it sits at today. Empty for a cell with a virtual axis, or one
/// whose lines its sheet index does not hold.
fn position_aliases(cell: CellId, indices: &HashMap<Pos<EngineSheet>, SheetIndex>) -> Vec<CellId> {
    let (Some(row), Some(col)) = (cell.row_uid(), cell.col_uid()) else {
        return Vec::new();
    };
    let Some(index) = indices.get(&cell.sheet) else {
        return Vec::new();
    };
    let Some(at) = index.pos_of(&row, &col) else {
        return Vec::new();
    };
    let (row_at, col_at) = (AxisId::Virtual(at.row), AxisId::Virtual(at.col));
    vec![
        CellId::new(cell.sheet, AxisId::Bound(row), col_at),
        CellId::new(cell.sheet, row_at, AxisId::Bound(col)),
        CellId::new(cell.sheet, row_at, col_at),
    ]
}

impl Default for DependencyGraph {
    fn default() -> Self {
        Self::new()
    }
}

// -----------------------------------------------------------------------------
// Tests
// -----------------------------------------------------------------------------

/// The unit tests of the dag module.
#[cfg(test)]
#[path = "dag_tests.rs"]
mod tests;
