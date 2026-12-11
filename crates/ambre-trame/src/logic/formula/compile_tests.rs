use super::super::parser::parse_formula;
use super::super::test_index::index_with;
use super::super::types::ACTIVE_SHEET;
use crate::Col;
use ambre_core::index::Pos;

const COL_25: Pos<Col> = Pos::<Col>::new(25);
use super::*;

fn compile_str(input: &str) -> CellBytecode {
    let ast = parse_formula(input).unwrap();
    let mut indices = HashMap::default();
    indices.insert(ACTIVE_SHEET, index_with(20, 10));
    compile(&ast, &indices)
}

#[test]
fn literal_number() {
    let bc = compile_str("42");
    assert_eq!(bc.ops.len(), 1);
    assert!(matches!(&bc.ops[0], Op::PushNum(42.0)));
    assert!(bc.cell_deps.is_empty());
    assert!(bc.range_deps.is_empty());
}

#[test]
fn cell_ref_extracts_bound_dep() {
    let bc = compile_str("A1");
    assert!(matches!(
        &bc.ops[0],
        Op::PushCell(CellId {
            row: AxisId::Bound(_),
            col: AxisId::Bound(_),
            ..
        })
    ));
    assert_eq!(bc.cell_deps.len(), 1);
}

#[test]
fn range_extracts_dep() {
    let bc = compile_str("A1:B10");
    assert!(matches!(&bc.ops[0], Op::EvalRange(_)));
    assert_eq!(bc.range_deps.len(), 1);
}

#[test]
fn binary_op_postfix_order() {
    let bc = compile_str("A1+B2");
    assert_eq!(bc.ops.len(), 3);
    assert!(matches!(&bc.ops[0], Op::PushCell(_)));
    assert!(matches!(&bc.ops[1], Op::PushCell(_)));
    assert!(matches!(&bc.ops[2], Op::Add));
}

#[test]
fn function_call() {
    let bc = compile_str("SUM(A1:B10)");
    assert_eq!(bc.ops.len(), 2); // EvalRange + CallFn
    assert!(matches!(&bc.ops[0], Op::EvalRange(_)));
    assert!(
        matches!(&bc.ops[1], Op::CallFn { name, n_args } if name.as_str() == "SUM" && *n_args == Len::<super::super::types::Arg>::new(1))
    );
}

#[test]
fn ref_beyond_used_range_is_virtual() {
    // Column Z (25) is beyond the 10 materialized columns -> virtual.
    let bc = compile_str("Z1");
    assert!(matches!(
        &bc.ops[0],
        Op::PushCell(CellId {
            col: AxisId::Virtual(COL_25),
            ..
        })
    ));
}
