use super::super::test_index::indices_with;
use super::super::types::{ACTIVE_SHEET, AxisId, RangeEndpoint};
use super::*;
use crate::logic::document::SheetIndex;
use crate::logic::document::Uid;

/// Bound cell at grid `(row, col)` on sheet 0, matching `index_with`'s
/// synthetic uids (rows peer 1, cols peer 2, counter == position).
fn cell(row: u32, col: u32) -> CellId {
    CellId::bound(
        ACTIVE_SHEET,
        Uid {
            peer: ambre_core::PeerId::new(1),
            counter: ambre_core::IdCounter::new(row),
        },
        Uid {
            peer: ambre_core::PeerId::new(2),
            counter: ambre_core::IdCounter::new(col),
        },
    )
}

/// Bound range over grid rows `[r0, r1]` x cols `[c0, c1]` on sheet 0.
fn range(r0: u32, r1: u32, c0: u32, c1: u32) -> RangeId {
    let rid = |r: u32| {
        RangeEndpoint::Specific(AxisId::Bound(Uid {
            peer: ambre_core::PeerId::new(1),
            counter: ambre_core::IdCounter::new(r),
        }))
    };
    let cid = |c: u32| {
        RangeEndpoint::Specific(AxisId::Bound(Uid {
            peer: ambre_core::PeerId::new(2),
            counter: ambre_core::IdCounter::new(c),
        }))
    };
    RangeId {
        sheet: ACTIVE_SHEET,
        row_start: rid(r0),
        row_end: rid(r1),
        col_start: cid(c0),
        col_end: cid(c1),
    }
}

#[test]
fn simple_dependency_propagation() {
    let idx = indices_with(10, 10);
    let mut dag = DependencyGraph::new();

    // B1 depends on A1.
    dag.update(cell(0, 1), vec![cell(0, 0)], vec![]).unwrap();
    // C1 depends on B1.
    dag.update(cell(0, 2), vec![cell(0, 1)], vec![]).unwrap();

    let dirty = dag.collect_dirty(cell(0, 0), &idx);
    assert!(dirty.contains(&cell(0, 1)));
    assert!(dirty.contains(&cell(0, 2)));
    assert!(!dirty.contains(&cell(0, 0)));
}

#[test]
fn static_cycle_detected() {
    let mut dag = DependencyGraph::new();
    dag.update(cell(0, 0), vec![cell(0, 1)], vec![]).unwrap();
    let result = dag.update(cell(0, 1), vec![cell(0, 0)], vec![]);
    assert!(result.is_err());
}

#[test]
fn range_dirty_collection() {
    let idx = indices_with(10, 10);
    let mut dag = DependencyGraph::new();

    // C3 = SUM(A1:A3)
    dag.update(cell(2, 2), vec![], vec![range(0, 2, 0, 0)])
        .unwrap();

    // Changing A2 (inside range) dirties C3.
    let dirty = dag.collect_dirty(cell(1, 0), &idx);
    assert!(dirty.contains(&cell(2, 2)));
}

#[test]
fn range_outside_no_dirty() {
    let idx = indices_with(10, 10);
    let mut dag = DependencyGraph::new();
    dag.update(cell(2, 2), vec![], vec![range(0, 2, 0, 0)])
        .unwrap();

    // Changing B5 (outside range) does not dirty C3.
    let dirty = dag.collect_dirty(cell(4, 1), &idx);
    assert!(!dirty.contains(&cell(2, 2)));
}

#[test]
fn clear_deps_drops_the_formula_and_its_now_orphan_node() {
    let mut dag = DependencyGraph::new();
    dag.update(cell(0, 1), vec![cell(0, 0)], vec![]).unwrap();
    assert_eq!(dag.node_count(), 2);

    // B1 stops being a formula: it reads nothing and nothing reads it.
    dag.clear_deps(cell(0, 1));
    assert_eq!(dag.node_count(), 1);
    assert!(dag.range_deps.is_empty());
}

#[test]
fn clear_deps_keeps_the_node_that_dependents_read() {
    let idx = indices_with(10, 10);
    let mut dag = DependencyGraph::new();
    // B1 = A1, then A1 turns into a plain literal.
    dag.update(cell(0, 1), vec![cell(0, 0)], vec![]).unwrap();
    dag.clear_deps(cell(0, 0));

    assert_eq!(dag.node_count(), 2, "A1's node still carries A1 -> B1");
    assert!(dag.collect_dirty(cell(0, 0), &idx).contains(&cell(0, 1)));
}

#[test]
fn collect_dirty_reaches_a_fixpoint_over_chained_ranges() {
    let idx = indices_with(10, 10);
    let mut dag = DependencyGraph::new();
    // B1 = SUM(A1:A3), C1 = SUM(B1:B3): the B1 -> C1 link exists only at
    // the range level, so one sweep would stop at B1.
    dag.update(cell(0, 1), vec![], vec![range(0, 2, 0, 0)])
        .unwrap();
    dag.update(cell(0, 2), vec![], vec![range(0, 2, 1, 1)])
        .unwrap();

    let dirty = dag.collect_dirty(cell(0, 0), &idx);
    assert!(dirty.contains(&cell(0, 1)));
    assert!(dirty.contains(&cell(0, 2)));
}

#[test]
fn rejected_cycle_leaves_no_stale_range_deps() {
    let mut dag = DependencyGraph::new();
    dag.update(cell(0, 0), vec![cell(0, 1)], vec![]).unwrap();
    // B1 = SUM(C1:C3) first, then B1 = A1 which closes a cycle.
    dag.update(cell(0, 1), vec![], vec![range(0, 2, 2, 2)])
        .unwrap();
    assert!(dag.update(cell(0, 1), vec![cell(0, 0)], vec![]).is_err());

    assert!(dag.range_deps.is_empty());
    assert!(dag.range_index.values().all(|e| e.is_empty()));
}

/// A `SheetIndex` for `sheet`, with per-sheet peers so that no uid is shared
/// between two sheets. As in a live document, where each sheet owns its own
/// Loro row/column lists.
fn sheet_index(sheet: u16, rows: usize, cols: usize) -> SheetIndex {
    let mut idx = SheetIndex::default();
    for i in 0..rows {
        idx.push_row(Uid {
            peer: ambre_core::PeerId::new(sheet as u64 * 10 + 1),
            counter: ambre_core::IdCounter::new(i as u32),
        });
    }
    for i in 0..cols {
        idx.push_col(Uid {
            peer: ambre_core::PeerId::new(sheet as u64 * 10 + 2),
            counter: ambre_core::IdCounter::new(i as u32),
        });
    }
    idx
}

/// Bound cell at grid `(row, col)` on `sheet`, matching `sheet_index`'s uids.
fn cell_on(sheet: u32, row: u32, col: u32) -> CellId {
    CellId::bound(
        Pos::<EngineSheet>::new(sheet),
        Uid {
            peer: ambre_core::PeerId::new(sheet as u64 * 10 + 1),
            counter: ambre_core::IdCounter::new(row),
        },
        Uid {
            peer: ambre_core::PeerId::new(sheet as u64 * 10 + 2),
            counter: ambre_core::IdCounter::new(col),
        },
    )
}

/// Bound range on `sheet`, matching `sheet_index`'s uids.
fn range_on(sheet: u32, r0: u32, r1: u32, c0: u32, c1: u32) -> RangeId {
    let rid = |r: u32| {
        RangeEndpoint::Specific(AxisId::Bound(Uid {
            peer: ambre_core::PeerId::new(sheet as u64 * 10 + 1),
            counter: ambre_core::IdCounter::new(r),
        }))
    };
    let cid = |c: u32| {
        RangeEndpoint::Specific(AxisId::Bound(Uid {
            peer: ambre_core::PeerId::new(sheet as u64 * 10 + 2),
            counter: ambre_core::IdCounter::new(c),
        }))
    };
    RangeId {
        sheet: Pos::<EngineSheet>::new(sheet),
        row_start: rid(r0),
        row_end: rid(r1),
        col_start: cid(c0),
        col_end: cid(c1),
    }
}

#[test]
fn collect_dirty_tests_containment_against_each_cell_own_sheet() {
    // Sheet1!B1 = Sheet0!A1 (a level-1 cross-sheet edge), and
    // Sheet1!C1 = SUM(Sheet1!B1:B3) (a level-2 range on sheet 1).
    // Editing Sheet0!A1 must reach C1: once the fixpoint walks past B1 it has
    // to test B1's containment through *sheet 1's* index. Sheet 0's index
    // knows none of sheet 1's uids, so reusing it silently drops the link.
    let mut indices = HashMap::default();
    indices.insert(Pos::<EngineSheet>::new(0), sheet_index(0, 10, 10));
    indices.insert(Pos::<EngineSheet>::new(1), sheet_index(1, 10, 10));

    let mut dag = DependencyGraph::new();
    dag.update(cell_on(1, 0, 1), vec![cell_on(0, 0, 0)], vec![])
        .unwrap();
    dag.update(cell_on(1, 0, 2), vec![], vec![range_on(1, 0, 2, 1, 1)])
        .unwrap();

    let dirty = dag.collect_dirty(cell_on(0, 0, 0), &indices);
    assert!(dirty.contains(&cell_on(1, 0, 1)), "direct cross-sheet edge");
    assert!(
        dirty.contains(&cell_on(1, 0, 2)),
        "range dependent living on the other sheet"
    );
}

#[test]
fn self_reference_rejected() {
    let mut dag = DependencyGraph::new();
    let err = dag
        .update(cell(0, 0), vec![cell(0, 1), cell(0, 0)], vec![])
        .unwrap_err();
    assert_eq!(err.0, vec![cell(0, 0)]);
    // The refused formula depends on nothing, so no edge survives.
    assert_eq!(dag.cell_dag.edge_count(), 0);
}

#[test]
fn cycle_detection_kosaraju_returns_culprits() {
    let mut dag = DependencyGraph::new();
    dag.update(cell(0, 0), vec![cell(0, 1)], vec![]).unwrap();
    dag.update(cell(0, 1), vec![cell(0, 2)], vec![]).unwrap();
    let err = dag
        .update(cell(0, 2), vec![cell(0, 0)], vec![])
        .unwrap_err();
    assert_eq!(err.0.len(), 3);
}

/// `TRAME-342`, audit `W438`: clearing the ranges of a cell walks the
/// sheets of its own ranges alone. A cell that reads no range walks none. The entries of every other formula stay, and the cleared cell
/// leaves no entry behind.
#[test]
fn clearing_the_ranges_of_a_cell_leaves_every_other_entry() {
    let mut dag = DependencyGraph::new();
    let ranges: Vec<RangeId> = (0..1_300).map(|at| range(at, at, 0, 0)).collect();
    for row in 0..30 {
        dag.update(cell(row, 1), vec![], ranges.clone()).unwrap();
    }
    let entries = |dag: &DependencyGraph| dag.range_index.values().map(Vec::len).sum::<usize>();
    assert_eq!(entries(&dag), 30 * 1_300);
    // A plain cell reads no range: nothing moves.
    for row in 0..20_000 {
        dag.clear_deps(cell(row, 5));
    }
    assert_eq!(entries(&dag), 30 * 1_300);
    dag.clear_deps(cell(0, 1));
    assert_eq!(entries(&dag), 29 * 1_300);
    assert!(!dag.range_deps.contains_key(&cell(0, 1)));
    assert!(
        dag.range_index
            .values()
            .flatten()
            .all(|(formula, _)| *formula != cell(0, 1))
    );
}
