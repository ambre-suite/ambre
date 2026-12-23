// ambre-trame/src/logic/xlsx_rules_tests.rs
// The mapping of a data validation between Excel's operators and Trame's
// ranges, each way (`TRAME-IO-117` to `TRAME-IO-119`).

use super::*;

fn cmp(op: CompareOp, first: f64, second: f64) -> Comparison {
    Comparison { op, first, second }
}

fn no_list(_: &str) -> Option<(Id<Sheet>, CellRect)> {
    None
}

fn no_name(_: &Id<Sheet>) -> Option<String> {
    None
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

/// `TRAME-IO-117`: every operator Trame keeps maps onto a range, and maps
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
        let kind = kind_of(&excel, &no_list).expect("a range");
        let (back, fidelity) = excel_validation(&placed(kind), &no_name).expect("a rule");
        assert_eq!(back.rule, excel, "{op:?}");
        assert_eq!(fidelity, Fidelity::Exact);
    }
}

/// `TRAME-IO-117`: a length holds whole characters, so a strict bound moves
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

/// `TRAME-IO-119`: an exclusive range closed on both sides leaves as
/// Excel's `between`, its ends admitted, and says so.
#[test]
fn an_exclusive_closed_range_leaves_with_its_ends_admitted() {
    let limits = NumberBounds::new(Bounded::new(1.0).unwrap(), Bounded::new(5.0).unwrap()).unwrap();
    let kind = ValidationKind::NumberRange {
        limits,
        bounds: RangeBounds::Exclusive,
    };
    let (rule, fidelity) = excel_validation(&placed(kind), &no_name).unwrap();
    assert_eq!(
        rule.rule,
        ValidationRule::Decimal(cmp(CompareOp::Between, 1.0, 5.0))
    );
    assert_eq!(fidelity, Fidelity::EndsAdmitted);
}

/// `TRAME-IO-125`: a date comparison maps onto a date range, a strict
/// operator in whole days, and the range maps back onto Excel's `date`.
#[test]
fn a_date_comparison_maps_onto_a_date_range_and_back() {
    assert_eq!(
        date_range(cmp(CompareOp::Greater, 46_000.5, 46_000.5)),
        (Some(46_001.0), None)
    );
    assert_eq!(
        date_range(cmp(CompareOp::Less, 46_000.0, 46_000.0)),
        (None, Some(45_999.0))
    );
    for excel in [
        ValidationRule::Date(cmp(CompareOp::Between, 46_000.0, 46_030.0)),
        ValidationRule::Date(cmp(CompareOp::GreaterOrEqual, 46_000.0, 46_000.0)),
        ValidationRule::Date(cmp(CompareOp::LessOrEqual, 46_030.0, 46_030.0)),
    ] {
        let kind = kind_of(&excel, &no_list).expect("a date range");
        let (back, fidelity) = excel_validation(&placed(kind), &no_name).expect("a rule");
        assert_eq!(back.rule, excel);
        assert_eq!(fidelity, Fidelity::Exact);
    }
}

/// `TRAME-IO-126`: a list reference reads its sheet name and its range,
/// anchors dropped, and leaves anchored and quoted.
#[test]
fn a_list_reference_reads_its_sheet_and_leaves_anchored() {
    let (name, range) = split_reference("'It''s'!$A$2:$B$9").expect("a reference");
    assert_eq!(name.as_deref(), Some("It's"));
    assert_eq!(range.to_string(), "A2:B9");
    assert!(anchored("'It''s'!$A$2:$B$9"));
    assert!(!anchored("Data!A2:$B$9"));
    assert!(!anchored("A2"));
    let rect = clipped(range).expect("in the grid");
    assert_eq!(
        anchored_reference("It's", rect).as_deref(),
        Some("'It''s'!$A$2:$B$9")
    );
}
