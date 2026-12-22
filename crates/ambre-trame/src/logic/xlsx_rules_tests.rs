// ambre-trame/src/logic/xlsx_rules_tests.rs
// The mapping of a data validation between Excel's operators and Trame's
// ranges, each way (`TRAME-IO-128` to `TRAME-IO-130`).

use super::*;

fn cmp(op: CompareOp, first: f64, second: f64) -> Comparison {
    Comparison { op, first, second }
}

fn placed(kind: ValidationKind) -> Validation {
    Validation {
        rect: CellRect::spanning(
            CellPos::new(Pos::new(1), Pos::new(1)),
            CellPos::new(Pos::new(4), Pos::new(1)),
        ),
        kind,
        on_invalid: ValidationOnInvalid::Reject,
        message: String::new(),
    }
}

/// `TRAME-IO-128`: every operator Trame keeps maps onto a range, and maps
/// back onto itself.
#[test]
fn each_operator_maps_onto_a_range_and_back() {
    for op in [
        CompareOp::Between,
        CompareOp::Equal,
        CompareOp::Greater,
        CompareOp::Less,
        CompareOp::GreaterOrEqual,
        CompareOp::LessOrEqual,
    ] {
        let second = if op == CompareOp::Between { 9.0 } else { 2.0 };
        let excel = ValidationRule::Decimal(cmp(op, 2.0, second));
        let kind = kind_of(&excel).expect("a range");
        let (back, fidelity) = excel_validation(&placed(kind)).expect("a rule");
        assert_eq!(back.rule, excel, "{op:?}");
        assert_eq!(fidelity, Fidelity::Exact);
    }
}

/// `TRAME-IO-128`: a length holds whole characters, so a strict bound moves
/// to the next whole one, and a length no text has is dropped.
#[test]
fn a_length_bound_lands_on_whole_characters() {
    let range = |op, n| length_range(cmp(op, n, n));
    let len = |n: usize| Some(Len::<Char>::of(n));
    assert_eq!(range(CompareOp::Greater, 2.5), Some((len(3), None)));
    assert_eq!(range(CompareOp::Less, 2.5), Some((None, len(2))));
    assert_eq!(range(CompareOp::Less, 0.0), None);
    assert_eq!(length_range(cmp(CompareOp::Between, 4.0, 2.0)), None);
}

/// `TRAME-IO-130`: an exclusive range closed on both sides leaves as
/// Excel's `between`, its ends admitted, and says so.
#[test]
fn an_exclusive_closed_range_leaves_with_its_ends_admitted() {
    let limits = NumberBounds::new(Bounded::new(1.0).unwrap(), Bounded::new(5.0).unwrap()).unwrap();
    let kind = ValidationKind::NumberRange {
        limits,
        bounds: RangeBounds::Exclusive,
    };
    let (rule, fidelity) = excel_validation(&placed(kind)).unwrap();
    assert_eq!(
        rule.rule,
        ValidationRule::Decimal(cmp(CompareOp::Between, 1.0, 5.0))
    );
    assert_eq!(fidelity, Fidelity::EndsAdmitted);
}
