use super::super::test_index::{index_with, indices_with, stored};
use super::super::types::SingleSheetCtx;
use super::*;
use crate::Row;
use crate::logic::document::Uid;
use crate::logic::formula::ACTIVE_SHEET;
use ambre_core::index::Pos;

/// Bound cell at grid `(row, col)` on sheet 0.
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

#[test]
fn literal_formula_evaluated() {
    let idx = indices_with(10, 10);
    let mut engine = FormulaEngine::new();
    let c = cell(0, 0);

    engine.on_cell_changed(c, stored("=42"), &idx, &SingleSheetCtx);
    engine.compute_all_dirty(&idx);

    assert_eq!(engine.evaluated_text(c).unwrap(), "42");
    assert!(engine.is_formula_cell(c));
}

#[test]
fn arithmetic_chain() {
    let idx = indices_with(10, 10);
    let mut engine = FormulaEngine::new();

    engine.on_cell_changed(cell(0, 0), stored("=10"), &idx, &SingleSheetCtx);
    engine.compute_all_dirty(&idx);
    engine.dirty.clear();

    engine.on_cell_changed(cell(0, 1), stored("=A1*2"), &idx, &SingleSheetCtx);
    engine.compute_all_dirty(&idx);

    assert_eq!(engine.evaluated_text(cell(0, 1)).unwrap(), "20");
}

#[test]
fn cascade_after_edit() {
    let idx = indices_with(10, 10);
    let mut engine = FormulaEngine::new();

    engine.on_cell_changed(cell(0, 0), stored("=5"), &idx, &SingleSheetCtx);
    engine.compute_all_dirty(&idx);
    engine.dirty.clear();

    engine.on_cell_changed(cell(0, 1), stored("=A1+3"), &idx, &SingleSheetCtx);
    engine.compute_all_dirty(&idx);
    assert_eq!(engine.evaluated_text(cell(0, 1)).unwrap(), "8");

    engine.dirty.clear();
    engine.on_cell_changed(cell(0, 0), stored("=10"), &idx, &SingleSheetCtx);
    engine.compute_all_dirty(&idx);

    assert_eq!(engine.evaluated_text(cell(0, 0)).unwrap(), "10");
    assert_eq!(engine.evaluated_text(cell(0, 1)).unwrap(), "13");
}

#[test]
fn division_by_zero_displayed() {
    let idx = indices_with(10, 10);
    let mut engine = FormulaEngine::new();
    let c = cell(0, 0);

    engine.on_cell_changed(c, stored("=1/0"), &idx, &SingleSheetCtx);
    engine.compute_all_dirty(&idx);

    assert_eq!(engine.evaluated_text(c).unwrap(), "#DIV/0!");
}

#[test]
fn sum_range() {
    let idx = indices_with(10, 10);
    let mut engine = FormulaEngine::new();

    for i in 0..3 {
        engine.on_cell_changed(
            cell(i, 0),
            stored(&format!("={}", i + 1)),
            &idx,
            &SingleSheetCtx,
        );
    }
    engine.compute_all_dirty(&idx);
    engine.dirty.clear();

    engine.on_cell_changed(cell(0, 2), stored("=SUM(A1:A3)"), &idx, &SingleSheetCtx);
    engine.compute_all_dirty(&idx);

    assert_eq!(engine.evaluated_text(cell(0, 2)).unwrap(), "6");
}

#[test]
fn sum_over_plain_literal_cells() {
    let idx = indices_with(10, 10);
    let mut engine = FormulaEngine::new();

    engine.on_cell_changed(cell(0, 0), stored("1"), &idx, &SingleSheetCtx);
    engine.on_cell_changed(cell(0, 1), stored("2"), &idx, &SingleSheetCtx);
    engine.compute_all_dirty(&idx);
    engine.dirty.clear();

    engine.on_cell_changed(cell(0, 2), stored("=SUM(A1:B1)"), &idx, &SingleSheetCtx);
    engine.compute_all_dirty(&idx);

    assert_eq!(engine.evaluated_text(cell(0, 2)).unwrap(), "3");
}

#[test]
fn a_loop_of_two_cells_shows_circular() {
    let idx = indices_with(10, 10);
    let mut engine = FormulaEngine::new();

    engine.on_cell_changed(cell(0, 0), stored("=B1"), &idx, &SingleSheetCtx);
    engine.compute_all_dirty(&idx);
    engine.dirty.clear();

    engine.on_cell_changed(cell(0, 1), stored("=A1"), &idx, &SingleSheetCtx);
    engine.compute_all_dirty(&idx);

    assert_eq!(engine.evaluated_text(cell(0, 1)).unwrap(), "#CIRCULAR!");
}

#[test]
fn a_cell_that_reads_itself_shows_circular() {
    let idx = indices_with(10, 10);
    let mut engine = FormulaEngine::new();

    engine.on_cell_changed(cell(0, 0), stored("=A1+1"), &idx, &SingleSheetCtx);
    engine.compute_all_dirty(&idx);

    assert_eq!(engine.evaluated_text(cell(0, 0)).unwrap(), "#CIRCULAR!");
}

#[test]
fn retyping_the_same_text_does_not_recompile() {
    let idx = indices_with(10, 10);
    let mut engine = FormulaEngine::new();
    engine.on_cell_changed(cell(0, 0), stored("=1+1"), &idx, &SingleSheetCtx);
    engine.compute_all_dirty(&idx);
    assert_eq!(engine.bytecode.compiles(), 1);

    engine.on_cell_changed(cell(0, 0), stored("=1+1"), &idx, &SingleSheetCtx);
    engine.compute_all_dirty(&idx);
    assert_eq!(
        engine.bytecode.compiles(),
        1,
        "the same text is not compiled again"
    );
    assert_eq!(engine.evaluated_text(cell(0, 0)).unwrap(), "2");

    engine.on_cell_changed(cell(0, 0), stored("=1+2"), &idx, &SingleSheetCtx);
    engine.compute_all_dirty(&idx);
    assert_eq!(engine.bytecode.compiles(), 2, "a new text is");
    assert_eq!(engine.evaluated_text(cell(0, 0)).unwrap(), "3");
}

/// Remove `c` as a local line delete does, parking its formula, then
/// write `back` into it as an undo does. Returns the engine.
fn park_then_write(c: CellId, before: &str, between: Option<&str>, back: &str) -> FormulaEngine {
    let idx = indices_with(10, 10);
    let mut engine = FormulaEngine::new();
    engine.on_cell_changed(c, stored(before), &idx, &SingleSheetCtx);
    engine.compute_all_dirty(&idx);
    let removed: HashSet<CellId> = std::iter::once(c).collect();
    engine.apply_structural(&removed, &[], &idx, &SingleSheetCtx);
    let none = HashSet::default();
    if let Some(text) = between {
        let written = [(c, stored(text))];
        engine.apply_remote(&none, &[], &written, Removal::Drop, &idx, &SingleSheetCtx);
    }
    let written = [(c, stored(back))];
    engine.apply_remote(&none, &[], &written, Removal::Park, &idx, &SingleSheetCtx);
    engine
}

/// A removed formula written back with the text it compiled from takes
/// its parked bytecode (`TRAME-300`).
#[test]
fn a_parked_formula_written_back_with_its_text_compiles_nothing() {
    let engine = park_then_write(cell(0, 0), "=1+1", None, "=1+1");
    assert_eq!(engine.bytecode.compiles(), 1, "the undo compiles nothing");
    assert_eq!(engine.evaluated_text(cell(0, 0)).unwrap(), "2");
}

/// A removed formula written back with another text compiles it, and
/// computes its value (`TRAME-301`).
#[test]
fn a_parked_formula_written_back_with_another_text_compiles() {
    let engine = park_then_write(cell(0, 0), "=1+1", None, "=1+2");
    assert_eq!(engine.bytecode.compiles(), 2, "the new text compiles");
    assert_eq!(engine.evaluated_text(cell(0, 0)).unwrap(), "3");
}

/// A peer's write of a removed cell drops its parked formula: the undo
/// that writes the old text back compiles it again (`TRAME-301`).
#[test]
fn a_peer_write_between_the_delete_and_the_undo_drops_the_parked_formula() {
    let engine = park_then_write(cell(0, 0), "=1+1", Some("=5"), "=1+1");
    assert_eq!(
        engine.bytecode.compiles(),
        3,
        "the peer's text and the old text compile"
    );
    assert_eq!(engine.evaluated_text(cell(0, 0)).unwrap(), "2");
}

#[test]
fn plain_cell_keeps_dependents_across_repeated_edits() {
    // A plain literal is not a formula, so it carries no bytecode -- but a
    // formula referencing it owns an edge out of its node. Rewriting the
    // literal must not tear that edge down, or the dependent silently
    // freezes on its last computed value.
    let idx = indices_with(10, 10);
    let mut engine = FormulaEngine::new();

    engine.on_cell_changed(cell(0, 0), stored("1"), &idx, &SingleSheetCtx);
    engine.on_cell_changed(cell(0, 1), stored("=A1+0"), &idx, &SingleSheetCtx);
    engine.compute_all_dirty(&idx);
    assert_eq!(engine.evaluated_text(cell(0, 1)).unwrap(), "1");

    for (n, expected) in [("2", "2"), ("3", "3"), ("4", "4")] {
        engine.on_cell_changed(cell(0, 0), stored(n), &idx, &SingleSheetCtx);
        engine.compute_all_dirty(&idx);
        assert_eq!(
            engine.evaluated_text(cell(0, 1)).unwrap(),
            expected,
            "A1 = {n}"
        );
    }
}

#[test]
fn range_dependency_propagates_through_a_chain() {
    // Range deps live outside the cell DAG, so dirty collection must reach a
    // fixpoint over them: C1 depends on B1 only through `B1:B3`.
    let idx = indices_with(10, 10);
    let mut engine = FormulaEngine::new();

    engine.on_cell_changed(cell(0, 0), stored("1"), &idx, &SingleSheetCtx);
    engine.on_cell_changed(cell(0, 1), stored("=SUM(A1:A3)"), &idx, &SingleSheetCtx);
    engine.on_cell_changed(cell(0, 2), stored("=SUM(B1:B3)"), &idx, &SingleSheetCtx);
    engine.compute_all_dirty(&idx);
    assert_eq!(engine.evaluated_text(cell(0, 2)).unwrap(), "1");

    engine.on_cell_changed(cell(0, 0), stored("10"), &idx, &SingleSheetCtx);
    engine.compute_all_dirty(&idx);
    assert_eq!(engine.evaluated_text(cell(0, 1)).unwrap(), "10", "direct");
    assert_eq!(engine.evaluated_text(cell(0, 2)).unwrap(), "10", "chained");
}

#[test]
fn cycle_replaces_the_stale_value_with_an_error() {
    // B1 holds a good value, then A1 is edited into a cycle with it. The
    // new formula must surface `#CIRCULAR!`, not keep displaying the
    // result its previous text produced.
    let idx = indices_with(10, 10);
    let mut engine = FormulaEngine::new();

    engine.on_cell_changed(cell(0, 0), stored("=1"), &idx, &SingleSheetCtx);
    engine.on_cell_changed(cell(0, 1), stored("=A1"), &idx, &SingleSheetCtx);
    engine.compute_all_dirty(&idx);
    assert_eq!(engine.evaluated_text(cell(0, 1)).unwrap(), "1");

    engine.on_cell_changed(cell(0, 0), stored("=B1"), &idx, &SingleSheetCtx);
    engine.compute_all_dirty(&idx);
    assert_eq!(engine.evaluated_text(cell(0, 0)).unwrap(), "#CIRCULAR!");
}

#[test]
fn parse_error_replaces_the_stale_value() {
    let idx = indices_with(10, 10);
    let mut engine = FormulaEngine::new();

    engine.on_cell_changed(cell(0, 0), stored("=1+1"), &idx, &SingleSheetCtx);
    engine.compute_all_dirty(&idx);
    assert_eq!(engine.evaluated_text(cell(0, 0)).unwrap(), "2");

    engine.on_cell_changed(cell(0, 0), stored("=SUM("), &idx, &SingleSheetCtx);
    engine.compute_all_dirty(&idx);
    assert!(
        engine
            .evaluated_text(cell(0, 0))
            .unwrap()
            .starts_with("#PARSE!"),
        "a broken formula must not keep its previous result"
    );
}

#[test]
fn function_if() {
    let idx = indices_with(10, 10);
    let mut engine = FormulaEngine::new();

    engine.on_cell_changed(
        cell(0, 0),
        stored("=IF(1>0, \"yes\", \"no\")"),
        &idx,
        &SingleSheetCtx,
    );
    engine.compute_all_dirty(&idx);

    assert_eq!(engine.evaluated_text(cell(0, 0)).unwrap(), "yes");
}

#[test]
fn ref_follows_data_through_index_remap() {
    // A1 = 10 (row uid 0), A2 = 20 (row uid 1), B1 = "=A1" binds to row uid 0.
    let idx = indices_with(10, 10);
    let mut engine = FormulaEngine::new();
    engine.on_cell_changed(cell(0, 0), stored("=10"), &idx, &SingleSheetCtx);
    engine.on_cell_changed(cell(1, 0), stored("=20"), &idx, &SingleSheetCtx);
    engine.on_cell_changed(cell(0, 1), stored("=A1"), &idx, &SingleSheetCtx);
    engine.compute_all_dirty(&idx);
    assert_eq!(engine.evaluated_text(cell(0, 1)).unwrap(), "10");

    // Swap rows 0 and 1 (a sort-style permutation) and recompute WITHOUT
    // re-parsing: the uid-anchored bytecode is preserved. B1 is bound to row
    // uid 0, which is now at position 1. So it keeps reading that row's A
    // value (10): it follows the data. It is NOT the positional 20 that a
    // re-parse against the new order would produce.
    let mut moved = index_with(10, 10);
    moved.apply_move_row(Pos::<Row>::new(0), Pos::<Row>::new(1));
    let mut indices = HashMap::default();
    indices.insert(ACTIVE_SHEET, moved);
    engine.mark_all_dirty();
    engine.compute_all_dirty(&indices);
    assert_eq!(
        engine.evaluated_text(cell(0, 1)).unwrap(),
        "10",
        "ref follows the data, not the position"
    );
}

/// A loop closed through a range shows `#CIRCULAR!` on each of its cells,
/// whatever order the pass takes. A sum that reads one passes it on. The
/// range also holds `#DIV/0!`, which a pass entering from outside the loop
/// meets first (`TRAME-281`).
#[test]
fn a_loop_through_a_range_shows_circular_in_every_order() {
    let idx = indices_with(10, 10);
    let mut engine = FormulaEngine::new();
    for (at, text) in [
        (cell(0, 1), "=1/0"),
        (cell(1, 0), "=SUM(B1:B3)"),
        (cell(1, 1), "=A2*2"),
        (cell(0, 3), "=SUM(B2:B3)"),
        (cell(0, 2), "=B2+1"),
    ] {
        engine.on_cell_changed(at, stored(text), &idx, &SingleSheetCtx);
    }
    let looped = [cell(1, 0), cell(1, 1), cell(0, 3), cell(0, 2)];
    let orders = [
        looped.to_vec(),
        looped.iter().rev().copied().collect::<Vec<_>>(),
    ];
    for order in orders {
        let cache = engine.formula_cache.borrow();
        let mut ctx = EvalContext::new(
            &engine.bytecode,
            &cache,
            &idx,
            Instant::<SheetDateTime>::from_unix_days(TimeSpan::ZERO),
        );
        for &at in &order {
            ctx.eval_cell(at);
        }
        for at in looped {
            let shown = ctx.eval_cell(at).to_display();
            assert_eq!(shown, "#CIRCULAR!", "{at:?} in the order {order:?}");
        }
    }
    // A cell the loop does not reach keeps its own error.
    let cache = engine.formula_cache.borrow();
    let mut ctx = EvalContext::new(
        &engine.bytecode,
        &cache,
        &idx,
        Instant::<SheetDateTime>::from_unix_days(TimeSpan::ZERO),
    );
    assert_eq!(ctx.eval_cell(cell(0, 1)).to_display(), "#DIV/0!");
}
