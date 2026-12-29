use ambre_core::Validated;
use ambre_core::index::{Delta, Pos};
use proptest::prelude::*;

use super::*;
use crate::cellref::CellRange;
use crate::formula::dialect::{ambre_to_excel, excel_to_ambre};
use crate::report::{Outcome, XlsxConstruct};
use crate::{Report, cellref};
use ambre_core::index::Span;

fn ambre(excel: &str) -> Option<String> {
    excel_to_ambre(excel).map(Validated::into_string)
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
    assert_eq!(ambre("$A$1+B$2").as_deref(), Some("=$A$1+B$2"));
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
fn an_anchored_formula_is_carried_and_written_back_as_it_came() {
    for excel in ["$A$1+$B2-C$3", "SUM($A$1:A9)", "SUM($A:C)+SUM(2:$5)"] {
        let mut report = Report::default();
        let read = Formula::from_excel(excel, None, &mut report).expect("a formula");
        let ambre = read.ambre().expect("Trame spells it").to_owned();
        assert_eq!(ambre, format!("={excel}"));
        assert_eq!(
            report.count(XlsxConstruct::Formula, Outcome::Carried).get(),
            1,
            "{excel}"
        );
        let written = Formula::from_ambre(&ambre).expect("a Trame formula");
        assert_eq!(written.excel(), excel);
    }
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
        let _ = excel_to_ambre(&text);
        let _ = shift(&text, Delta::new(3), Delta::new(-2));
        let _ = ambre_to_excel(&text);
    }
}

/// `formula` with its selection drawn: `|` is a caret, `[..]` a sweep.
fn cycled(drawn: &str) -> Option<String> {
    let at = |c: char| drawn.find(c);
    let (from, to) = match (at('|'), at('[').zip(at(']'))) {
        (Some(caret), _) => (caret, caret),
        (_, Some((from, to))) => (from, to - 1),
        _ => panic!("no selection in {drawn}"),
    };
    let plain: String = drawn.chars().filter(|c| !"|[]".contains(*c)).collect();
    let (mut text, span) = cycle_anchors(&plain, Span::from_usize_range(from..to))?;
    let (from, to) = (span.start.to_usize(), span.end.to_usize());
    if from == to {
        text.insert(from, '|');
    } else {
        text.insert(to, ']');
        text.insert(from, '[');
    }
    Some(text)
}

#[test]
fn f4_turns_the_reference_under_the_caret_through_the_four_forms() {
    let forms = [
        "=2*A1|+B2",
        "=2*$A$1|+B2",
        "=2*A$1|+B2",
        "=2*$A1|+B2",
        "=2*A1|+B2",
    ];
    for pair in forms.windows(2) {
        assert_eq!(cycled(pair[0]).as_deref(), Some(pair[1]));
    }
    for (typed, turned) in [
        ("=|A1", "=$A$1|"),
        ("=a|a10", "=$AA$10|"),
        ("=SUM(A1|:B2", "=SUM($A$1|:B2"),
        ("=SUM(A1:B2|)", "=SUM(A1:$B$2|)"),
        ("=A|:C", "=$A|:C"),
        ("=$A|:C", "=A|:C"),
        ("=2:5|", "=2:$5|"),
        ("=She|et2!A1", "=Sheet2!$A$1|"),
        ("='It''s'!A1|", "='It''s'!$A$1|"),
        ("=IF(A1|;1,5;0)", "=IF($A$1|;1,5;0)"),
    ] {
        assert_eq!(cycled(typed).as_deref(), Some(turned), "{typed}");
    }
}

#[test]
fn f4_turns_each_reference_of_a_sweep_alike_and_keeps_it_swept() {
    let mut text = "=SUM([A1:$B2]+C3)".to_owned();
    let mut seen = Vec::new();
    for _ in 0..4 {
        text = cycled(&text).expect("a reference is swept");
        seen.push(text.clone());
    }
    assert_eq!(
        seen,
        [
            "=SUM([$A$1:$B$2]+C3)",
            "=SUM([A$1:B$2]+C3)",
            "=SUM([$A1:$B2]+C3)",
            "=SUM([A1:B2]+C3)",
        ]
    );
}

#[test]
fn f4_leaves_what_is_no_reference() {
    for typed in [
        "A1|",
        "|=A1",
        "=SU|M(A1)",
        "=A1+1|2",
        "=\"A|1\"",
        "=\"open A1|",
        "=TOTAL|",
        "=|",
        "|",
    ] {
        assert_eq!(cycled(typed), None, "{typed}");
    }
}

/// `formula` with each reference between brackets, its sheet before a `|`.
fn marked(formula: &str) -> String {
    let mut out = formula.to_owned();
    for found in typed_references(formula).into_iter().rev() {
        out.insert(found.cells.end.to_usize(), ']');
        if !found.sheet.is_empty() {
            out.insert(found.cells.start.to_usize(), '|');
        }
        out.insert(found.whole().start.to_usize(), '[');
    }
    out
}

#[test]
fn the_references_of_a_typed_formula_are_found_where_they_stand() {
    for (typed, found) in [
        ("=A1+b2", "=[A1]+[b2]"),
        ("=SUM(A1:$B$2,C3)", "=SUM([A1:$B$2],[C3])"),
        ("=SUM(A:C)+SUM(2:$5)", "=SUM([A:C])+SUM([2:$5])"),
        ("=Rates!B2:B4*2", "=[Rates!|B2:B4]*2"),
        ("='Q3 é'!B2", "=['Q3 é'!|B2]"),
        // A function, a name, a number and a string are no reference.
        ("=LOG10(2)&\"A1\"&rate", "=LOG10(2)&\"A1\"&rate"),
        // What a person has not closed yet hides nothing before it.
        ("=A1&\"B2", "=[A1]&\"B2"),
        ("=A1:", "=[A1]:"),
        ("A1", "A1"),
        ("", ""),
    ] {
        assert_eq!(marked(typed), found);
    }
}

#[test]
fn a_reference_stands_after_a_sign_a_parenthesis_or_a_separator() {
    let place = |drawn: &str| {
        let at = |c: char| drawn.find(c);
        let (from, to) = match (at('|'), at('[').zip(at(']'))) {
            (Some(caret), _) => (caret, caret),
            (_, Some((from, to))) => (from, to - 1),
            _ => panic!("no selection in {drawn}"),
        };
        let plain: String = drawn.chars().filter(|c| !"|[]".contains(*c)).collect();
        reference_place(&plain, Span::from_usize_range(from..to)).is_some()
    };
    for stands in [
        "=|",
        "=2*|",
        "=2* |",
        "=SUM(|",
        "=SUM(|)",
        "=SUM(A1,|",
        "=SUM(A1, |, 3)",
        "=A1:|",
        "=1-|",
        "=A1>=|",
        "=A1&|",
        "=2*[B4]",
        "=2*[B4]+1",
    ] {
        assert!(place(stands), "{stands}");
    }
    for ends in [
        "|",
        "12|",
        "a+|",
        "=A1|",
        "=A1 |",
        "=SUM|",
        "=SUM(A1)|",
        "=\"a|",
        "=\"a\"|",
        "=2|",
        "=|A1",
        "=|SUM(A1)",
        "=50%|",
        "=[A]1",
        "|=1",
    ] {
        assert!(!place(ends), "{ends}");
    }
}
