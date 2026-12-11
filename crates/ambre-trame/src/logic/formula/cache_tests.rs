use super::super::test_index::{indices_with, stored};
use super::super::types::{ACTIVE_SHEET, AxisId, SingleSheetCtx};
use super::*;
use crate::logic::document::Uid;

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
fn stale_cell_recompiled() {
    let idx = indices_with(10, 10);
    let mut cache = BytecodeCache::new();
    let mut deps = DependencyGraph::new();
    let c = cell(0, 0);

    cache.invalidate(c);
    let err = cache.recompile_if_stale(c, stored("=42"), &idx, &mut deps, &SingleSheetCtx);
    assert!(err.is_none());
    assert!(cache.get(&c).is_some());
    assert!(!cache.stale.contains(&c));
}

#[test]
fn non_formula_clears_cache() {
    let idx = indices_with(10, 10);
    let mut cache = BytecodeCache::new();
    let mut deps = DependencyGraph::new();
    let c = cell(0, 0);

    cache.invalidate(c);
    cache.recompile_if_stale(c, stored("=42"), &idx, &mut deps, &SingleSheetCtx);
    assert!(cache.get(&c).is_some());

    cache.invalidate(c);
    cache.recompile_if_stale(c, stored("hello"), &idx, &mut deps, &SingleSheetCtx);
    assert!(cache.get(&c).is_none());
}

#[test]
fn parse_error_returns_error_value() {
    let idx = indices_with(10, 10);
    let mut cache = BytecodeCache::new();
    let mut deps = DependencyGraph::new();
    let c = cell(0, 0);

    cache.invalidate(c);
    let err = cache.recompile_if_stale(c, stored("=SUM("), &idx, &mut deps, &SingleSheetCtx);
    assert!(matches!(
        err,
        Some(CellValue::Error(FormulaError::ParseError(_)))
    ));
}

#[test]
fn not_stale_no_recompile() {
    let idx = indices_with(10, 10);
    let mut cache = BytecodeCache::new();
    let mut deps = DependencyGraph::new();
    let c = cell(0, 0);

    let err = cache.recompile_if_stale(c, stored("=42"), &idx, &mut deps, &SingleSheetCtx);
    assert!(err.is_none());
    assert!(cache.get(&c).is_none());
}

#[test]
fn formula_binds_ref_to_uid() {
    // `=A1` on a 10x10 sheet binds its dependency to the bound row/col uid.
    let idx = indices_with(10, 10);
    let mut cache = BytecodeCache::new();
    let mut deps = DependencyGraph::new();
    let c = cell(0, 1);

    cache.invalidate(c);
    cache.recompile_if_stale(c, stored("=A1"), &idx, &mut deps, &SingleSheetCtx);
    let bc = cache.get(&c).unwrap();
    assert!(matches!(
        bc.cell_deps[0],
        CellId {
            row: AxisId::Bound(_),
            col: AxisId::Bound(_),
            ..
        }
    ));
}
