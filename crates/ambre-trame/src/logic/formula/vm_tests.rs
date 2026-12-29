use super::super::compile::compile;
use super::super::parser::parse_formula;
use super::super::test_index::{index_with, indices_with};
use super::super::types::ACTIVE_SHEET;
use super::super::types::CellValue;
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

/// Compile `src` for the cell at `(0, fcol)` over a 10x10 sheet. Evaluate it
/// against `cache` (plain cell values keyed by their bound `CellId`) and
/// return the result text. Exercises `PushCell`/`EvalRange` resolution.
fn eval_with_cells(src: &str, fcol: u32, cache: HashMap<CellId, CellValue>) -> String {
    let indices = indices_with(10, 10);
    let bc = compile(&parse_formula(src).unwrap(), &indices);
    let mut bcc = BytecodeCache::new();
    bcc.insert(cell(0, fcol), bc);
    let mut ctx = EvalContext::new(&bcc, &cache, &indices, Instant::<SheetDateTime>::new(0.0));
    ctx.eval_cell(cell(0, fcol)).to_display()
}

#[test]
fn push_cell_reads_bound_value() {
    let mut cache = HashMap::default();
    cache.insert(cell(0, 0), CellValue::Number(7.0)); // A1 = 7
    assert_eq!(eval_with_cells("A1*2", 1, cache), "14");
}

#[test]
fn push_cell_virtual_beyond_used_range_reads_empty() {
    // Column Z (25) is past the 10 materialized columns -> virtual -> Empty,
    // so the sum is just the literal addend.
    assert_eq!(eval_with_cells("Z1+5", 1, HashMap::default()), "5");
}

#[test]
fn push_cell_deleted_bound_yields_ref_error() {
    // Compile `=A1` (binds A1 -> Bound(row0,col0)) then evaluate against an
    // index whose row 0 has been deleted: the bound uid is gone -> #REF!.
    let indices_full = indices_with(10, 10);
    let bc = compile(&parse_formula("A1").unwrap(), &indices_full);
    let mut bcc = BytecodeCache::new();
    bcc.insert(cell(0, 1), bc);

    let mut idx = index_with(10, 10);
    idx.apply_delete_row(Pos::<Row>::new(0)); // removes row_uid(0)
    let mut indices = HashMap::default();
    indices.insert(ACTIVE_SHEET, idx);

    let cache = HashMap::default();
    let mut ctx = EvalContext::new(&bcc, &cache, &indices, Instant::<SheetDateTime>::new(0.0));
    assert!(matches!(
        ctx.eval_cell(cell(0, 1)),
        CellValue::Error(FormulaError::BrokenRef)
    ));
}

#[test]
fn every_operator_propagates_an_operand_error() {
    // An operand carrying `#REF!` must surface `#REF!`, whatever the operator.
    // `Div`/`Pow` used to collapse it into `#VALUE!`, `Concat` rendered it as
    // the text "#REF!", and the comparisons answered a plain boolean.
    for src in [
        "1/A1", "A1/1", "A1^2", "2^A1", "1+A1", "\"x\"&A1", "A1&\"x\"", "A1=1", "A1<>1", "A1<1",
        "A1>=1",
    ] {
        let mut cache = HashMap::default();
        cache.insert(cell(0, 0), CellValue::Error(FormulaError::BrokenRef));
        assert_eq!(eval_with_cells(src, 1, cache), "#REF!", "formula: ={src}");
    }
}

#[test]
fn unary_not_propagates_an_operand_error() {
    // The parser never emits a unary NOT today, so drive the op directly.
    let bc = super::super::types::CellBytecode {
        ops: vec![
            Op::PushError(FormulaError::BrokenRef),
            super::super::types::Op::Not,
        ],
        cell_deps: vec![],
        range_deps: vec![],
    };
    let bcc = BytecodeCache::new();
    let cache = HashMap::default();
    let indices = indices_with(10, 10);
    let mut ctx = EvalContext::new(&bcc, &cache, &indices, Instant::<SheetDateTime>::new(0.0));
    assert!(matches!(
        ctx.execute(&bc),
        CellValue::Error(FormulaError::BrokenRef)
    ));
}

#[test]
fn an_empty_operand_compares_at_its_peer_zero() {
    // `as_number` reads `Empty` as 0, so `=A1+1` answers 1 on a blank A1. The
    // comparisons refused that same operand and answered `#VALUE!`. A formula
    // dragged one row past the end of its data (`=IF(A1>5,..)`, `=A1=0`)
    // broke on the blank cell instead of reading it as zero.
    for (src, expect) in [
        ("A1=0", "true"),
        ("A1<>0", "false"),
        ("A1<1", "true"),
        ("A1>0", "false"),
        ("A1>=0", "true"),
        ("A1<=0", "true"),
        ("IF(A1>5,\"big\",\"small\")", "small"),
        // Against text, the zero is the empty string.
        ("A1<\"x\"", "true"),
        ("A1=\"\"", "true"),
        // Against a boolean, it is `false`.
        ("A1=FALSE", "true"),
        ("A1<TRUE", "true"),
    ] {
        assert_eq!(
            eval_with_cells(src, 1, HashMap::default()),
            expect,
            "formula: ={src}"
        );
    }
    // Two blanks are equal, and order as equal.
    assert_eq!(eval_with_cells("A1=B1", 2, HashMap::default()), "true");
    assert_eq!(eval_with_cells("A1<B1", 2, HashMap::default()), "false");
    assert_eq!(eval_with_cells("A1>=B1", 2, HashMap::default()), "true");
}

/// The operators compare text whatever its case, as Excel does, through
/// the fold `FIND`, `SEARCH` and the lookups share (`TRAME-252`).
#[test]
fn text_compares_whatever_its_case() {
    for (src, expect) in [
        ("\"abc\"=\"ABC\"", "true"),
        ("\"abc\"<>\"ABC\"", "false"),
        ("\"a\"<\"B\"", "true"),
        ("\"B\">\"a\"", "true"),
        ("\"a\"<=\"A\"", "true"),
        ("\"A\">=\"a\"", "true"),
        ("\"\u{3C3}\"=\"\u{3C2}\"", "true"),
        ("\"a\"=\"b\"", "false"),
    ] {
        assert_eq!(
            eval_with_cells(src, 1, HashMap::default()),
            expect,
            "formula: ={src}"
        );
    }
}

/// A formula orders two texts as a sort does. Of two texts `=` calls
/// different, one comes first (`TRAME-444`).
#[test]
fn a_formula_orders_texts_as_a_sort_does() {
    for (src, expect) in [
        ("\"\u{c9}mile\"<\"Eric\"", "true"),
        ("\"\u{e9}\">\"z\"", "false"),
        ("\"\u{e9}\">\"e\"", "true"),
        ("\"\u{e9}\"=\"e\"", "false"),
        ("\"\u{e9}\"<=\"\u{c9}\"", "true"),
        // One accent, spelled as one character and as two.
        ("\"\u{e9}\"=\"e\u{301}\"", "false"),
        ("\"\u{e9}\">\"e\u{301}\"", "true"),
        ("\"\u{e9}\"<\"e\u{301}\"", "false"),
    ] {
        assert_eq!(
            eval_with_cells(src, 1, HashMap::default()),
            expect,
            "formula: ={src}"
        );
    }
}

/// A criterion with an order agrees with the operators, over the same column
/// (`TRAME-444`).
#[test]
fn a_criterion_orders_texts_as_a_sort_does() {
    for (criterion, count, sum) in [
        (">=e", "3", "14"),
        ("<e", "1", "1"),
        (">\u{e9}", "2", "12"),
        ("<=\u{e9}", "2", "3"),
        ("<f", "3", "7"),
    ] {
        let mut cells = HashMap::default();
        for (row, name) in (0_u32..).zip(["d", "\u{e9}", "\u{c9}mile", "z"]) {
            cells.insert(cell(row, 0), CellValue::Text(name.to_owned()));
            cells.insert(cell(row, 1), CellValue::Number(f64::from(1 << row)));
        }
        let counted = format!("COUNTIF(A1:A4,\"{criterion}\")");
        assert_eq!(
            eval_with_cells(&counted, 3, cells.clone()),
            count,
            "={counted}"
        );
        let summed = format!("SUMIF(A1:A4,\"{criterion}\",B1:B4)");
        assert_eq!(eval_with_cells(&summed, 3, cells), sum, "={summed}");
    }
}

#[test]
fn booleans_order_false_before_true() {
    // Ordering two booleans used to be `#VALUE!`, which left `=A1<TRUE` on a
    // blank cell answering a boolean while `=FALSE<TRUE` errored.
    assert_eq!(eval_formula("FALSE<TRUE").to_display(), "true");
    assert_eq!(eval_formula("TRUE>FALSE").to_display(), "true");
    assert_eq!(eval_formula("TRUE>=TRUE").to_display(), "true");
}

#[test]
fn equality_is_relative_not_absolute() {
    // An absolute `f64::EPSILON` tolerance calls every pair of tiny numbers
    // equal: 1e-16 and 2e-16 differ by less than EPSILON yet are distinct.
    assert_eq!(
        eval_formula("0.0000000000000001=0.0000000000000002").to_display(),
        "false"
    );
    // ... while remaining tolerant of the usual binary-fraction drift.
    assert_eq!(eval_formula("0.1+0.2=0.3").to_display(), "true");
}

#[test]
fn call_with_more_than_255_arguments_keeps_them_all() {
    // `n_args` used to be a `u8`: the 256th argument wrapped the count to 0.
    // `SUM` was then called with no argument, and the formula silently
    // answered the last operand left on the stack instead of the total.
    let args = std::iter::repeat_n("1", 256).collect::<Vec<_>>().join(",");
    assert_eq!(eval_formula(&format!("SUM({args})")).to_display(), "256");
}

#[test]
fn eval_range_sums_bound_cells_and_ignores_virtual_tail() {
    // A1=1, A2=2, A3=3; SUM(A1:A100) spans far past the used range but the
    // virtual tail reads Empty, so the result is 6.
    let mut cache = HashMap::default();
    cache.insert(cell(0, 0), CellValue::Number(1.0));
    cache.insert(cell(1, 0), CellValue::Number(2.0));
    cache.insert(cell(2, 0), CellValue::Number(3.0));
    assert_eq!(eval_with_cells("SUM(A1:A100)", 2, cache), "6");
}

#[test]
fn eval_range_over_cell_cap_yields_ref_error() {
    // `A1:ZZ100000` spans 702 cols x 100000 rows (~70M cells), well past
    // MAX_RANGE_CELLS. The evaluator must refuse to materialize it and
    // collapse the range to a single #REF! value instead of allocating
    // gigabytes on a co-editor's box. A bare range surfaces the raw
    // `CellValue::Range`, so we can assert on its shape and content.
    match eval_formula("A1:ZZ100000") {
        CellValue::Range(r) => {
            assert_eq!((r.rows, r.cols), (Len::<Row>::ONE, Len::<Col>::ONE));
            assert!(matches!(
                r.values.as_slice(),
                [CellValue::Error(FormulaError::BrokenRef)]
            ));
        }
        other => panic!("expected a collapsed error range, got {other:?}"),
    }
}

/// `TRAME-037`: a chain of powers groups to the left, as Excel and Calc
/// read it. A formula then keeps its value across an xlsx round trip.
#[test]
fn a_chain_of_powers_groups_to_the_left() {
    assert_eq!(eval_formula("2^3^2").to_display(), "64");
    assert_eq!(eval_formula("2^(3^2)").to_display(), "512");
    assert_eq!(eval_formula("-2^2").to_display(), "4");
}

fn eval_formula(src: &str) -> CellValue {
    let ast = parse_formula(src).unwrap();
    let indices = indices_with(10, 10);
    let bc = compile(&ast, &indices);
    let cache = HashMap::default();
    let mut bc_cache_mut = BytecodeCache::new();
    bc_cache_mut.insert(cell(0, 0), bc);
    let bc_ref = bc_cache_mut.get(&cell(0, 0)).unwrap();
    let mut ctx = EvalContext::new(
        &bc_cache_mut,
        &cache,
        &indices,
        Instant::<SheetDateTime>::new(0.0),
    );
    // SAFETY-free: execute borrows bc_ref immutably; ctx borrows the same
    // cache immutably. Clone the bytecode to avoid the double borrow.
    let owned = bc_ref.clone();
    ctx.execute(&owned)
}

/// A range over the cap gets no grant, so no buffer is sized for it, and
/// the pass keeps its whole budget (`TRAME-209`).
#[test]
fn a_range_over_the_cap_is_granted_nothing() {
    let mut left = MAX_PASS_RANGE_CELLS;
    assert_eq!(
        grant_range(Len::<Row>::new(100_000), Len::<Col>::new(702), &mut left),
        None
    );
    assert_eq!(
        grant_range(
            Len::<Row>::new(u32::MAX),
            Len::<Col>::new(u32::MAX),
            &mut left
        ),
        None
    );
    assert_eq!(
        grant_range(
            Len::<Row>::new(u32::try_from(MAX_RANGE_CELLS.get() + 1).expect("fits a row count")),
            Len::<Col>::ONE,
            &mut left
        ),
        None
    );
    assert_eq!(left, MAX_PASS_RANGE_CELLS, "a refusal debits nothing");
    assert_eq!(
        grant_range(Len::<Row>::new(1_000), Len::<Col>::new(1_000), &mut left),
        Some(RangeGrant(MAX_RANGE_CELLS))
    );
    assert_eq!(left, MAX_PASS_RANGE_CELLS.minus(MAX_RANGE_CELLS));
    // Through the evaluator: the over-cap range leaves the budget whole.
    let ast = parse_formula("SUM(A1:ZZ100000)").unwrap();
    let indices = indices_with(10, 10);
    let bc = compile(&ast, &indices);
    let (cache, bc_cache) = (HashMap::default(), BytecodeCache::new());
    let mut ctx = EvalContext::new(
        &bc_cache,
        &cache,
        &indices,
        Instant::<SheetDateTime>::new(0.0),
    );
    assert_eq!(ctx.execute(&bc).to_display(), "#REF!");
    assert_eq!(ctx.range_cells_left, MAX_PASS_RANGE_CELLS);
}

/// The ranges of one pass share one budget (`TRAME-210`). Each range below
/// is under the per-range cap. The one that overdraws the pass reads `#REF!`.
#[test]
fn ranges_of_one_pass_share_one_budget() {
    let ast = parse_formula("SUM(A1:J10)").unwrap();
    let indices = indices_with(10, 10);
    let bc = compile(&ast, &indices);
    let cache = HashMap::default();
    let bc_cache = BytecodeCache::new();
    let mut ctx = EvalContext::new(
        &bc_cache,
        &cache,
        &indices,
        Instant::<SheetDateTime>::new(0.0),
    );
    assert_eq!(ctx.range_cells_left, MAX_PASS_RANGE_CELLS);
    // Room for two reads of the hundred cells, not three.
    ctx.range_cells_left = Count::<Cells>::new(250);
    assert_eq!(ctx.execute(&bc).to_display(), "0");
    assert_eq!(ctx.execute(&bc).to_display(), "0");
    assert_eq!(ctx.range_cells_left, Count::<Cells>::new(50));
    assert_eq!(ctx.execute(&bc).to_display(), "#REF!");
}

#[test]
fn literal_number() {
    assert_eq!(eval_formula("42").to_display(), "42");
}

#[test]
fn literal_string() {
    assert_eq!(eval_formula(r#""hello""#).to_display(), "hello");
}

#[test]
fn arithmetic() {
    assert_eq!(eval_formula("2+3").to_display(), "5");
    assert_eq!(eval_formula("10-3").to_display(), "7");
    assert_eq!(eval_formula("4*5").to_display(), "20");
    assert_eq!(eval_formula("10/2").to_display(), "5");
    assert_eq!(eval_formula("2^3").to_display(), "8");
}

#[test]
fn division_by_zero() {
    assert!(matches!(
        eval_formula("1/0"),
        CellValue::Error(FormulaError::DivisionByZero)
    ));
}

/// Every operator answers `#NUM!` for a result that is not a finite
/// number, division and negation included. `IFERROR` then catches it, and
/// `ISERROR` sees it (`TRAME-244`).
#[test]
fn an_operator_whose_result_is_not_finite_answers_num() {
    let cells = || {
        HashMap::from_iter([
            (cell(0, 0), CellValue::Number(1e308)),
            (cell(1, 0), CellValue::Number(0.1)),
            (cell(2, 0), CellValue::Number(f64::INFINITY)),
        ])
    };
    for (src, reads) in [
        ("A1/A2", "#NUM!"),
        ("A3/A3", "#NUM!"),
        ("-A3", "#NUM!"),
        ("A1*10", "#NUM!"),
        ("IFERROR(A1/A2, 0)", "0"),
        ("ISERROR(A1/A2)", "true"),
    ] {
        assert_eq!(eval_with_cells(src, 1, cells()), reads, "formula: ={src}");
    }
}

#[test]
fn concatenation() {
    assert_eq!(
        eval_formula(r#""hello"&" world""#).to_display(),
        "hello world"
    );
}

#[test]
fn comparisons() {
    assert_eq!(eval_formula("1=1").to_display(), "true");
    assert_eq!(eval_formula("1=2").to_display(), "false");
    assert_eq!(eval_formula("1>0").to_display(), "true");
    assert_eq!(eval_formula("1<0").to_display(), "false");
}

#[test]
fn negate() {
    assert_eq!(eval_formula("-5").to_display(), "-5");
    assert_eq!(eval_formula("--5").to_display(), "5");
}

#[test]
fn precedence() {
    assert_eq!(eval_formula("2+3*4").to_display(), "14");
    assert_eq!(eval_formula("(2+3)*4").to_display(), "20");
}

/// A text a formula would build past the bound reads `#VALUE!`, whatever
/// builds it: `REPT`, `&`, `CONCAT`, `TEXTJOIN` or `SUBSTITUTE`. A text at
/// the bound is still built whole (`TRAME-313`, audit `P33`).
#[test]
fn a_text_past_the_bound_reads_an_error_and_allocates_nothing() {
    assert_eq!(
        eval_formula(r#"REPT("x",3000000000)"#).to_display(),
        "#VALUE!"
    );
    assert_eq!(eval_formula(r#"REPT("xy",16384)"#).to_display(), "#VALUE!");
    let at_bound = eval_formula(r#"REPT("x",32767)"#).to_display();
    assert_eq!(
        ambre_core::char_len(&at_bound),
        super::super::text::TEXT_MAX_CHARS
    );
    assert_eq!(eval_formula(r#"REPT("",3000000000)"#).to_display(), "");

    // A1 holds 20 000 chars: one copy fits, two do not.
    let long = || {
        let mut cache = HashMap::default();
        cache.insert(cell(0, 0), CellValue::Text("y".repeat(20_000)));
        cache
    };
    assert_eq!(eval_with_cells("A1&A1", 1, long()), "#VALUE!");
    assert_eq!(eval_with_cells("CONCAT(A1,A1)", 1, long()), "#VALUE!");
    assert_eq!(
        eval_with_cells(r#"TEXTJOIN(",",TRUE,A1,A1)"#, 1, long()),
        "#VALUE!"
    );
    assert_eq!(
        eval_with_cells(r#"SUBSTITUTE(A1,"y","yy")"#, 1, long()),
        "#VALUE!"
    );
    assert_eq!(eval_with_cells("A1&\"z\"", 1, long()).len(), 20_001);
    assert_eq!(
        eval_with_cells(r#"SUBSTITUTE(A1,"y","z")"#, 1, long()),
        "z".repeat(20_000),
        "a replacement that does not grow the text is never refused"
    );
}

/// `TRAME-313`, audit `W436` and `W440`: `REPLACE`, and `SUBSTITUTE` with an
/// instance, build their text through the bound. A chain that feeds each cell
/// the one above stops at `#VALUE!` instead of doubling past the heap.
#[test]
fn replace_and_an_instance_substitute_hold_the_text_bound() {
    let long = || {
        let mut cache = HashMap::default();
        cache.insert(cell(0, 0), CellValue::Text("y".repeat(20_000)));
        cache
    };
    assert_eq!(eval_with_cells("REPLACE(A1,1,0,A1)", 1, long()), "#VALUE!");
    assert_eq!(
        eval_with_cells(r#"SUBSTITUTE(A1,"y",A1,1)"#, 1, long()),
        "#VALUE!"
    );
    assert_eq!(
        eval_with_cells("REPLACE(A1,2,1,\"z\")", 1, long()).len(),
        20_000,
        "a replacement that does not grow the text is never refused"
    );
    // Two counts a peer chooses add without overflow. The grammar has no
    // exponent, so the count of 1E300 is written out in digits.
    let huge = format!("1{}", "0".repeat(300));
    assert_eq!(
        eval_formula(&format!(r#"REPLACE("abc",2,{huge},"z")"#)).to_display(),
        "az"
    );
    assert_eq!(
        eval_formula(r#"SUBSTITUTE("a-b-c","-","+",2)"#).to_display(),
        "a-b+c"
    );
    assert_eq!(
        eval_formula(r#"SUBSTITUTE("a-b","-","+",5)"#).to_display(),
        "a-b"
    );
}

/// A chain of `rows` cells down column A. The first holds 1. Each other
/// one is a `SUM` over a range of the one cell above it. A range
/// edge is no edge of the cell graph, so nothing orders the chain.
fn range_chain(
    rows: u32,
) -> (
    HashMap<Pos<EngineSheet>, SheetIndex>,
    BytecodeCache,
    HashMap<CellId, CellValue>,
) {
    let indices = indices_with(rows as usize, 1);
    let mut bcc = BytecodeCache::new();
    for row in 1..rows {
        let src = format!("SUM(A{row}:A{row})");
        bcc.insert(
            cell(row, 0),
            compile(&parse_formula(&src).unwrap(), &indices),
        );
    }
    let mut cache = HashMap::default();
    cache.insert(cell(0, 0), CellValue::Number(1.0));
    (indices, bcc, cache)
}

/// Ten thousand cells, each a `SUM` over the cell before it, evaluate on a
/// call stack of 1 MiB. The recursion took one evaluation per cell and
/// overflowed the stack of the Logic thread (`TRAME-314`, audit `P34`).
#[test]
fn a_chain_of_ranges_ten_thousand_deep_evaluates_on_a_small_stack() {
    let worker = std::thread::Builder::new()
        .stack_size(1024 * 1024)
        .spawn(|| {
            let (indices, bcc, cache) = range_chain(10_000);
            let mut ctx =
                EvalContext::new(&bcc, &cache, &indices, Instant::<SheetDateTime>::new(0.0));
            ctx.eval_cell(cell(9_999, 0)).to_display()
        })
        .expect("a thread");
    assert_eq!(worker.join().expect("no overflow"), "1");
}

/// `TRAME-341`, audit `W437`: formulas that each read every cell below them
/// settle with a stack of frames linear in the cells. No cell takes a frame
/// per reader. Each cell reads the minimum of the cells under it.
#[test]
fn formulas_that_read_every_cell_below_settle_on_a_linear_stack() {
    let rows: u32 = 2_000;
    let indices = indices_with(rows as usize, 1);
    let mut bcc = BytecodeCache::new();
    for row in 0..rows - 1 {
        let src = format!("MIN(A{}:A{rows})", row + 2);
        bcc.insert(
            cell(row, 0),
            compile(&parse_formula(&src).unwrap(), &indices),
        );
    }
    let mut cache = HashMap::default();
    cache.insert(cell(rows - 1, 0), CellValue::Number(1.0));
    let mut ctx = EvalContext::new(&bcc, &cache, &indices, Instant::<SheetDateTime>::new(0.0));
    assert_eq!(ctx.eval_cell(cell(0, 0)).to_display(), "1");
    let peak = usize::try_from(ctx.peak_frames.get()).expect("fits");
    assert!(
        peak <= 2 * rows as usize + 2,
        "the settle held {peak} frames for {rows} cells"
    );
}

/// A loop past the settle depth still shows `#CIRCULAR!` on each of its
/// cells, from whichever cell the pass enters (`TRAME-281`, `TRAME-314`).
#[test]
fn a_deep_loop_through_ranges_shows_circular_on_each_cell() {
    let (indices, mut bcc, cache) = range_chain(200);
    // The first cell now reads the last one, which closes the loop.
    bcc.insert(
        cell(0, 0),
        compile(&parse_formula("SUM(A200:A200)").unwrap(), &indices),
    );
    for entry in [0, 199, 100] {
        let mut ctx = EvalContext::new(&bcc, &cache, &indices, Instant::<SheetDateTime>::new(0.0));
        ctx.eval_cell(cell(entry, 0));
        for row in 0..200 {
            assert_eq!(
                ctx.eval_cell(cell(row, 0)).to_display(),
                "#CIRCULAR!",
                "row {row}, entered at {entry}"
            );
        }
    }
}
