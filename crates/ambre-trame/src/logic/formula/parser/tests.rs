// ambre-trame/src/logic/formula/parser/tests.rs
// Parser unit tests (descendant module: sees the private combinators).

use super::*;
use crate::logic::formula::ACTIVE_SHEET;
use crate::logic::formula::render::render;
use crate::logic::formula::types::{BinOpKind, Expr};
use crate::logic::formula::{CellRef, CellValue, FormulaError, ParseError, SheetQualifier};
use crate::{Col, Row};
use ambre_core::id::{Id, Sheet};
use ambre_core::index::Pos;

fn parse(input: &str) -> Expr {
    parse_formula(input).unwrap_or_else(|e| panic!("parse failed: {e}"))
}

/// A literal past the largest number is no number a formula holds, so the
/// formula is refused rather than read as an infinity (`TRAME-245`).
#[test]
fn a_literal_past_the_largest_number_is_refused() {
    let digits = format!("1{}", "0".repeat(400));
    assert!(parse_formula(&digits).is_err());
    assert!(parse_formula(&format!("{digits}-1")).is_err());
    // 300 digits are still a finite number.
    assert!(parse_formula(&"9".repeat(300)).is_ok());
}

#[test]
fn literal_number() {
    assert!(matches!(
        parse("42"),
        Expr::Literal(CellValue::Number(42.0))
    ));
    assert!(matches!(parse("-5"), Expr::UnaryOp { .. }));
    assert!(
        matches!(parse("1.23"), Expr::Literal(CellValue::Number(v)) if (v - 1.23).abs() < 0.001)
    );
}

/// `TRAME-397`: a number takes an exponent, in either case and with either
/// sign. The letter alone, or before a sign with no digit, is no exponent.
#[test]
fn literal_number_with_an_exponent() {
    for (text, expected) in [
        ("1e21", 1e21),
        ("1E21", 1e21),
        ("1E+21", 1e21),
        ("1.5E-3", 0.0015),
        ("0E5", 0.0),
    ] {
        assert!(
            matches!(parse(text), Expr::Literal(CellValue::Number(n)) if n == expected),
            "{text}"
        );
    }
    for text in ["1E", "1E+", "1E5.5", "1E21A", "1 E21", "1E999"] {
        assert!(parse_formula(text).is_err(), "{text}");
    }
}

/// `TRAME-397`: `E21` is a cell, and `1E21` beside it is a number.
#[test]
fn an_exponent_never_takes_a_cell_of_column_e() {
    assert!(matches!(parse("E21"), Expr::CellRef(_)));
    for text in ["E21*1E+21", "1E+21*E21", "1*E21", "E1:E21"] {
        assert_eq!(crate::logic::formula::render::render(&parse(text)), text);
    }
}

/// `TRAME-032`, `TRAME-397`: a literal the plain digits would drown is
/// written with an exponent, and reads back as the same number.
#[test]
fn a_literal_far_from_one_is_written_with_an_exponent() {
    for (text, written) in [
        ("1e21", "1E+21"),
        ("1.5E300", "1.5E+300"),
        ("2E-10", "2E-10"),
        ("1E20", "100000000000000000000"),
        ("1.5E-3", "0.0015"),
        ("1E-400", "0"),
    ] {
        let shown = crate::logic::formula::render::render(&parse(text));
        assert_eq!(shown, written, "{text}");
        assert_eq!(crate::logic::formula::render::render(&parse(&shown)), shown);
    }
}

#[test]
fn literal_string() {
    assert!(matches!(parse(r#""hello""#), Expr::Literal(CellValue::Text(s)) if s == "hello"));
}

#[test]
fn literal_bool() {
    assert!(matches!(
        parse("TRUE"),
        Expr::Literal(CellValue::Boolean(true))
    ));
    assert!(matches!(
        parse("FALSE"),
        Expr::Literal(CellValue::Boolean(false))
    ));
}

#[test]
fn cell_reference() {
    assert!(matches!(
        parse("A1"),
        Expr::CellRef(CellRef {
            row: ROW_0,
            col: COL_0,
            ..
        })
    ));
    assert!(matches!(
        parse("B2"),
        Expr::CellRef(CellRef {
            row: ROW_1,
            col: COL_1,
            ..
        })
    ));
    assert!(matches!(
        parse("AA100"),
        Expr::CellRef(CellRef {
            row: ROW_99,
            col: COL_26,
            ..
        })
    ));
}

#[test]
fn cell_range() {
    match parse("A1:B10") {
        Expr::Range(r) => {
            assert_eq!(r.row_start, Pos::<Row>::new(0));
            assert_eq!(r.row_end, Pos::<Row>::new(9));
            assert_eq!(r.col_start, Pos::<Col>::new(0));
            assert_eq!(r.col_end, Pos::<Col>::new(1));
        }
        other => panic!("expected Range, got {other:?}"),
    }
}

#[test]
fn arithmetic_add() {
    match parse("A1+B2") {
        Expr::BinOp {
            kind: BinOpKind::Add,
            ..
        } => {}
        other => panic!("expected Add, got {other:?}"),
    }
}

#[test]
fn arithmetic_precedence() {
    let ast = parse("1+2*3");
    match &ast {
        Expr::BinOp {
            kind: BinOpKind::Add,
            rhs,
            ..
        } => {
            assert!(matches!(
                **rhs,
                Expr::BinOp {
                    kind: BinOpKind::Mul,
                    ..
                }
            ));
        }
        other => panic!("expected Add with Mul rhs, got {other:?}"),
    }
}

#[test]
fn parens_override_precedence() {
    let ast = parse("(1+2)*3");
    match &ast {
        Expr::BinOp {
            kind: BinOpKind::Mul,
            lhs,
            ..
        } => {
            assert!(matches!(
                **lhs,
                Expr::BinOp {
                    kind: BinOpKind::Add,
                    ..
                }
            ));
        }
        other => panic!("expected Mul with Add lhs, got {other:?}"),
    }
}

#[test]
fn comparison_eq() {
    match parse("A1=B1") {
        Expr::BinOp {
            kind: BinOpKind::Eq,
            ..
        } => {}
        other => panic!("expected Eq, got {other:?}"),
    }
}

#[test]
fn comparison_chain() {
    match parse("A1<B1") {
        Expr::BinOp {
            kind: BinOpKind::Lt,
            ..
        } => {}
        other => panic!("expected Lt, got {other:?}"),
    }
}

#[test]
fn concatenation() {
    match parse(r#"A1&"hello""#) {
        Expr::BinOp {
            kind: BinOpKind::Concat,
            ..
        } => {}
        other => panic!("expected Concat, got {other:?}"),
    }
}

#[test]
fn function_no_args() {
    match parse("PI()") {
        Expr::FnCall { name, args } => {
            assert_eq!(name.as_str(), "PI");
            assert!(args.is_empty());
        }
        other => panic!("expected FnCall, got {other:?}"),
    }
}

#[test]
fn function_single_arg() {
    match parse("SUM(A1:A10)") {
        Expr::FnCall { name, args } => {
            assert_eq!(name.as_str(), "SUM");
            assert_eq!(args.len(), 1);
            assert!(matches!(&args[0], Expr::Range(_)));
        }
        other => panic!("expected FnCall SUM, got {other:?}"),
    }
}

// -- Sheet-qualified references & named ranges ----------------------------

use super::super::types::{EngineSheet, FormulaCtx, NameTarget, RangeDep};

const COL_0: Pos<Col> = Pos::<Col>::new(0);
const COL_1: Pos<Col> = Pos::<Col>::new(1);
const COL_26: Pos<Col> = Pos::<Col>::new(26);
const ROW_0: Pos<Row> = Pos::<Row>::new(0);
const ROW_1: Pos<Row> = Pos::<Row>::new(1);
const ROW_2: Pos<Row> = Pos::<Row>::new(2);
const ROW_4: Pos<Row> = Pos::<Row>::new(4);
const ROW_9: Pos<Row> = Pos::<Row>::new(9);
const ROW_99: Pos<Row> = Pos::<Row>::new(99);

const S0: Pos<EngineSheet> = ACTIVE_SHEET;
const S2: Pos<EngineSheet> = Pos::<EngineSheet>::new(2);
const S3: Pos<EngineSheet> = Pos::<EngineSheet>::new(3);
const S5: Pos<EngineSheet> = Pos::<EngineSheet>::new(5);

/// Test context: `Sheet2` -> index 2, name `TOTAL` -> `B1:B3` on sheet 2,
/// canonical id `#s2` -> index 2 (`#gone` resolves to nothing).
struct TestCtx;
impl FormulaCtx for TestCtx {
    fn resolve_sheet(&self, name: &crate::message::SheetName) -> Option<Pos<EngineSheet>> {
        match name.as_str() {
            "Sheet1" => Some(S0),
            "Sheet2" => Some(S2),
            "My Sheet" => Some(S5),
            _ => None,
        }
    }
    fn resolve_sheet_id(&self, id: &Id<Sheet>) -> Option<Pos<EngineSheet>> {
        match id.as_str() {
            "s2" => Some(S2),
            _ => None,
        }
    }
    fn resolve_name(
        &self,
        name: &ambre_core::Validated<crate::message::DefinedName>,
    ) -> Option<NameTarget> {
        match name.as_str() {
            "TOTAL" => Some(NameTarget::Range(RangeDep::with_sheet(
                S2,
                Pos::<Row>::new(0),
                Pos::<Row>::new(2),
                Pos::<Col>::new(1),
                Pos::<Col>::new(1),
            ))),
            "PIVOT" => Some(NameTarget::Cell(CellRef::with_sheet(
                S0,
                Pos::<Row>::new(4),
                Pos::<Col>::new(0),
            ))),
            _ => None,
        }
    }
}

fn resolve(src: &str, default_sheet: Pos<EngineSheet>) -> Result<Expr, ParseError> {
    resolve_refs(parse(src), default_sheet, &TestCtx)
}

#[test]
fn sheet_qualified_cell_parses() {
    assert!(matches!(parse("Sheet2!A1"), Expr::SheetRef { .. }));
}

#[test]
fn sheet_qualified_resolves_index() {
    match resolve("Sheet2!A1", S0).unwrap() {
        Expr::CellRef(CellRef {
            sheet: S2,
            row: ROW_0,
            col: COL_0,
            ..
        }) => {}
        other => panic!("expected sheet-2 cell, got {other:?}"),
    }
}

#[test]
fn quoted_sheet_name_with_space() {
    match resolve("'My Sheet'!B2", S0).unwrap() {
        Expr::CellRef(CellRef {
            sheet: S5,
            row: ROW_1,
            col: COL_1,
            ..
        }) => {}
        other => panic!("expected sheet-5 cell, got {other:?}"),
    }
}

#[test]
fn sheet_qualified_range_resolves() {
    match resolve("Sheet2!A1:A10", S0).unwrap() {
        Expr::Range(RangeDep {
            sheet: S2,
            row_start: ROW_0,
            row_end: ROW_9,
            ..
        }) => {}
        other => panic!("expected sheet-2 range, got {other:?}"),
    }
}

#[test]
fn id_qualified_cell_resolves_index() {
    match resolve("#s2!A1", S0).unwrap() {
        Expr::CellRef(CellRef {
            sheet: S2,
            row: ROW_0,
            col: COL_0,
            ..
        }) => {}
        other => panic!("expected sheet-2 cell, got {other:?}"),
    }
}

#[test]
fn id_qualified_with_underscore_and_leading_digit() {
    // A peer-scoped id can start with a hex digit and contain '_'.
    assert!(matches!(
        parse("#00a_2f!A1"),
        Expr::SheetRef { sheet: SheetQualifier::Id(id), .. } if id.as_str() == "00a_2f"
    ));
}

#[test]
fn deleted_sheet_id_yields_broken_ref() {
    match resolve("#gone!A1", S0).unwrap() {
        Expr::Literal(CellValue::Error(FormulaError::BrokenRef)) => {}
        other => panic!("expected #REF! literal, got {other:?}"),
    }
}

#[test]
fn unknown_sheet_name_is_parse_error() {
    assert!(resolve("Nope!A1", S0).is_err());
}

#[test]
fn unqualified_ref_takes_default_sheet() {
    match resolve("A1", S3).unwrap() {
        Expr::CellRef(CellRef {
            sheet: S3,
            row: ROW_0,
            col: COL_0,
            ..
        }) => {}
        other => panic!("expected default-sheet cell, got {other:?}"),
    }
}

#[test]
fn unknown_sheet_is_error() {
    assert!(resolve("Nope!A1", S0).is_err());
}

#[test]
fn named_range_resolves() {
    match resolve("SUM(TOTAL)", S0).unwrap() {
        Expr::FnCall { name, args } => {
            assert_eq!(name.as_str(), "SUM");
            assert!(matches!(
                &args[0],
                Expr::Range(RangeDep {
                    sheet: S2,
                    row_start: ROW_0,
                    row_end: ROW_2,
                    ..
                })
            ));
        }
        other => panic!("expected SUM(range), got {other:?}"),
    }
}

#[test]
fn named_cell_in_arithmetic() {
    // PIVOT + 1 -> CellRef(sheet 0, E1) added to 1.
    match resolve("PIVOT+1", S0).unwrap() {
        Expr::BinOp { lhs, .. } => {
            assert!(matches!(
                *lhs,
                Expr::CellRef(CellRef {
                    sheet: S0,
                    row: ROW_4,
                    col: COL_0,
                    ..
                })
            ));
        }
        other => panic!("expected BinOp, got {other:?}"),
    }
}

#[test]
fn undefined_name_is_error() {
    assert!(matches!(
        resolve("UNKNOWN", S0).unwrap(),
        Expr::Literal(CellValue::Error(FormulaError::NameError))
    ));
}

#[test]
fn bareword_name_does_not_shadow_cell_ref() {
    // `A1` is a valid cell ref, never treated as a name.
    assert!(matches!(resolve("A1", S0).unwrap(), Expr::CellRef(_)));
}

#[test]
fn function_multiple_args() {
    match parse("IF(A1>5, 1, 0)") {
        Expr::FnCall { name, args } => {
            assert_eq!(name.as_str(), "IF");
            assert_eq!(args.len(), 3);
        }
        other => panic!("expected FnCall IF, got {other:?}"),
    }
}

#[test]
fn power_left_associative() {
    let ast = parse("2^3^2");
    match &ast {
        Expr::BinOp {
            kind: BinOpKind::Pow,
            lhs,
            rhs,
        } => {
            assert!(matches!(
                **lhs,
                Expr::BinOp {
                    kind: BinOpKind::Pow,
                    ..
                }
            ));
            assert!(matches!(**rhs, Expr::Literal(CellValue::Number(2.0))));
        }
        other => panic!("expected left-assoc pow, got {other:?}"),
    }
}

#[test]
fn empty_formula() {
    assert!(parse_formula("").is_err());
    assert!(parse_formula("   ").is_err());
}

#[test]
fn invalid_formula() {
    assert!(parse_formula("=1").is_err());
    assert!(parse_formula("SUM(").is_err());
}

#[test]
fn error_literal_reparses() {
    // The renderer emits `#REF!` whenever a paste drives a reference off the
    // grid, and the Logic thread re-parses that text on write. Without an error
    // literal in the grammar the cell would settle on `#PARSE!`, not `#REF!`.
    assert!(matches!(
        parse("#REF!"),
        Expr::Literal(CellValue::Error(FormulaError::BrokenRef))
    ));
    assert!(matches!(parse("1+#REF!"), Expr::BinOp { .. }));
    assert!(matches!(
        parse("#N/A"),
        Expr::Literal(CellValue::Error(FormulaError::NaError))
    ));
    assert!(matches!(
        parse("#DIV/0!"),
        Expr::Literal(CellValue::Error(FormulaError::DivisionByZero))
    ));
}

#[test]
fn the_type_error_reads_as_the_value_code_of_the_suites() {
    // `TRAME-313`: the type error spells `#VALUE!`, the code a user and an
    // imported file already know, so the grammar reads that literal back.
    assert!(matches!(
        parse("#VALUE!"),
        Expr::Literal(CellValue::Error(FormulaError::TypeError))
    ));
    assert_eq!(FormulaError::TypeError.to_string(), "#VALUE!");
}

#[test]
fn sheet_qualifier_still_wins_over_the_error_literal() {
    // Both start with `#`: `#s0!A1` must stay a sheet-qualified reference.
    assert!(matches!(parse("#s0!A1"), Expr::SheetRef { .. }));
}

#[test]
fn row_zero_is_not_a_reference() {
    // Rows are 1-based in A1 syntax, so `A0` names nothing. It must fall through
    // to the named-range parser rather than silently aliasing row 1.
    assert!(matches!(parse("A0"), Expr::Name(n) if n.as_str() == "A0"));
    assert!(matches!(parse("A1"), Expr::CellRef(r) if r.row == Pos::<Row>::new(0)));
}

#[test]
fn bool_literal_matches_only_a_whole_word() {
    // A named range that merely starts with TRUE/FALSE must stay a bareword;
    // consuming the prefix left ":VALUE" as unparsed trailing input.
    assert!(matches!(parse("TRUEVALUE"), Expr::Name(n) if n.as_str() == "TRUEVALUE"));
    assert!(matches!(parse("FALSEY"), Expr::Name(n) if n.as_str() == "FALSEY"));
    assert!(matches!(
        parse("TRUE"),
        Expr::Literal(CellValue::Boolean(true))
    ));
    assert!(matches!(parse("TRUE+1"), Expr::BinOp { .. }));
}

/// `TRAME-013`: the formula the fuzzer found, 2 356 nested parentheses,
/// overflowed the stack. Past each bound the formula is refused as an error.
#[test]
fn a_formula_past_a_bound_is_refused_before_it_recurses() {
    let operators = usize::try_from(MAX_FORMULA_OPERATORS.get()).expect("a bound fits a usize");
    let nested = format!("{}1{}", "(".repeat(2_356), ")".repeat(2_356));
    assert!(parse_formula(&nested).is_err());
    let long = "1".repeat(MAX_FORMULA_CHARS.to_usize() + 1);
    assert!(parse_formula(&long).is_err());
    let chain = vec!["1"; operators + 2].join("+");
    assert!(parse_formula(&chain).is_err());
    // Inside a string an operator or a parenthesis is text.
    let text = format!("\"{}\"", "(-".repeat(operators));
    assert!(parse_formula(&text).is_ok());
}

/// `TRAME-013`, audit `W435`: a quoted sheet name or a brace that never
/// closes hides nothing from the scan. The scan reads each span as the grammar
/// does, so a nesting past the bound is refused before the parser recurses.
#[test]
fn a_brace_or_a_quote_in_a_sheet_name_hides_no_nesting_from_the_bound() {
    let deep = format!("{}1{}", "(".repeat(3_000), ")".repeat(3_000));
    for prefix in ["'{'!A1+", "'a\"b'!A1+", "{1|", "'Bob''s'!A1+"] {
        let formula = format!("{prefix}{deep}");
        assert!(
            matches!(parse_formula(&formula), Err(ParseError::TooDeep)),
            "the nesting after {prefix} is counted"
        );
    }
    // A closed stored reference and a quoted name still parse.
    assert!(parse_formula("'{x}'!A1+{1|A}").is_ok());
}

/// `TRAME-013`: the worst formula each bound still admits parses, compiles,
/// renders and drops on a 1 MiB stack, the default of a wasm thread. A debug
/// build spends several times the stack per level, so it gets 16 MiB.
#[test]
fn the_worst_admitted_formula_fits_a_small_stack() {
    let operators = usize::try_from(MAX_FORMULA_OPERATORS.get()).expect("a bound fits a usize");
    let nesting = usize::try_from(MAX_FORMULA_NESTING.get()).expect("a bound fits a usize");
    let worst = [
        format!("{}1{}", "SUM(".repeat(nesting), ")".repeat(nesting)),
        vec!["1"; operators + 1].join("^"),
        vec!["1"; operators + 1].join("+"),
        format!("{}1", "-".repeat(operators)),
    ];
    let run = std::thread::Builder::new()
        .stack_size(if cfg!(debug_assertions) {
            16 << 20
        } else {
            1 << 20
        })
        .spawn(move || {
            let mut indices = crate::logic::hash::HashMap::default();
            indices.insert(S0, crate::logic::formula::test_index::index_with(4, 4));
            for formula in &worst {
                let ast = parse_formula(formula).expect("admitted");
                let _ = crate::logic::formula::compile::compile(&ast, &indices);
                let _ = crate::logic::formula::render::render(&ast);
            }
        })
        .expect("thread spawns");
    assert!(run.join().is_ok());
}

// -----------------------------------------------------------------------------
// Anchors
// -----------------------------------------------------------------------------

/// Every form of an anchored reference reads, and writes back the text it was
/// read from (`TRAME-370`).
#[test]
fn each_anchored_form_writes_back_as_typed() {
    for text in [
        "$A$1",
        "$A1",
        "A$1",
        "$A$1:B2",
        "A1:$B$2",
        "$A1:B$2",
        "$A:$A",
        "$A:B",
        "$1:$1",
        "2:$5",
        "Sheet2!$A$1",
        "'My Sheet'!$A1:B$2",
        "#s2!A$1",
        "SUM($A$1:A9)*$B$1",
    ] {
        assert_eq!(render(&parse(text)), text);
    }
}

/// An anchor belongs to its corner: it follows the corner when the range is
/// written from its top left (`TRAME-368`).
#[test]
fn an_anchor_follows_its_corner_when_a_range_is_put_in_order() {
    assert_eq!(render(&parse("$B$2:A1")), "A1:$B$2");
    assert_eq!(render(&parse("A$2:$B1")), "A1:$B$2");
    assert_eq!(render(&parse("$C:A")), "A:$C");
    assert_eq!(render(&parse("$5:2")), "2:$5");
}

/// A `$` with no axis behind it is no reference.
#[test]
fn a_stray_anchor_does_not_read() {
    for text in ["$", "$$A1", "A$", "A1$", "$1", "$SUM(A1)", "A$$1", "$A$"] {
        assert!(parse_formula(text).is_err(), "{text}");
    }
}
