use ambre_core::Validated;
use ambre_core::index::{Delta, Pos};
use proptest::prelude::*;

use super::*;
use crate::cellref::CellRange;
use crate::formula::dialect::{ambre_to_excel, excel_to_ambre};
use crate::report::{Outcome, XlsxConstruct};
use crate::{Report, cellref};

fn ambre(excel: &str) -> Option<String> {
    excel_to_ambre(excel, &mut Report::default()).map(Validated::into_string)
}

#[test]
fn a_shared_formula_shifts_its_relative_references_alone() {
    assert_eq!(shift("A1*2", Delta::new(1), Delta::new(0)), "A2*2");
    assert_eq!(shift("B$1", Delta::new(2), Delta::new(3)), "E$1");
    assert_eq!(
        shift("$A1+SUM(A1:B2)", Delta::new(1), Delta::new(1)),
        "$A2+SUM(B2:C3)"
    );
    assert_eq!(
        shift("LOG10(ABS(A1)+1)", Delta::new(4), Delta::new(0)),
        "LOG10(ABS(A5)+1)"
    );
    assert_eq!(
        shift("SUM(A:A)+SUM(1:1)", Delta::new(2), Delta::new(1)),
        "SUM(B:B)+SUM(3:3)"
    );
    assert_eq!(
        shift("'My Sheet'!A1&\"A1\"", Delta::new(1), Delta::new(0)),
        "'My Sheet'!A2&\"A1\""
    );
    assert_eq!(shift("A1", Delta::new(-1), Delta::new(0)), "#REF!");
}

#[test]
fn the_dialect_differences_translate_on_import() {
    assert_eq!(ambre("SUM(A1:A3)*2").as_deref(), Some("=SUM(A1:A3)*2"));
    assert_eq!(ambre("$A$1+B$2").as_deref(), Some("=A1+B2"));
    assert_eq!(
        ambre("_xlfn.IFS(A1>0,1,TRUE,0)").as_deref(),
        Some("=IFS(A1>0,1,TRUE,0)")
    );
    assert_eq!(
        ambre("_xlfn._xlws.SORT(A1:A3)").as_deref(),
        Some("=SORT(A1:A3)")
    );
    assert_eq!(
        ambre("IF(ISERROR(A1),#VALUE!,1)").as_deref(),
        Some("=IF(ISERROR(A1),#VALUE!,1)")
    );
    assert_eq!(
        ambre("Sheet2!A1+'My Sheet'!B2").as_deref(),
        Some("=Sheet2!A1+'My Sheet'!B2")
    );
    assert_eq!(ambre("SUM( A1 , 2 )").as_deref(), Some("=SUM( A1 , 2 )"));
}

#[test]
fn a_formula_trame_cannot_spell_stays_excels() {
    for excel in [
        "SUM({1,2,3})",
        "Table1[Amount]",
        "[1]Sheet1!A1",
        "SUM(Sheet1:Sheet3!A1)",
        "SUM(A1:B2 B1:C3)",
        "SUM((A1,B1))",
        "A1%",
        "_xludf.MYFN(1)",
        "_xlfn.SINGLE(A1:A3)",
        "IF(A1,#NULL!,1)",
        "A1#",
    ] {
        assert_eq!(ambre(excel), None, "{excel}");
    }
}

#[test]
fn an_anchor_is_reported_once_per_formula() {
    let mut report = Report::default();
    let formula = Formula::from_excel("$A$1+$B$2", None, &mut report);
    assert!(formula.is_ok());
    assert_eq!(
        report
            .count(XlsxConstruct::AbsoluteReference, Outcome::Approximated)
            .get(),
        1
    );
}

#[test]
fn a_newer_function_takes_its_prefix_on_export() {
    let Ok(formula) = Formula::from_ambre("=IFS(A1>0,XOR(TRUE,FALSE),1)+SUM(A1:A2)") else {
        panic!("the formula reads");
    };
    assert_eq!(
        formula.excel(),
        "_xlfn.IFS(A1>0,_xlfn.XOR(TRUE,FALSE),1)+SUM(A1:A2)"
    );
    assert_eq!(
        Formula::from_ambre("=1/0+#VALUE!").map(|f| f.excel().to_owned()),
        Ok("1/0+#VALUE!".to_owned())
    );
    assert_eq!(
        Formula::from_ambre("SUM(A1)"),
        Err(FormulaError::NotAFormula)
    );
}

#[test]
fn an_array_formula_stays_excels_with_its_range() {
    let range = CellRange::parse("A1:A3");
    let Ok(formula) = Formula::from_excel("B1:B3*2", range, &mut Report::default()) else {
        panic!("the formula reads");
    };
    assert_eq!((formula.ambre(), formula.array()), (None, range));
}

/// A small Trame formula: references, whole lines, calls, strings,
/// errors and operators, as a user types them.
fn trame_formula() -> impl Strategy<Value = String> {
    let leaf = prop_oneof![
        (0u32..30, 0u32..60).prop_map(|(c, r)| {
            let mut s = String::new();
            let _ = cellref::write_col_letters(&mut s, Pos::new(c));
            format!("{s}{}", r + 1)
        }),
        (0u32..1000).prop_map(|n| n.to_string()),
        "[a-z ]{0,6}".prop_map(|s| format!("\"{s}\"")),
        Just("#REF!".to_owned()),
        Just("#VALUE!".to_owned()),
        Just("TRUE".to_owned()),
        Just("A:C".to_owned()),
        Just("2:5".to_owned()),
        Just("'My Sheet'!B2".to_owned()),
    ];
    leaf.prop_recursive(4, 24, 3, |inner| {
        prop_oneof![
            (
                inner.clone(),
                prop::sample::select(vec!["+", "-", "*", "/", "&", "<>", "^"]),
                inner.clone()
            )
                .prop_map(|(a, op, b)| format!("{a}{op}{b}")),
            (
                prop::sample::select(vec!["SUM", "IFS", "XOR", "CONCAT", "IF", "TEXTJOIN"]),
                prop::collection::vec(inner, 1..3)
            )
                .prop_map(|(f, args)| format!("{f}({})", args.join(","))),
        ]
    })
    .prop_map(|body| format!("={body}"))
}

proptest! {
    #[test]
    fn a_trame_formula_survives_the_round_trip_through_excel(text in trame_formula()) {
        let Ok(formula) = Formula::from_ambre(&text) else {
            return Err(TestCaseError::fail("a generated formula reads"));
        };
        let mut report = Report::default();
        let Ok(back) = Formula::from_excel(formula.excel(), None, &mut report) else {
            return Err(TestCaseError::fail("the Excel text reads back"));
        };
        prop_assert_eq!(back.ambre(), Some(text.as_str()));
    }

    #[test]
    fn a_shift_there_and_back_restores_the_formula(text in trame_formula(), rows in 0i64..50, cols in 0i64..20) {
        let body = text.get(1..).unwrap_or_default();
        let there = shift(body, Delta::new(rows), Delta::new(cols));
        prop_assert_eq!(shift(&there, Delta::new(-rows), Delta::new(-cols)), body);
    }

    #[test]
    fn any_text_lexes_or_is_refused_without_a_panic(text in "\\PC{0,40}") {
        let _ = excel_to_ambre(&text, &mut Report::default());
        let _ = shift(&text, Delta::new(3), Delta::new(-2));
        let _ = ambre_to_excel(&text);
    }
}
