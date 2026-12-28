// ambre-trame/src/logic/xlsx_conditions_tests.rs
// The mapping of a conditional format between Excel's tests and Trame's
// kinds, each way (`TRAME-IO-122`, `TRAME-IO-123`).

use super::*;
use crate::message::Weight;
use ambre_core::id::{CondFormat, Id};
use ambre_core::index::Pos;

fn at(text: &str) -> CellRef {
    CellRef::parse(text).expect("a cell")
}

fn placed(rule: CondFormatKind) -> Conditional {
    Conditional {
        id: Id::<CondFormat>::from_text("r".to_owned()),
        rect: CellRect::spanning(
            super::super::CellPos::new(Pos::new(1), Pos::new(1)),
            super::super::CellPos::new(Pos::new(4), Pos::new(1)),
        ),
        rule,
        style: CondStyle {
            fg: None,
            bg: None,
            bold: Weight::Bold,
        },
    }
}

/// A number operand stays a number, and a quoted text becomes a literal. A
/// literal that opens with `=` gains a prefix, so no reader runs it.
#[test]
fn an_operand_maps_onto_a_literal_or_a_formula() {
    let compare = |first: &str| Condition::Compare {
        op: CellIs::Equal,
        first: first.to_owned(),
        second: String::new(),
    };
    let kind = |test: &Condition| format!("{:?}", trame_kind(test, at("A1"), at("A1")));
    let some = |kind: CondFormatKind| format!("{:?}", Some(kind));
    assert_eq!(
        kind(&compare(" 5 ")),
        some(CondFormatKind::Equal("5".into()))
    );
    assert_eq!(
        kind(&compare("\"=x\"")),
        some(CondFormatKind::Equal(format!("{QUOTE_PREFIX}=x")))
    );
    assert_eq!(
        kind(&compare("$B$1")),
        some(CondFormatKind::Equal("=$B$1".into()))
    );
    assert_eq!(kind(&compare("[1]S!A1")), "None", "another workbook");
}

/// A formula written for the first range moves to each later range, its
/// relative parts with it and its anchored parts in place (`TRAME-IO-124`).
#[test]
fn a_formula_moves_to_each_range() {
    let test = Condition::Expression("A1>$B$1".into());
    let moved = trame_kind(&test, at("C3"), at("E4"));
    let Some(CondFormatKind::Formula(text)) = moved else {
        panic!("a formula: {moved:?}");
    };
    assert_eq!(text.as_str(), "=C2>$B$1");
}

/// A literal leaves as Excel's literal, quotes doubled. A text test on a
/// formula operand leaves as the expression Excel would imply.
#[test]
fn a_trame_rule_leaves_as_excel_states_it() {
    let formula = |stored: &str| Some(stored.trim_start_matches('=').to_owned());
    let leave = |rule| excel_condition(&placed(rule), 7, &formula).expect("a rule");
    assert_eq!(
        leave(CondFormatKind::Equal("say \"hi\"".into())).test,
        Condition::Compare {
            op: CellIs::Equal,
            first: "\"say \"\"hi\"\"\"".into(),
            second: String::new(),
        }
    );
    assert_eq!(
        leave(CondFormatKind::Contains("=D1".into())).test,
        Condition::Expression("NOT(ISERROR(SEARCH(D1,B2)))".into())
    );
    let rule = leave(CondFormatKind::StartsWith(format!("{QUOTE_PREFIX}=a")));
    assert_eq!(rule.test, Condition::BeginsWith("=a".into()));
    assert_eq!(rule.priority, 7);
    assert_eq!(rule.ranges[0].to_string(), "B2:B5");
    assert_eq!(rule.highlight.weight, Weight::Bold);
}

/// `TRAME-IO-132`, `TRAME-IO-133`: a scale, a bar and a ranking leave as Excel
/// states them and come back the same. A share Excel cannot state is rounded
/// and says so.
#[test]
fn a_rule_over_a_range_leaves_and_comes_back() {
    use ambre_core::Rgb;
    let share = |n| Bounded::<Percent>::new(n).expect("a share");
    let (low, middle, high) = (Rgb::from_bits(1), Rgb::from_bits(2), Rgb::from_bits(3));
    let there_and_back = |rule: CondFormatKind| {
        let outcome = excel_outcome(&rule);
        let excel = excel_condition(&placed(rule), 1, &|_| None).expect("a rule");
        (trame_kind(&excel.test, at("B2"), at("B2")), outcome)
    };
    for rule in [
        CondFormatKind::ColorScale2 {
            min_color: low,
            max_color: high,
        },
        CondFormatKind::ColorScale3 {
            min_color: low,
            mid_color: middle,
            max_color: high,
        },
        CondFormatKind::DataBar { color: low },
        CondFormatKind::TopN(Count::new(3)),
        CondFormatKind::BottomN(Count::new(1_000)),
        CondFormatKind::TopNPercent(share(10.0)),
        CondFormatKind::BottomNPercent(share(100.0)),
    ] {
        assert_eq!(there_and_back(rule.clone()), (Some(rule), Outcome::Carried));
    }
    for (rule, near) in [
        (
            CondFormatKind::TopNPercent(share(12.5)),
            CondFormatKind::TopNPercent(share(13.0)),
        ),
        (
            CondFormatKind::BottomNPercent(share(0.2)),
            CondFormatKind::BottomNPercent(share(1.0)),
        ),
        (
            CondFormatKind::TopN(Count::new(2_000)),
            CondFormatKind::TopN(Count::new(1_000)),
        ),
    ] {
        assert_eq!(there_and_back(rule), (Some(near), Outcome::Approximated));
    }
}
