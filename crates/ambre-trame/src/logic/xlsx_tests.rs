// ambre-trame/src/logic/xlsx_tests.rs
// The Excel import and export through the Office converter, linked in place
// as the Logic thread's host build links it (`trame-import-export`). Each
// oracle compares data -- a number, a formula text, a flag -- never the
// text a cell shows.

use super::xlsx::XLSX_SLICE;
use super::xlsx_cells::{ImportedCellKind, VERBATIM_MARKER, classify};
use super::*;
use crate::message::{TrameConstruct, TrameExport, TrameImport, TrameReport, WorkbookImport};
use ambre_bus::interop::{Direction, FileFormat, InteropAnswer, InteropRequest, Outcome};
use ambre_core::index::Pos;
use ambre_xlsx::cellref::{CellRange, CellRef};
use ambre_xlsx::formula::Formula;
use ambre_xlsx::model as xl;
use ambre_xlsx::report::{Outcome as XlOutcome, Report as XlReport, XlsxConstruct};
use ambre_xlsx::rules::{CompareOp, Comparison, DataValidation, ErrorStyle, ValidationRule};
use proptest::prelude::*;

/// The Office converter, linked in place.
fn office() -> ambre_convert::Converter {
    ambre_convert::Converter::load(
        ambre_core::ConverterFamily::Office,
        &ambre_core::Payload::new(Vec::new()),
    )
    .expect("the host links the engine")
}

fn cell_ref(text: &str) -> CellRef {
    CellRef::parse(text).expect("a cell reference")
}

/// A sheet named `name` holding `cells`.
fn sheet(name: &str, cells: Vec<(&str, xl::Content)>) -> xl::Sheet {
    let mut sheet = xl::Sheet::named(ambre_core::Validated::parse(name.to_owned()).unwrap());
    sheet.cells = cells
        .into_iter()
        .map(|(at, content)| xl::Cell {
            at: cell_ref(at),
            content,
            style: xl::StyleId::DEFAULT,
        })
        .collect();
    sheet
}

fn num(n: f64) -> xl::Content {
    xl::Content::Value(xl::Value::Number(n))
}

fn text(t: &str) -> xl::Content {
    xl::Content::Value(xl::Value::Text(t.to_owned()))
}

/// A formula as a worksheet part stores it, with its cached value.
fn excel(formula: &str, cached: xl::Value) -> xl::Content {
    xl::Content::Formula {
        formula: Formula::from_excel(formula, None, &mut XlReport::default()).unwrap(),
        cached,
    }
}

fn workbook(sheets: Vec<xl::Sheet>) -> xl::Workbook {
    xl::Workbook {
        sheets,
        styles: vec![xl::CellStyle::default()],
        media: ambre_xlsx::picture::Media::new(),
    }
}

fn file(workbook: &xl::Workbook) -> ambre_core::Payload<ambre_client_core::FileBytes> {
    ambre_xlsx::write(workbook)
        .expect("the workbook writes")
        .bytes
}

/// Import `data` whole: the first slice in the command, the rest by resume.
pub(super) fn import(
    state: &mut TrameState,
    data: ambre_core::Payload<ambre_client_core::FileBytes>,
) -> TrameReport {
    let mut out = state.convert_in_place(
        TrameCommand::Interop(InteropRequest::Import(TrameImport::Xlsx(WorkbookImport {
            data,
        }))),
        &office(),
    );
    let mut report = report_of(&out);
    // A pivot table goes on after the report, a slice at a time.
    while state.has_pending_work() {
        out = state.resume();
        report = report.or(report_of(&out));
    }
    report.expect("an import ends on its report")
}

fn report_of(out: &TrameOutcome) -> Option<TrameReport> {
    out.display.iter().find_map(|e| match e {
        TrameEvent::Interop(InteropAnswer::ImportCompleted { report })
        | TrameEvent::Interop(InteropAnswer::ExportReady { report, .. }) => Some(report.clone()),
        _ => None,
    })
}

/// Export the workbook and read the file back through the codec.
fn export(state: &mut TrameState) -> (xl::Workbook, TrameOutcome) {
    let out = state.convert_in_place(
        TrameCommand::Interop(InteropRequest::Export(TrameExport::Xlsx)),
        &office(),
    );
    let bytes = out
        .display
        .iter()
        .find_map(|e| match e {
            TrameEvent::Interop(InteropAnswer::ExportReady { file, .. }) => Some(file.data.clone()),
            _ => None,
        })
        .expect("an export answers its file");
    let read = ambre_xlsx::read(&ambre_core::Payload::new(bytes.as_bytes().to_vec()))
        .expect("the export reads back");
    (read.workbook, out)
}

/// The content the exported `sheet` holds at `at`.
pub(super) fn content_at<'a>(workbook: &'a xl::Workbook, sheet: &str, at: &str) -> &'a xl::Content {
    let at = cell_ref(at);
    &workbook
        .sheets
        .iter()
        .find(|s| s.name.as_str() == sheet)
        .expect("the sheet leaves")
        .cells
        .iter()
        .find(|c| c.at == at)
        .expect("the cell leaves")
        .content
}

fn excel_text(content: &xl::Content) -> &str {
    match content {
        xl::Content::Formula { formula, .. } => formula.excel(),
        other => panic!("a formula leaves, not {other:?}"),
    }
}

/// The raw text the active sheet stores at `at`.
fn stored(state: &TrameState, at: &str) -> String {
    let at = cell_ref(at);
    state
        .cell_raw(CellPos::new(Pos::new(at.row.get()), Pos::new(at.col.get())))
        .as_str()
        .to_owned()
}

fn set(state: &mut TrameState, row: u32, col: u32, text: &str) {
    state.enter_text(Pos::<Row>::new(row), Pos::<Col>::new(col), text.to_owned());
}

fn select(state: &mut TrameState, row: u32, col: u32) {
    state.handle_command(TrameCommand::SetActiveCell {
        row: Pos::<Row>::new(row),
        col: Pos::<Col>::new(col),
        corner_row: Pos::<Row>::new(row),
        corner_col: Pos::<Col>::new(col),
        extra: vec![],
        kind: crate::SelectionKind::Cells,
    });
}

/// `TRAME-IO-010`: a formula Trame runs lands parsed, one it cannot run
/// lands verbatim behind the marker, and a value lands as a literal. Each
/// cell is in exactly one state.
#[test]
fn an_imported_formula_lands_in_exactly_one_of_three_states() {
    let mut state = TrameState::new();
    import(
        &mut state,
        file(&workbook(vec![sheet(
            "Data",
            vec![
                ("A1", num(2.0)),
                ("A2", excel("SUM(A1,3)", xl::Value::Number(5.0))),
                ("A3", excel("FOOBAR(A1)", xl::Value::Number(7.0))),
                ("A4", excel("{1,2}", xl::Value::Number(1.0))),
                ("A5", text("plain")),
            ],
        )])),
    );
    assert_eq!(stored(&state, "A1"), "2");
    let a2 = CellPos::new(Pos::new(1), Pos::new(0));
    assert_eq!(state.cell_source(a2).as_str(), "=SUM(A1,3)");
    assert_eq!(
        stored(&state, "A3"),
        format!("{VERBATIM_MARKER}=FOOBAR(A1)")
    );
    assert_eq!(stored(&state, "A4"), format!("{VERBATIM_MARKER}={{1,2}}"));
    assert_eq!(stored(&state, "A5"), "plain");
    // The parsed formula runs: its value is the engine's, not the file's.
    let a2 = state.active_cell_id(a2);
    assert!(matches!(state.engine.evaluated_value(a2), Some(CellValue::Number(n)) if n == 5.0));
}

proptest! {
    /// `TRAME-IO-010`, over any formula text: the sort answers one state,
    /// a parsed one parses, and a verbatim one keeps the Excel text whole.
    #[test]
    fn the_sort_answers_one_state_and_keeps_the_text(body in "[A-Z]{1,6}\\((A1|1|\"x\"|B2:C3)?\\)") {
        let content = ambre_xlsx::book::BookContent::Formula {
            trame: ambre_core::Validated::parse(format!("={body}")).ok(),
            excel: ambre_core::Validated::parse(body.clone()).ok(),
            cached: xl::Value::Empty,
        };
        let runs = |t: &ambre_core::Validated<ambre_xlsx::formula::AmbreFormula>| {
            let ast = parse_formula(t.as_str().strip_prefix('=')?).ok()?;
            super::xlsx_cells::calls_builtins(&ast).then(|| crate::logic::formula::text::CellText::new(t.as_str().to_owned()))
        };
        match classify(&content, &runs) {
            Some(ImportedCellKind::Formula(source)) => {
                prop_assert!(parse_formula(source.as_str().trim_start_matches('=')).is_ok());
            }
            Some(ImportedCellKind::UnsupportedFormula(kept)) => prop_assert_eq!(kept.as_str(), body),
            other => prop_assert!(false, "a formula sorted as {:?}", other),
        }
    }
}

/// `TRAME-IO-011`: a formula Trame cannot run leaves byte for byte, never as
/// the value it last computed.
#[test]
fn an_unsupported_formula_reexports_byte_for_byte() {
    let mut state = TrameState::new();
    let kept = [
        "_xlfn.LAMBDA(x,x+1)(A2)",
        "SUM(Sheet1:Sheet3!A1)",
        "FOOBAR(A1)+1",
    ];
    let cells = kept
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let at = format!("B{}", i + 1);
            (at, excel(f, xl::Value::Number(9.0)))
        })
        .collect::<Vec<_>>();
    let cells = cells.iter().map(|(a, c)| (a.as_str(), c.clone())).collect();
    import(&mut state, file(&workbook(vec![sheet("Data", cells)])));
    let (back, _) = export(&mut state);
    for (i, f) in kept.iter().enumerate() {
        assert_eq!(
            excel_text(content_at(&back, "Data", &format!("B{}", i + 1))),
            *f
        );
    }
}

/// `TRAME-IO-012`: every construct the codec drops or approximates reaches
/// the import's report under its own name, typed, never in silence.
#[test]
fn every_ignored_excel_feature_is_named_in_the_report() {
    for bytes in [
        include_bytes!("../../../ambre-xlsx/tests/fixtures/calamine/table-multiple.xlsx")
            .as_slice(),
        include_bytes!("../../../ambre-xlsx/tests/fixtures/calamine/pivots.xlsx").as_slice(),
        include_bytes!("../../../ambre-xlsx/tests/fixtures/calamine/date_1904.xlsx").as_slice(),
    ] {
        let codec = ambre_xlsx::read(&ambre_core::Payload::new(bytes.to_vec()))
            .expect("the fixture reads")
            .report;
        let lossy: Vec<_> = codec
            .entries()
            .iter()
            .filter(|e| e.outcome != XlOutcome::Carried)
            .filter(|e| e.construct != XlsxConstruct::ForeignFormula)
            .collect();
        assert!(!lossy.is_empty(), "the fixture loses something");
        let mut state = TrameState::new();
        let report = import(&mut state, ambre_core::Payload::new(bytes.to_vec()));
        for entry in lossy {
            let outcome = match entry.outcome {
                XlOutcome::Approximated => Outcome::Approximated,
                _ => Outcome::Dropped,
            };
            assert!(
                report
                    .count(TrameConstruct::Excel(entry.construct), outcome)
                    .get()
                    >= entry.count.get(),
                "{:?} is missing from the report",
                entry.construct
            );
        }
    }
}

/// A workbook of `rows` numbers in column A.
fn large(rows: usize) -> xl::Workbook {
    let cells: Vec<(String, xl::Content)> = (0..rows)
        .map(|i| (format!("A{}", i + 1), num(i as f64)))
        .collect();
    workbook(vec![sheet(
        "Big",
        cells.iter().map(|(a, c)| (a.as_str(), c.clone())).collect(),
    )])
}

fn progress_of(out: &TrameOutcome) -> Option<(u32, u32)> {
    out.display.iter().find_map(|e| match e {
        TrameEvent::Interop(InteropAnswer::Progress(p)) => Some((p.done().get(), p.total().get())),
        _ => None,
    })
}

/// `TRAME-IO-013` and `INTEROP-013`: a large import writes one slice in the
/// command and one per resume. Each slice short of the end reports further
/// on against one total, and each is a delta of its own. A scroll between
/// two slices is served without landing the import.
#[test]
fn a_large_import_lands_one_slice_at_a_time() {
    let rows = 3 * XLSX_SLICE.get() as usize + 10;
    let mut state = TrameState::new();
    let first = state.convert_in_place(
        TrameCommand::Interop(InteropRequest::Import(TrameImport::Xlsx(WorkbookImport {
            data: file(&large(rows)),
        }))),
        &office(),
    );
    assert!(first.update.is_some(), "the first slice is broadcast");
    let (mut reached, total) = progress_of(&first).expect("the first slice reports");
    assert_eq!(total as usize, rows);
    assert!(state.has_pending_work());
    // A scroll is served at once and leaves the import running.
    read_cell_value(&mut state, 0);
    assert!(state.has_pending_work(), "a scroll waits for no import");
    let mut last = None;
    while state.has_pending_work() {
        let out = state.resume();
        assert!(out.update.is_some(), "every slice is broadcast");
        match progress_of(&out) {
            Some((done, t)) => {
                assert_eq!(t, total);
                assert!(done > reached, "a slice reports further on");
                assert!(done - reached <= XLSX_SLICE.get());
                reached = done;
            }
            None => last = Some(out),
        }
    }
    assert!(report_of(&last.expect("a last slice")).is_some());
    assert_eq!(stored(&state, &format!("A{rows}")), (rows - 1).to_string());
}

fn read_cell_value(state: &mut TrameState, row: u32) {
    state.handle_command(TrameCommand::ScrollViewport {
        version: ambre_core::Seq::nth(1),
        row_start: Pos::<Row>::new(row),
        row_end: Pos::<Row>::new(row + 20),
        col_start: Pos::<Col>::new(0),
        col_end: Pos::<Col>::new(5),
    });
}

/// `TRAME-IO-013`: an edit during an import lands the import whole first,
/// and one undo then removes the import whole, every slice of it.
#[test]
fn an_edit_lands_the_import_first_and_undo_removes_it_whole() {
    let rows = 2 * XLSX_SLICE.get() as usize + 5;
    let mut state = TrameState::new();
    let before = state.sheet_order_ids();
    state.convert_in_place(
        TrameCommand::Interop(InteropRequest::Import(TrameImport::Xlsx(WorkbookImport {
            data: file(&large(rows)),
        }))),
        &office(),
    );
    assert!(state.has_pending_work());
    state.handle_command(TrameCommand::Undo);
    assert!(!state.has_pending_work(), "an edit lands the import first");
    assert_eq!(state.sheet_order_ids(), before, "one undo removes it whole");
}

/// `TRAME-IO-015`: a hidden sheet lands hidden: its cells are there, the
/// strip shows no tab for it, and the export writes it hidden again.
#[test]
fn a_hidden_sheet_imports_hidden_and_leaves_hidden() {
    let mut hidden = sheet("Secret", vec![("A1", num(42.0))]);
    hidden.visibility = xl::Visibility::Hidden;
    let mut state = TrameState::new();
    import(
        &mut state,
        file(&workbook(vec![
            sheet(
                "Shown",
                vec![("A1", excel("Secret!A1*2", xl::Value::Empty))],
            ),
            hidden,
        ])),
    );
    let TrameEvent::SheetList { sheets, .. } = state.sheet_list_event() else {
        panic!("a sheet list");
    };
    assert!(sheets.iter().all(|t| t.name.as_str() != "Secret"));
    assert_eq!(state.hidden_sheet_ids().len(), 1);
    let a1 = state.active_cell_id(CellPos::new(Pos::new(0), Pos::new(0)));
    assert!(matches!(state.engine.evaluated_value(a1), Some(CellValue::Number(n)) if n == 84.0));
    let (back, _) = export(&mut state);
    let secret = back
        .sheets
        .iter()
        .find(|s| s.name.as_str() == "Secret")
        .expect("the hidden sheet leaves");
    assert_eq!(secret.visibility, xl::Visibility::Hidden);
}

/// `TRAME-IO-088`, `TRAME-IO-089`: a frozen pane lands with its sheet, the
/// grid answers it, and the export writes it again. A sheet that freezes
/// nothing leaves no pane.
#[test]
fn a_frozen_pane_imports_frozen_and_leaves_frozen() {
    let mut frozen = sheet("Frozen", vec![("A1", text("header")), ("C9", num(1.0))]);
    frozen.frozen = xl::FrozenPane {
        rows: ambre_core::index::Len::new(2),
        cols: ambre_core::index::Len::new(1),
    };
    let plain = sheet("Plain", vec![("A1", num(1.0))]);
    let mut state = TrameState::new();
    import(&mut state, file(&workbook(vec![frozen, plain])));
    let pane = state.frozen_pane(&state.active_sheet.clone());
    assert_eq!(
        (pane.rows.get(), pane.cols.get()),
        (2, 1),
        "the first sheet of the file is shown, frozen"
    );
    let (back, _) = export(&mut state);
    let pane_of = |name: &str| {
        back.sheets
            .iter()
            .find(|s| s.name.as_str() == name)
            .map(|s| (s.frozen.rows.get(), s.frozen.cols.get()))
            .expect("the sheet leaves")
    };
    assert_eq!(pane_of("Frozen"), (2, 1));
    assert_eq!(pane_of("Plain"), (0, 0));
}

/// `TRAME-IO-016`: a merge survives an import and an export.
#[test]
fn merges_survive_an_import_and_an_export() {
    let mut data = sheet("Data", vec![("B2", text("merged")), ("E5", num(1.0))]);
    let merge = CellRange::parse("B2:D3").unwrap();
    data.merges = vec![merge];
    let mut state = TrameState::new();
    import(&mut state, file(&workbook(vec![data])));
    assert_eq!(
        state
            .resolved_merges(&state.active_sheet.clone(), &state.index)
            .len(),
        1
    );
    let (back, _) = export(&mut state);
    assert_eq!(back.sheets.last().unwrap().merges, vec![merge]);
}

/// A validation of `ranges` as Excel states it.
fn rule(ranges: &str, rule: ValidationRule, on_invalid: ErrorStyle) -> DataValidation {
    DataValidation {
        ranges: ranges
            .split(' ')
            .map(|r| CellRange::parse(r).unwrap())
            .collect(),
        rule,
        on_invalid,
        message: String::new(),
    }
}

fn compare(op: CompareOp, first: f64, second: f64) -> Comparison {
    Comparison { op, first, second }
}

/// `TRAME-IO-117`, `TRAME-IO-118`: a data validation survives an import
/// and an export. A whole column is clipped to the grid. A rule whose
/// operands cross is dropped and reported. An imported `Stop` rule gates
/// the next local write.
#[test]
fn data_validations_survive_an_import_and_an_export() {
    let list = rule(
        "B2:B10",
        ValidationRule::List(vec!["a".into(), "b".into()]),
        ErrorStyle::Stop,
    );
    let positive = rule(
        "C1:C1048576",
        ValidationRule::Decimal(compare(CompareOp::Greater, 0.0, 0.0)),
        ErrorStyle::Warning,
    );
    let short = rule(
        "D2:D5 F2:F5",
        ValidationRule::TextLength(compare(CompareOp::LessOrEqual, 3.0, 3.0)),
        ErrorStyle::Information,
    );
    let crossed = rule(
        "E2",
        ValidationRule::Whole(compare(CompareOp::Between, 5.0, 1.0)),
        ErrorStyle::Stop,
    );
    let mut data = sheet("Data", vec![("A1", num(1.0))]);
    data.validations = vec![list.clone(), positive, short.clone(), crossed];
    let mut state = TrameState::new();
    let report = import(&mut state, file(&workbook(vec![data])));
    assert_eq!(
        report
            .count(
                TrameConstruct::Excel(XlsxConstruct::DataValidation),
                Outcome::Dropped
            )
            .get(),
        1
    );
    assert_eq!(state.validations().len(), 4);
    set(&mut state, 2, 1, "c");
    assert_eq!(stored(&state, "B3"), "");
    set(&mut state, 2, 1, "B");
    assert_eq!(stored(&state, "B3"), "B");
    let (back, _) = export(&mut state);
    let mut rules = back.sheets.last().unwrap().validations.clone();
    rules.sort_by_key(|r| (r.ranges[0].first().col.get(), r.ranges[0].first().row.get()));
    let clipped = rule(
        &format!("C1:C{}", crate::TOTAL_ROWS.get()),
        ValidationRule::Decimal(compare(CompareOp::Greater, 0.0, 0.0)),
        ErrorStyle::Warning,
    );
    let split = |at: &str| DataValidation {
        ranges: vec![CellRange::parse(at).unwrap()],
        ..short.clone()
    };
    assert_eq!(rules, vec![list, clipped, split("D2:D5"), split("F2:F5")]);
}

/// `TRAME-IO-125`, `TRAME-IO-126`: a date rule and a list from a range
/// survive an import and an export. The list reads its values on another
/// sheet, and leaves anchored. An unanchored source over several cells is
/// reported approximated.
#[test]
fn date_and_list_range_validations_survive_an_import_and_an_export() {
    let january = rule(
        "A2:A5",
        ValidationRule::Date(compare(CompareOp::Between, 46_023.0, 46_053.0)),
        ErrorStyle::Stop,
    );
    let anchored = rule(
        "B2:B5",
        ValidationRule::ListRef("Lists!$A$1:$A$3".to_owned()),
        ErrorStyle::Stop,
    );
    let moving = rule(
        "C2:C5",
        ValidationRule::ListRef("Lists!A1:A3".to_owned()),
        ErrorStyle::Warning,
    );
    let mut data = sheet("Data", vec![("A1", num(1.0))]);
    data.validations = vec![january.clone(), anchored.clone(), moving.clone()];
    let lists = sheet(
        "Lists",
        vec![("A1", text("x")), ("A2", text("y")), ("A3", text("z"))],
    );
    let mut state = TrameState::new();
    let report = import(&mut state, file(&workbook(vec![data, lists])));
    let count = |outcome| {
        report
            .count(
                TrameConstruct::Excel(XlsxConstruct::DataValidation),
                outcome,
            )
            .get()
    };
    assert_eq!(count(Outcome::Dropped), 0);
    assert_eq!(count(Outcome::Approximated), 1, "the unanchored source");
    assert_eq!(state.validations().len(), 3);
    set(&mut state, 2, 1, "q");
    assert_eq!(stored(&state, "B3"), "", "a value the list lacks");
    set(&mut state, 2, 1, "Y");
    assert_eq!(stored(&state, "B3"), "Y");
    set(&mut state, 2, 0, "46060");
    assert_eq!(stored(&state, "A3"), "", "a day past the range");

    let (back, _) = export(&mut state);
    let data = back
        .sheets
        .iter()
        .find(|s| s.name.as_str() == "Data")
        .expect("the data sheet");
    let mut rules = data.validations.clone();
    rules.sort_by_key(|r| r.ranges[0].first().col.get());
    let quoted = |r: DataValidation| DataValidation {
        rule: ValidationRule::ListRef("'Lists'!$A$1:$A$3".to_owned()),
        ..r
    };
    assert_eq!(rules, vec![january, quoted(anchored), quoted(moving)]);
}

/// `TRAME-IO-119`: an exclusive range closed on both sides leaves as
/// Excel's `between`, and the report names it approximated once.
#[test]
fn an_exclusive_closed_range_is_reported_approximated() {
    let mut state = TrameState::new();
    let limits = crate::message::NumberBounds::new(
        ambre_core::Bounded::new(1.0).unwrap(),
        ambre_core::Bounded::new(5.0).unwrap(),
    )
    .unwrap();
    state.validate(
        CellRect::spanning(
            CellPos::new(Pos::new(0), Pos::new(0)),
            CellPos::new(Pos::new(4), Pos::new(0)),
        ),
        crate::message::ValidationKind::NumberRange {
            limits,
            bounds: crate::message::RangeBounds::Exclusive,
        },
        crate::message::ValidationOnInvalid::Reject,
        String::new(),
    );
    set(&mut state, 0, 1, "x");
    let (back, out) = export(&mut state);
    let report = report_of(&out).expect("an export reports");
    let construct = TrameConstruct::Excel(XlsxConstruct::DataValidation);
    assert_eq!(report.count(construct, Outcome::Approximated).get(), 1);
    assert_eq!(report.count(construct, Outcome::Carried).get(), 1);
    assert_eq!(
        back.sheets.last().unwrap().validations[0].rule,
        ValidationRule::Decimal(compare(CompareOp::Between, 1.0, 5.0))
    );
}

/// `TRAME-IO-017`: a reference leaves at its position today. A row inserted
/// above the cell it reads moves it, and the export follows.
#[test]
fn a_reference_leaves_at_its_current_position() {
    let mut state = TrameState::new();
    set(&mut state, 0, 0, "5");
    set(&mut state, 0, 1, "=A1*2");
    select(&mut state, 0, 0);
    state.handle_command(TrameCommand::InsertRowAbove);
    let (back, _) = export(&mut state);
    assert_eq!(excel_text(content_at(&back, "Sheet1", "B2")), "A2*2");
}

/// `TRAME-IO-018`: a reference to a deleted line, or to a deleted sheet,
/// leaves as `#REF!`, the error Excel reads, never as an empty cell.
#[test]
fn a_broken_reference_leaves_as_the_error_excel_reads() {
    let mut state = TrameState::new();
    state.handle_command(TrameCommand::CreateSheet {
        name: crate::logic::test_support::sheet("Gone"),
    });
    let gone = state
        .sheet_order_ids()
        .into_iter()
        .find(|id| *id != super::default_sheet())
        .unwrap();
    state.handle_command(TrameCommand::ActivateSheet {
        sheet_id: super::default_sheet(),
    });
    set(&mut state, 0, 0, "1");
    set(&mut state, 1, 1, "=A1+1");
    set(&mut state, 2, 1, "=Gone!A1+1");
    select(&mut state, 0, 0);
    state.handle_command(TrameCommand::DeleteSelectedRows);
    state.handle_command(TrameCommand::DeleteSheet { sheet_id: gone });
    let (back, _) = export(&mut state);
    assert_eq!(excel_text(content_at(&back, "Sheet1", "B1")), "#REF!+1");
    assert_eq!(excel_text(content_at(&back, "Sheet1", "B2")), "#REF!+1");
}

/// `TRAME-IO-048`: a cross-sheet reference leaves with the sheet's display
/// name of today, after a rename.
#[test]
fn a_cross_sheet_reference_carries_the_display_name() {
    let mut state = TrameState::new();
    state.handle_command(TrameCommand::CreateSheet {
        name: crate::logic::test_support::sheet("Other"),
    });
    let other = state
        .sheet_order_ids()
        .into_iter()
        .find(|id| *id != super::default_sheet())
        .unwrap();
    state.handle_command(TrameCommand::ActivateSheet {
        sheet_id: super::default_sheet(),
    });
    set(&mut state, 0, 0, "=Other!A1+1");
    state.handle_command(TrameCommand::RenameSheet {
        sheet_id: other,
        name: crate::logic::test_support::sheet("Q3 Sales"),
    });
    let (back, _) = export(&mut state);
    assert_eq!(
        excel_text(content_at(&back, "Sheet1", "A1")),
        "'Q3 Sales'!A1+1"
    );
}

/// `TRAME-IO-047`: an export writes nothing into the document: no
/// operation, no delta.
#[test]
fn an_export_leaves_the_document_as_it_was() {
    let mut state = TrameState::new();
    set(&mut state, 0, 0, "1");
    set(&mut state, 0, 1, "=A1+1");
    let before = state.doc.oplog_vv();
    let (_, out) = export(&mut state);
    assert!(out.update.is_none());
    assert_eq!(state.doc.oplog_vv(), before);
}

/// The values of every cell of every sheet: the oracle of a round trip.
fn values(workbook: &xl::Workbook) -> Vec<(String, String, xl::Value)> {
    let mut out: Vec<_> = workbook
        .sheets
        .iter()
        .flat_map(|s| {
            s.cells.iter().map(|c| {
                let value = match &c.content {
                    xl::Content::Value(v) => v.clone(),
                    xl::Content::Formula { formula, .. } => {
                        xl::Value::Text(format!("={}", formula.excel()))
                    }
                    xl::Content::TrameFormula { formula, .. } => {
                        xl::Value::Text(formula.as_str().to_owned())
                    }
                };
                (s.name.as_str().to_owned(), c.at.to_string(), value)
            })
        })
        .filter(|(_, _, v)| *v != xl::Value::Empty)
        .collect();
    out.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
    out
}

fn value_content() -> impl Strategy<Value = xl::Content> {
    prop_oneof![
        (-1.0e9f64..1.0e9).prop_map(num),
        "[a-z ]{1,8}".prop_map(|t| text(&t)),
        any::<bool>().prop_map(|b| xl::Content::Value(xl::Value::Boolean(b))),
        Just(excel("SUM(A1:A3)", xl::Value::Empty)),
        Just(excel("Two!A1&\"x\"", xl::Value::Empty)),
        Just(excel("FOOBAR(B1)", xl::Value::Number(3.0))),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]

    /// `TRAME-IO-019`: an import, an export and a second import yield the
    /// same values: each number, each text, each formula.
    #[test]
    fn an_import_export_reimport_yields_the_same_values(
        one in proptest::collection::vec(value_content(), 1..12),
        two in proptest::collection::vec(value_content(), 1..6),
    ) {
        let place = |cells: Vec<xl::Content>| -> Vec<(String, xl::Content)> {
            cells
                .into_iter()
                .enumerate()
                .map(|(i, c)| (format!("{}{}", ["A", "B", "C"][i % 3], i / 3 + 1), c))
                .collect()
        };
        let (one, two) = (place(one), place(two));
        let source = workbook(vec![
            sheet("One", one.iter().map(|(a, c)| (a.as_str(), c.clone())).collect()),
            sheet("Two", two.iter().map(|(a, c)| (a.as_str(), c.clone())).collect()),
        ]);
        let mut first = TrameState::new();
        import(&mut first, file(&source));
        let (exported, _) = export(&mut first);
        let mut second = TrameState::new();
        import(&mut second, ambre_xlsx::write(&exported).unwrap().bytes);
        let (again, _) = export(&mut second);
        let drop_default = |w: &xl::Workbook| {
            values(w).into_iter().filter(|(s, _, _)| s != "Sheet1").collect::<Vec<_>>()
        };
        prop_assert_eq!(drop_default(&again), drop_default(&exported));
        let imported: Vec<_> = drop_default(&exported)
            .into_iter()
            .filter(|(_, _, v)| !matches!(v, xl::Value::Text(t) if t.starts_with('=')))
            .collect();
        let source_values: Vec<_> = values(&source)
            .into_iter()
            .filter(|(_, _, v)| !matches!(v, xl::Value::Text(t) if t.starts_with('=')))
            .map(|(s, a, v)| (s, a, match v {
                xl::Value::Boolean(b) => xl::Value::Text(if b { "TRUE" } else { "FALSE" }.to_owned()),
                other => other,
            }))
            .collect();
        let imported: Vec<_> = imported
            .into_iter()
            .map(|(s, a, v)| (s, a, match v {
                xl::Value::Boolean(b) => xl::Value::Text(if b { "TRUE" } else { "FALSE" }.to_owned()),
                other => other,
            }))
            .collect();
        prop_assert_eq!(imported, source_values);
    }
}

/// The bytes the module writes for a style are the bytes Trame stores. The
/// twin of `ambre-xlsx` holds the layout of the style record, field for
/// field. A style crossing an import lands as the user set it.
#[test]
fn the_style_twin_writes_the_bytes_trame_stores() {
    use super::styles::StyleRecord;
    use crate::message::{
        BorderLine, BorderPen, Borders, CellFormat, CellHAlign, CellStyle, CellVAlign,
    };
    let styles = [
        StyleRecord::default(),
        StyleRecord {
            bold: ambre_core::Weight::Bold,
            italic: ambre_core::Slant::Italic,
            style: CellStyle {
                underline: ambre_core::Underline::Underlined,
                h_align: CellHAlign::Right,
                v_align: CellVAlign::Top,
                fg: Some(ambre_core::Rgb::from_bits(0x12_34_56)),
                bg: Some(ambre_core::Rgb::from_bits(0xab_cd_ef)),
                size: Some(ambre_core::FontSize::from_whole_points(14)),
                format: CellFormat::Custom("0.00\"x\"".to_owned()),
                decimals: ambre_core::Bounded::new(3),
                grouping: Some(ambre_core::Grouping::Grouped),
                currency: ambre_core::Validated::parse("GBP").ok(),
                borders: Borders {
                    top: Some(BorderPen {
                        line: BorderLine::Double,
                        colour: Some(ambre_core::Rgb::from_bits(0xff_00_00)),
                    }),
                    left: Some(BorderPen {
                        line: BorderLine::Dotted,
                        colour: None,
                    }),
                    ..Borders::default()
                },
                ..CellStyle::default()
            },
        },
    ];
    for record in styles {
        let bytes = postcard::to_allocvec(&record).unwrap();
        let twin: ambre_xlsx::book::TrameStyle = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(postcard::to_allocvec(&twin).unwrap(), bytes);
    }
}

/// `TRAME-IO-103`, `TRAME-IO-104`: the `#,##0` family lands as a grouped family, and
/// leaves an xlsx and an OpenDocument file as the code it came from. A
/// plain `0.00` stays ungrouped both ways. A currency reads as no family
/// today, so its grouping is held by the code test of `ambre-xlsx`.
#[test]
fn the_grouped_family_round_trips_through_xlsx_and_ods() {
    use crate::message::{CellFormat, Grouping};
    use ambre_core::Bounded;
    let d = |n: u8| Bounded::<xl::Decimals>::new(n).unwrap();
    let formats = [
        xl::NumberFormat::Number(d(2), Grouping::Grouped),
        xl::NumberFormat::Percent(d(1), Grouping::Grouped),
        xl::NumberFormat::Number(d(2), Grouping::Ungrouped),
    ];
    let mut book = workbook(vec![sheet(
        "Grouped",
        vec![
            ("A1", num(1234.5)),
            ("A2", num(1234.5)),
            ("A3", num(1234.5)),
        ],
    )]);
    for (slot, format) in formats.iter().enumerate() {
        book.styles.push(xl::CellStyle {
            format: format.clone(),
            ..xl::CellStyle::default()
        });
        if let Some(cell) = book.sheets[0].cells.get_mut(slot) {
            cell.style = xl::StyleId::at(Pos::new(slot as u32 + 1));
        }
    }
    let mut state = TrameState::new();
    import(&mut state, file(&book));
    let style_at = |state: &TrameState, row: u32| {
        state
            .styles
            .get(&CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(0)))
            .cloned()
            .unwrap_or_default()
    };
    let first = style_at(&state, 0);
    assert_eq!(first.format, CellFormat::Number);
    assert_eq!(first.shown_grouping(), Some(Grouping::Grouped));
    assert_eq!(
        style_at(&state, 1).shown_grouping(),
        Some(Grouping::Grouped)
    );
    assert_eq!(
        style_at(&state, 2).shown_grouping(),
        Some(Grouping::Ungrouped)
    );
    for export in [TrameExport::Xlsx, TrameExport::Ods] {
        let (back, _) = export_as(&mut state, export);
        let sheet = back
            .sheets
            .iter()
            .find(|s| s.name.as_str() == "Grouped")
            .expect("the sheet leaves");
        let left: Vec<_> = ["A1", "A2", "A3"]
            .iter()
            .map(|at| {
                let cell = sheet
                    .cells
                    .iter()
                    .find(|c| c.at == cell_ref(at))
                    .expect("the cell leaves");
                let slot = usize::try_from(cell.style.slot().get()).unwrap();
                back.styles[slot].format.clone()
            })
            .collect();
        assert_eq!(left, formats);
    }
}

/// Import `data` whole as an OpenDocument spreadsheet.
pub(super) fn import_ods(
    state: &mut TrameState,
    data: ambre_core::Payload<ambre_client_core::FileBytes>,
) -> TrameReport {
    let mut out = state.convert_in_place(
        TrameCommand::Interop(InteropRequest::Import(TrameImport::Ods(WorkbookImport {
            data,
        }))),
        &office(),
    );
    let mut report = report_of(&out);
    // A pivot table goes on after the report, a slice at a time.
    while state.has_pending_work() {
        out = state.resume();
        report = report.or(report_of(&out));
    }
    report.expect("an import ends on its report")
}

/// Export the workbook as `as_ods` names, and read the file back through
/// the codec of its format.
pub(super) fn export_as(
    state: &mut TrameState,
    export: TrameExport,
) -> (xl::Workbook, TrameOutcome) {
    let ods = matches!(export, TrameExport::Ods);
    let out = state.convert_in_place(
        TrameCommand::Interop(InteropRequest::Export(export)),
        &office(),
    );
    let file = out
        .display
        .iter()
        .find_map(|e| match e {
            TrameEvent::Interop(InteropAnswer::ExportReady { file, .. }) => Some(file.clone()),
            _ => None,
        })
        .expect("an export answers its file");
    let bytes = ambre_core::Payload::new(file.data.as_bytes().to_vec());
    let read = if ods {
        assert_eq!(
            file.media_type.as_str(),
            "application/vnd.oasis.opendocument.spreadsheet"
        );
        assert!(file.filename.as_str().ends_with(".ods"));
        ambre_xlsx::read_ods(&bytes)
    } else {
        ambre_xlsx::read(&bytes)
    };
    (read.expect("the export reads back").workbook, out)
}

/// The formula at `at` of `Sheet1` leaves as `wanted`, in each format.
pub(super) fn formula_leaves_as(state: &mut TrameState, at: &str, wanted: &str) {
    for format in [TrameExport::Xlsx, TrameExport::Ods] {
        let (book, _) = export_as(state, format);
        assert_eq!(excel_text(content_at(&book, "Sheet1", at)), wanted);
    }
}

/// Trame's form of the whole document, in an order of its own. Each cell
/// comes with the bytes of its style, sorted by place, beside each sheet's
/// layout. A column width reads as zero. An xlsx file counts a width in
/// digits of its font, and an OpenDocument file in inches. So LibreOffice
/// writes one column at two widths a few pixels apart.
fn document(state: &TrameState) -> Vec<String> {
    let mut report = TrameReport::new(Direction::Export, FileFormat::Xlsx);
    let (book, _, _) = state.excel_workbook(&mut report);
    let mut out = Vec::new();
    for sheet in &book.sheets {
        let mut merges = sheet.merges.clone();
        merges.sort();
        let mut widths: Vec<_> = sheet
            .column_widths
            .iter()
            .map(|w| (w.first, w.last))
            .collect();
        widths.sort();
        let mut heights: Vec<_> = sheet
            .row_heights
            .iter()
            .map(|h| (h.row, h.height.get().to_bits()))
            .collect();
        heights.sort();
        out.push(format!(
            "{} {:?} merges {merges:?} widths {widths:?} heights {heights:?}",
            sheet.name, sheet.visibility
        ));
        let mut cells: Vec<String> = sheet
            .cells
            .iter()
            .map(|c| {
                let style = book
                    .styles
                    .get(c.style.slot().to_usize())
                    .map(|s| s.as_bytes().to_vec())
                    .unwrap_or_default();
                format!("{} {} {:?} {style:?}", sheet.name, c.at, c.content)
            })
            .collect();
        cells.sort();
        out.extend(cells);
    }
    out
}

/// The entries of a report, sorted: two readers meet the constructs of one
/// workbook in their own order.
fn entries(report: &TrameReport) -> Vec<String> {
    let mut out: Vec<String> = report
        .entries()
        .iter()
        .map(|e| format!("{:?} {:?} {}", e.construct, e.outcome, e.count.get()))
        .collect();
    out.sort();
    out
}

/// Each cell of `workbook` with its style resolved, and each sheet's
/// layout. A reader of the file sees these, in whatever order the file
/// lists its styles. A control character XML 1.0 cannot carry leaves an
/// OpenDocument text, which has no escape for it, so no text keeps one here.
fn resolved(workbook: &xl::Workbook) -> Vec<String> {
    let mut workbook = workbook.clone();
    for sheet in &mut workbook.sheets {
        for cell in &mut sheet.cells {
            if let xl::Content::Formula {
                cached: xl::Value::Text(t),
                ..
            }
            | xl::Content::Value(xl::Value::Text(t)) = &mut cell.content
            {
                t.retain(|c| !c.is_control() || matches!(c, '\t' | '\n' | '\r'));
            }
        }
    }
    let workbook = &workbook;
    workbook
        .sheets
        .iter()
        .flat_map(|s| {
            let layout = format!(
                "{} {:?} merges {:?} widths {:?} heights {:?}",
                s.name.as_str(),
                s.visibility,
                s.merges,
                s.column_widths,
                s.row_heights
            );
            std::iter::once(layout).chain(s.cells.iter().map(move |c| {
                format!(
                    "{} {} {:?} {:?}",
                    s.name.as_str(),
                    c.at,
                    c.content,
                    workbook.style(c.style)
                )
            }))
        })
        .collect()
}

/// `TRAME-IO-029`: an OpenDocument spreadsheet lands as the same document
/// as the same workbook from Excel, with the same report. LibreOffice wrote
/// both files from one source, `trame.fods`.
#[test]
fn an_ods_import_lands_the_same_document_as_the_same_workbook_from_excel() {
    let mut from_ods = TrameState::new();
    let ods_report = import_ods(
        &mut from_ods,
        ambre_core::Payload::new(
            include_bytes!("../../../ambre-xlsx/tests/fixtures/generated/trame.ods").to_vec(),
        ),
    );
    let mut from_xlsx = TrameState::new();
    let xlsx_report = import(
        &mut from_xlsx,
        ambre_core::Payload::new(
            include_bytes!("../../../ambre-xlsx/tests/fixtures/generated/trame.xlsx").to_vec(),
        ),
    );
    assert_eq!(document(&from_ods), document(&from_xlsx));
    assert_eq!(entries(&ods_report), entries(&xlsx_report));
    assert_eq!(ods_report.format(), FileFormat::Ods);
    assert!(document(&from_ods).len() > 2);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]

    /// `TRAME-IO-029`, over generated workbooks: the same workbook written
    /// as xlsx and as OpenDocument lands as one document and one report.
    #[test]
    fn an_ods_and_an_xlsx_of_one_workbook_land_as_one_document(
        one in proptest::collection::vec(value_content(), 1..12),
        two in proptest::collection::vec(value_content(), 1..6),
    ) {
        let place = |cells: Vec<xl::Content>| -> Vec<(String, xl::Content)> {
            cells
                .into_iter()
                .enumerate()
                .map(|(i, c)| (format!("{}{}", ["A", "B", "C"][i % 3], i / 3 + 1), c))
                .collect()
        };
        let (one, two) = (place(one), place(two));
        let mut source = workbook(vec![
            sheet("One", one.iter().map(|(a, c)| (a.as_str(), c.clone())).collect()),
            sheet("Two", two.iter().map(|(a, c)| (a.as_str(), c.clone())).collect()),
        ]);
        source.sheets[0].merges = vec![CellRange::parse("E1:F2").unwrap()];
        let mut from_ods = TrameState::new();
        let ods_report = import_ods(&mut from_ods, ambre_xlsx::write_ods(&source).unwrap().bytes);
        let mut from_xlsx = TrameState::new();
        let xlsx_report = import(&mut from_xlsx, file(&source));
        prop_assert_eq!(document(&from_ods), document(&from_xlsx));
        prop_assert_eq!(entries(&ods_report), entries(&xlsx_report));
    }

    /// `TRAME-IO-066`: the OpenDocument export carries the workbook the Excel
    /// export carries, and a second import of it gives the same file again.
    #[test]
    fn an_ods_export_carries_what_the_excel_export_carries(
        one in proptest::collection::vec(value_content(), 1..12),
        two in proptest::collection::vec(value_content(), 1..6),
    ) {
        let place = |cells: Vec<xl::Content>| -> Vec<(String, xl::Content)> {
            cells
                .into_iter()
                .enumerate()
                .map(|(i, c)| (format!("{}{}", ["A", "B", "C"][i % 3], i / 3 + 1), c))
                .collect()
        };
        let (one, two) = (place(one), place(two));
        let mut hidden = sheet("Two", two.iter().map(|(a, c)| (a.as_str(), c.clone())).collect());
        hidden.visibility = xl::Visibility::Hidden;
        let mut shown = sheet("One", one.iter().map(|(a, c)| (a.as_str(), c.clone())).collect());
        shown.merges = vec![CellRange::parse("E1:F2").unwrap()];
        shown.column_widths = vec![xl::ColumnWidth {
            first: Pos::new(1),
            last: Pos::new(1),
            width: ambre_core::Px::new(120.0),
        }];
        shown.row_heights = vec![xl::RowHeight {
            row: Pos::new(2),
            height: ambre_core::Px::new(40.0),
        }];
        let source = workbook(vec![shown, hidden]);
        let mut state = TrameState::new();
        import(&mut state, file(&source));
        let (as_ods, _) = export_as(&mut state, TrameExport::Ods);
        let (as_xlsx, _) = export_as(&mut state, TrameExport::Xlsx);
        prop_assert_eq!(resolved(&as_ods), resolved(&as_xlsx));
        let mut again = TrameState::new();
        import_ods(&mut again, ambre_xlsx::write_ods(&as_ods).unwrap().bytes);
        let (twice, _) = export_as(&mut again, TrameExport::Ods);
        let drop_default = |w: &xl::Workbook| {
            resolved(w).into_iter().filter(|line| !line.starts_with("Sheet1")).collect::<Vec<_>>()
        };
        prop_assert_eq!(drop_default(&twice), drop_default(&as_ods));
    }
}

/// `TRAME-IO-071`: the OpenDocument export reaches the File menu, and an
/// import reaches the picker that accepts the format.
#[test]
fn the_file_menu_offers_the_opendocument_import_and_export() {
    use crate::ui::commands::{EXPORT_ODS, IMPORT_ODS, command_to_app};
    assert!(matches!(
        command_to_app(EXPORT_ODS),
        Some(TrameCommand::Interop(InteropRequest::Export(
            TrameExport::Ods
        )))
    ));
    assert_eq!(
        TrameCommand::Interop(InteropRequest::Export(TrameExport::Ods)).converter_family(),
        Some(ambre_core::ConverterFamily::Office)
    );
    assert!(!TrameCommand::Interop(InteropRequest::Export(TrameExport::Ods)).is_mutating());
    let _ = IMPORT_ODS;
}

/// The spreadsheet input fixtures of `ambre-xlsx`, each with its format.
/// They are every file its tests read but the workbook under a password,
/// which no import opens (`TRAME-IO-062`).
const SHEET_FIXTURES: [(TrameExport, &str); 27] = [
    (TrameExport::Xlsx, "generated/pictures.xlsx"),
    (TrameExport::Ods, "generated/pictures.ods"),
    (TrameExport::Xlsx, "calamine/absolute_shared_formula.xlsx"),
    (TrameExport::Xlsx, "calamine/any_sheets.xlsx"),
    (TrameExport::Xlsx, "calamine/borders.xlsx"),
    (TrameExport::Xlsx, "calamine/date.xlsx"),
    (TrameExport::Xlsx, "calamine/date_1904.xlsx"),
    (TrameExport::Xlsx, "calamine/errors.xlsx"),
    (TrameExport::Xlsx, "calamine/has_x000D_.xlsx"),
    (TrameExport::Xlsx, "calamine/merge_cells.xlsx"),
    (TrameExport::Xlsx, "calamine/picture.xlsx"),
    (TrameExport::Xlsx, "calamine/pivots.xlsx"),
    (TrameExport::Xlsx, "calamine/rich_text_shared_strings.xlsx"),
    (TrameExport::Xlsx, "calamine/shared_formula_dragged.xlsx"),
    (
        TrameExport::Xlsx,
        "calamine/shared_formula_function_names.xlsx",
    ),
    (TrameExport::Xlsx, "calamine/shared_formula_reversed.xlsx"),
    (TrameExport::Xlsx, "calamine/shared_formula_simple.xlsx"),
    (TrameExport::Xlsx, "calamine/strict_iso_paths.xlsx"),
    (TrameExport::Xlsx, "calamine/styles.xlsx"),
    (TrameExport::Xlsx, "calamine/table-multiple.xlsx"),
    (TrameExport::Xlsx, "generated/trame.xlsx"),
    (TrameExport::Xlsx, "generated/ambre_resaved.xlsx"),
    (TrameExport::Xlsx, "generated/pivots_resaved.xlsx"),
    (TrameExport::Ods, "generated/trame.ods"),
    (TrameExport::Ods, "generated/losses.ods"),
    (TrameExport::Ods, "generated/ambre_resaved.ods"),
    (TrameExport::Ods, "generated/pivots_resaved.ods"),
];

/// The bytes of the input fixture `name` of `ambre-xlsx`.
fn sheet_fixture(name: &str) -> ambre_core::Payload<ambre_client_core::FileBytes> {
    let path = format!(
        "{}/../ambre-xlsx/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    ambre_core::Payload::new(std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}")))
}

/// Import `data` into a fresh document, as the format `format` exports.
fn import_in(
    format: &TrameExport,
    data: ambre_core::Payload<ambre_client_core::FileBytes>,
) -> (TrameState, TrameReport) {
    let mut state = TrameState::new();
    let report = match format {
        TrameExport::Ods => import_ods(&mut state, data),
        _ => import(&mut state, data),
    };
    (state, report)
}

/// The file an export answered, and its report.
fn exported_file(
    out: &TrameOutcome,
) -> (
    ambre_core::Payload<ambre_client_core::FileBytes>,
    TrameReport,
) {
    let file = out
        .display
        .iter()
        .find_map(|e| match e {
            TrameEvent::Interop(InteropAnswer::ExportReady { file, .. }) => {
                Some(ambre_core::Payload::new(file.data.as_bytes().to_vec()))
            }
            _ => None,
        })
        .expect("an export answers its file");
    (file, report_of(out).expect("an export answers its report"))
}

/// The constructs a report names as lost: moved, approximated or dropped.
fn losses(report: &TrameReport) -> Vec<String> {
    report
        .entries()
        .iter()
        .filter(|e| e.outcome != Outcome::Carried)
        .map(|e| format!("{:?} {:?} {}", e.construct, e.outcome, e.count.get()))
        .collect()
}

/// `TRAME-IO-080`: each xlsx and OpenDocument input fixture, imported,
/// exported in its own format and imported again, lands as the same
/// document. The comparison reads data: each value, each formula text, the
/// bytes of each style, the merges, the row heights and the hidden sheets.
/// A kept formula that reaches past the workbook leaves as its text, and
/// comes back as that text (`TRAME-IO-110`).
#[test]
fn every_sheet_fixture_lands_the_same_document_after_an_export_and_an_import() {
    for (format, name) in SHEET_FIXTURES {
        let (mut first, _) = import_in(&format, sheet_fixture(name));
        let (_, out) = export_as(&mut first, format.clone());
        let (file, exported) = exported_file(&out);
        let (second, _) = import_in(&format, file);
        let before = document(&first);
        assert!(before.len() > 1, "{name}: the fixture lands a cell");
        assert_eq!(
            document(&second),
            before,
            "{name}: the export named {:?}",
            losses(&exported)
        );
    }
}

/// `TRAME-IO-081`: the export of a document that came from a fixture names
/// three losses alone. Neither format spells a circular reference. A kept
/// formula that reaches past the workbook leaves as its text (`TRAME-IO-109`).
/// A pivot table another program lays out another way leaves as its figures
/// (`PIVOT-034`).
/// Each other construct the document held, the file holds.
#[test]
fn an_export_of_a_sheet_fixture_names_no_loss_but_a_circular_reference() {
    let circular = format!("{:?}", TrameConstruct::Excel(XlsxConstruct::ErrorValue));
    let reaching = format!("{:?}", TrameConstruct::Excel(XlsxConstruct::ForeignFormula));
    let pivot = format!("{:?}", TrameConstruct::Excel(XlsxConstruct::PivotTable));
    let (mut reached, mut plain) = (Vec::new(), Vec::new());
    for (format, name) in SHEET_FIXTURES {
        let (mut first, _) = import_in(&format, sheet_fixture(name));
        let (_, out) = export_as(&mut first, format.clone());
        let (_, exported) = exported_file(&out);
        let unowed: Vec<_> = losses(&exported)
            .into_iter()
            .filter(|loss| !loss.starts_with(&format!("{circular} Approximated")))
            .filter(|loss| {
                let owed = loss.starts_with(&format!("{reaching} Approximated"));
                if owed {
                    reached.push(format!("{name}: {loss}"));
                }
                !owed
            })
            .filter(|loss| {
                let owed = *loss == format!("{pivot} Approximated 1");
                if owed {
                    plain.push(name);
                }
                !owed
            })
            .collect();
        assert_eq!(unowed, Vec::<String>::new(), "{name}");
    }
    // The external reference of `calamine/errors.xlsx` is the one such cell.
    assert_eq!(reached.len(), 1, "{reached:?}");
    // LibreOffice wrote the filter of that table in the cells over it, where
    // the filter of a second one would go.
    assert_eq!(plain, ["generated/pivots_resaved.xlsx"]);
}

/// The names of the sheets an export of `state` writes, in order.
fn exported_names(state: &mut TrameState) -> Vec<String> {
    let (book, _) = export(state);
    book.sheets
        .iter()
        .map(|s| s.name.as_str().to_owned())
        .collect()
}

/// `TRAME-IO-082`: the default sheet of a new workbook stays out of the
/// export when it is empty beside an imported one. A round trip then adds
/// no sheet.
/// A default sheet that holds a cell leaves, as does a lone one. Found by
/// the round trip of every fixture: each pass added a sheet and renamed
/// the file's `Sheet1`.
#[test]
fn an_untouched_default_sheet_stays_out_of_the_export() {
    let source = workbook(vec![sheet("Sheet1", vec![("A1", num(1.0))])]);
    let mut state = TrameState::new();
    import(&mut state, file(&source));
    assert_eq!(exported_names(&mut state), ["Sheet1 (2)"]);

    let mut written = TrameState::new();
    set(&mut written, 0, 0, "kept");
    import(&mut written, file(&source));
    assert_eq!(exported_names(&mut written), ["Sheet1", "Sheet1 (2)"]);

    let mut alone = TrameState::new();
    assert_eq!(exported_names(&mut alone), ["Sheet1"]);
}

/// `ARCH-123`: an Excel import owes the converter thread its read and
/// changes nothing until the answer lands. The answer then writes the cells
/// and lists the sheet.
#[test]
fn an_excel_import_owes_its_read_to_the_converter_thread_and_writes_on_the_answer() {
    use ambre_convert::{Conversion, FileWork};
    let mut state = TrameState::new();
    let data = file(&workbook(vec![sheet("Owed", vec![("A1", num(7.0))])]));
    let sheets = state.all_sheet_ids();
    let out = state.handle_conversion(TrameCommand::Interop(InteropRequest::Import(
        TrameImport::Xlsx(WorkbookImport { data }),
    )));
    assert!(report_of(&out).is_none(), "nothing lands before the answer");
    assert!(out.update.is_none(), "the workbook is untouched");
    assert_eq!(state.all_sheet_ids(), sheets);
    let requests = state.take_file_requests();
    let [(ticket, conversion)] = requests.as_slice() else {
        panic!("one read is owed, not {}", requests.len());
    };
    assert!(matches!(conversion, Conversion::ReadXlsx { .. }));
    assert_eq!(state.file_work(*ticket), Some(FileWork::Read));
    assert!(
        state.take_file_requests().is_empty(),
        "the request is drained"
    );
    let mut out = state
        .handle_file_converted(*ticket, office().convert(conversion))
        .expect("the ticket is the workbook's");
    while state.has_pending_work() {
        out = state.resume();
    }
    assert!(report_of(&out).is_some(), "the answer lands the import");
    assert_eq!(state.all_sheet_ids().len(), sheets.len() + 1);
    assert_eq!(stored(&state, "A1"), "7");
    assert_eq!(state.file_work(*ticket), None, "the ticket is spent");
}

/// `ARCH-123`: an Excel export walks the workbook on the command and owes
/// the converter thread its write. The file leaves once the answer lands, and
/// a ticket of another document lands nothing.
#[test]
fn an_excel_export_owes_its_write_to_the_converter_thread() {
    use ambre_convert::{Conversion, FileWork};
    let mut state = TrameState::new();
    set(&mut state, 0, 0, "41");
    let out = state.handle_conversion(TrameCommand::Interop(InteropRequest::Export(
        TrameExport::Ods,
    )));
    assert!(report_of(&out).is_none(), "no file before the answer");
    let requests = state.take_file_requests();
    let [(ticket, conversion)] = requests.as_slice() else {
        panic!("one write is owed, not {}", requests.len());
    };
    assert!(matches!(conversion, Conversion::WriteOds { .. }));
    assert_eq!(state.file_work(*ticket), Some(FileWork::Write));
    // An edit after the command never reaches the file: the walk ran on it.
    set(&mut state, 0, 0, "42");
    assert!(
        state
            .handle_file_converted(ambre_bus::next_request(), office().convert(conversion))
            .is_none(),
        "another ticket lands nothing"
    );
    let out = state
        .handle_file_converted(*ticket, office().convert(conversion))
        .expect("the ticket is the workbook's");
    let bytes = out
        .display
        .iter()
        .find_map(|e| match e {
            TrameEvent::Interop(InteropAnswer::ExportReady { file, .. }) => Some(file.data.clone()),
            _ => None,
        })
        .expect("the answer hands the file over");
    let read = ambre_xlsx::read_ods(&ambre_core::Payload::new(bytes.as_bytes().to_vec()))
        .expect("the export reads back");
    let cell = read.workbook.sheets[0]
        .cells
        .iter()
        .find(|c| c.at == cell_ref("A1"))
        .expect("A1 leaves");
    assert_eq!(cell.content, num(41.0));
}

/// `P51`: a workbook lists more sheets than the bound. It is refused whole
/// as past its bound, and the document keeps the one sheet it held.
#[test]
fn a_workbook_past_the_sheet_bound_is_refused_whole() {
    let past = usize::try_from(ambre_xlsx::MAX_SHEETS.get()).expect("fits") + 1;
    let sheets = (0..past)
        .map(|n| sheet(&format!("S{n}"), Vec::new()))
        .collect();
    let mut state = TrameState::new();
    let before = state.all_sheet_ids();
    let out = state.convert_in_place(
        TrameCommand::Interop(InteropRequest::Import(TrameImport::Xlsx(WorkbookImport {
            data: file(&workbook(sheets)),
        }))),
        &office(),
    );
    use ambre_bus::interop::InteropError;
    let refused = out.display.iter().any(|e| {
        matches!(
            e,
            TrameEvent::Interop(InteropAnswer::Failed(failure))
                if failure.error == InteropError::ParseFailed(ambre_core::FileRefusal::PastBound)
        )
    });
    assert!(refused, "the import is refused as past its bound");
    assert_eq!(state.all_sheet_ids(), before);
}

/// `TRAME-IO-106`, audit `W465`: a verbatim formula that reaches past the
/// workbook leaves as the text the cell shows, so no desktop spreadsheet
/// runs it. A verbatim formula that stays inside still leaves byte for byte.
#[test]
fn a_verbatim_formula_that_reaches_out_leaves_as_text() {
    let mut state = TrameState::new();
    let cells = vec![
        (
            "A1",
            excel("WEBSERVICE(\"https://x.example/\")", xl::Value::Empty),
        ),
        ("A2", excel("FOOBAR(A1)+1", xl::Value::Number(9.0))),
    ];
    import(&mut state, file(&workbook(vec![sheet("Data", cells)])));
    let (back, report) = export(&mut state);
    assert!(
        matches!(
            content_at(&back, "Data", "A1"),
            xl::Content::Value(xl::Value::Text(t)) if t == "=WEBSERVICE(\"https://x.example/\")"
        ),
        "the call leaves as text"
    );
    assert_eq!(excel_text(content_at(&back, "Data", "A2")), "FOOBAR(A1)+1");
    // `TRAME-IO-109`: the report names the one formula left as text, and
    // the one kept whole as carried.
    let report = report_of(&report).expect("an export answers its report");
    let mut named: Vec<_> = report
        .entries()
        .iter()
        .filter(|e| e.construct == TrameConstruct::Excel(XlsxConstruct::ForeignFormula))
        .map(|e| (e.outcome, e.count.get()))
        .collect();
    named.sort();
    assert_eq!(named, [(Outcome::Carried, 1), (Outcome::Approximated, 1)]);
}

/// `TRAME-IO-110`: a text cell that opens with `=` stays a text through an
/// xlsx and an OpenDocument import: it shows its text and never runs. So do a
/// text that spells a number and one that opens with an apostrophe. Each one
/// leaves an export as the text it came in as.
#[test]
fn a_text_that_opens_with_an_equals_sign_stays_text_through_an_import() {
    let texts = [
        "=1+1",
        "=HYPERLINK(\"https://x.example/\")",
        "0123",
        "'quoted",
    ];
    let cells: Vec<(String, xl::Content)> = texts
        .iter()
        .enumerate()
        .map(|(i, t)| (format!("A{}", i + 1), text(t)))
        .collect();
    let source = workbook(vec![sheet(
        "Data",
        cells
            .iter()
            .map(|(at, c)| (at.as_str(), c.clone()))
            .collect(),
    )]);
    for ods in [false, true] {
        let mut state = TrameState::new();
        if ods {
            import_ods(
                &mut state,
                ambre_xlsx::write_ods(&source).expect("an ods").bytes,
            );
        } else {
            import(&mut state, file(&source));
        }
        for (row, shown) in texts.iter().enumerate() {
            let at = CellPos::new(Pos::new(row as u32), Pos::new(0));
            assert_eq!(state.cell_text(at), *shown, "ods {ods}: {shown} shows");
            set(&mut state, row as u32, 1, &format!("=ISTEXT(A{})", row + 1));
            assert_eq!(
                state.cell_text(CellPos::new(Pos::new(row as u32), Pos::new(1))),
                "true",
                "ods {ods}: {shown} reads as a text"
            );
        }
        let (back, _) = export(&mut state);
        for (row, shown) in texts.iter().enumerate() {
            assert!(
                matches!(
                    content_at(&back, "Data", &format!("A{}", row + 1)),
                    xl::Content::Value(xl::Value::Text(t)) if t == shown
                ),
                "ods {ods}: {shown} leaves as its text"
            );
        }
    }
}

/// A note on `at` written under `author`.
fn note(at: &str, author: &str, text: &str) -> xl::Note {
    xl::Note {
        at: cell_ref(at),
        author: author.to_owned(),
        text: text.to_owned(),
    }
}

/// A workbook signed in as a user named `name`.
fn signed_in(name: &str) -> TrameState {
    let mut state = TrameState::new();
    state.set_user_id(ambre_core::id::Id::<ambre_core::id::User>::mint());
    state.set_display_name(ambre_core::Validated::try_from(name.to_owned()).expect("a name"));
    state
}

/// `TRAME-IO-111`: each note of the file lands as one thread on its cell,
/// its text the note's and its name the file's. The reply binds to the user
/// who imports it. A session with no user opens no thread, and the report
/// counts the note dropped.
#[test]
fn a_note_imports_as_a_thread_under_the_name_the_file_gives() {
    let mut data = sheet("Data", vec![("B2", num(1.0))]);
    data.notes = vec![note("B2", "Ada", "check\nthis"), note("D4", "", "bare")];
    let bytes = file(&workbook(vec![data]));
    let mut state = signed_in("Importer");
    import(&mut state, bytes.clone());
    let threads = state.threads_of(&state.active_sheet.clone(), &state.index);
    let read: Vec<_> = threads
        .iter()
        .map(|t| {
            let reply = &t.replies[0];
            (
                t.at,
                reply.author.as_ref().map(|n| n.as_str().to_owned()),
                reply.text.clone(),
                reply.user,
            )
        })
        .collect();
    let me = state.my_user_id.expect("a user");
    let at = |row, col| Some(CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(col)));
    assert_eq!(read.len(), 2);
    assert!(read.contains(&(
        at(1, 1),
        Some("Ada".to_owned()),
        "check\nthis".to_owned(),
        me
    )));
    assert!(read.contains(&(at(3, 3), None, "bare".to_owned(), me)));
    let mut anonymous = TrameState::new();
    let report = import(&mut anonymous, bytes);
    assert!(
        anonymous
            .threads_of(&anonymous.active_sheet.clone(), &anonymous.index)
            .is_empty()
    );
    assert_eq!(
        report
            .count(
                TrameConstruct::Excel(XlsxConstruct::Comment),
                Outcome::Dropped
            )
            .get(),
        2
    );
}

/// `TRAME-IO-112`: the threads of a cell leave as one note on that cell,
/// each reply a line under its author, in thread order. The note names the
/// author of its first reply, and the reader strips the line Excel opens a
/// note with.
#[test]
fn the_threads_of_a_cell_leave_as_one_note() {
    let mut state = signed_in("Ada");
    select(&mut state, 1, 1);
    let now = ambre_core::Instant::<ambre_core::Authored>::new(1);
    state.handle_command(TrameCommand::AddComment {
        text: "why?".to_owned(),
        now,
    });
    let thread = state.threads_of(&state.active_sheet.clone(), &state.index)[0]
        .id
        .clone();
    state.handle_command(TrameCommand::ReplyComment {
        thread,
        text: "because".to_owned(),
        now,
    });
    let (back, _) = export(&mut state);
    let notes = &back.sheets[0].notes;
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].at, cell_ref("B2"));
    assert_eq!(notes[0].author, "Ada");
    assert_eq!(notes[0].text, "why?\nAda:\nbecause");
}

/// `TRAME-IO-113`: a thread whose row was deleted leaves no note.
#[test]
fn a_thread_without_a_cell_leaves_no_note() {
    let mut state = signed_in("Ada");
    set(&mut state, 5, 0, "kept");
    select(&mut state, 2, 1);
    state.handle_command(TrameCommand::AddComment {
        text: "orphan".to_owned(),
        now: ambre_core::Instant::<ambre_core::Authored>::new(1),
    });
    state.delete_line(Pos::<Row>::new(2));
    assert_eq!(
        state.threads_of(&state.active_sheet.clone(), &state.index)[0].at,
        None
    );
    let (back, _) = export(&mut state);
    assert!(back.sheets[0].notes.is_empty());
}

/// `TRAME-IO-114`: each link of the file lands on its cell, apart from the
/// cell's text. A link on a cell with no text keeps the cell empty.
/// `TRAME-IO-115`: each link leaves on its cell, wherever a line moved it.
#[test]
fn a_link_imports_onto_its_cell_and_leaves_from_it() {
    let link = |at: &str, address: &str| xl::Link {
        at: cell_ref(at),
        address: address.to_owned(),
    };
    let mut data = sheet("Data", vec![("B2", text("Q3 report"))]);
    data.links = vec![
        link("B2", "https://ambre.dev/q3"),
        link("D4", "mailto:a@b.c"),
    ];
    let mut state = TrameState::new();
    import(&mut state, file(&workbook(vec![data])));
    let at = |row, col| CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(col));
    assert_eq!(state.cell_raw(at(1, 1)).as_str(), "Q3 report");
    assert_eq!(
        state.cell_link(at(1, 1)).map(|l| l.as_str().to_owned()),
        Some("https://ambre.dev/q3".to_owned())
    );
    assert!(state.cell_raw(at(3, 3)).as_str().is_empty());
    assert_eq!(
        state.cell_link(at(3, 3)).map(|l| l.as_str().to_owned()),
        Some("mailto:a@b.c".to_owned())
    );
    state.insert_line(Pos::<Row>::new(0));
    let (back, _) = export(&mut state);
    assert_eq!(
        back.sheets[0].links,
        vec![
            link("B3", "https://ambre.dev/q3"),
            link("D5", "mailto:a@b.c"),
        ]
    );
}

/// A conditional format over `ranges` as Excel states it, filled red.
fn condition(
    ranges: &str,
    priority: u32,
    test: ambre_xlsx::conditional::Condition,
) -> ambre_xlsx::conditional::ConditionalFormat {
    ambre_xlsx::conditional::ConditionalFormat {
        ranges: ranges
            .split(' ')
            .map(|r| CellRange::parse(r).unwrap())
            .collect(),
        priority,
        test,
        highlight: ambre_xlsx::conditional::Highlight {
            fg: None,
            bg: Some(ambre_core::Rgb::from_bits(0xff_00_00)),
            weight: ambre_core::Weight::Bold,
        },
    }
}

/// The fill the cell `at` of the active sheet is drawn with.
fn fill_at(state: &TrameState, at: &str) -> Option<ambre_core::Rgb> {
    let at = cell_ref(at);
    let pos = CellPos::new(Pos::new(at.row.get()), Pos::new(at.col.get()));
    state.pack_cells(CellRect::spanning(pos, pos))[0].bg
}

/// `TRAME-IO-122`, `TRAME-IO-123`: a conditional format survives an import
/// and an export, and draws on the grid between them. A formula written for
/// the first range reads from the second range's own cells. An operator
/// Trame has no kind for lands as the formula it stands for. A ranking is
/// dropped and reported.
#[test]
fn conditional_formats_survive_an_import_and_an_export() {
    use ambre_xlsx::conditional::{CellIs, Condition};
    let mut data = sheet(
        "Data",
        vec![
            ("A1", num(9.0)),
            ("A2", num(1.0)),
            ("C1", num(1.0)),
            ("C2", num(9.0)),
            ("E1", text("Total due")),
        ],
    );
    let greater = Condition::Compare {
        op: CellIs::Greater,
        first: "5".into(),
        second: String::new(),
    };
    data.conditional_formats = vec![
        condition("A1:A2", 1, greater.clone()),
        condition("B1:B2 D1:D2", 2, Condition::Expression("A1>5".into())),
        condition(
            "F1",
            3,
            Condition::Compare {
                op: CellIs::GreaterOrEqual,
                first: "0".into(),
                second: String::new(),
            },
        ),
        condition("E1", 4, Condition::Contains("DUE".into())),
    ];
    let mut ranked = data.clone();
    ranked
        .conditional_formats
        .push(condition("G1", 5, Condition::Error));
    ranked.conditional_formats[4].test = Condition::Compare {
        op: CellIs::Greater,
        first: "[1]Other!A1".into(),
        second: String::new(),
    };
    let mut state = TrameState::new();
    let report = import(&mut state, file(&workbook(vec![ranked])));
    assert_eq!(
        report
            .count(
                TrameConstruct::Excel(XlsxConstruct::ConditionalFormat),
                Outcome::Dropped
            )
            .get(),
        1,
        "the rule on another workbook is dropped"
    );
    let red = Some(ambre_core::Rgb::from_bits(0xff_00_00));
    assert_eq!(fill_at(&state, "A1"), red);
    assert_eq!(fill_at(&state, "A2"), None);
    assert_eq!(fill_at(&state, "B1"), red, "B1 reads A1");
    assert_eq!(fill_at(&state, "D1"), None, "D1 reads C1");
    assert_eq!(fill_at(&state, "D2"), red, "D2 reads C2");
    assert_eq!(fill_at(&state, "E1"), red);
    let (back, _) = export(&mut state);
    let rules = &back.sheets.last().unwrap().conditional_formats;
    let tests: Vec<(String, &Condition)> = rules
        .iter()
        .map(|r| (r.ranges[0].to_string(), &r.test))
        .collect();
    assert_eq!(
        tests,
        vec![
            ("A1:A2".to_owned(), &greater),
            ("B1:B2".to_owned(), &Condition::Expression("A1>5".into())),
            ("D1:D2".to_owned(), &Condition::Expression("C1>5".into())),
            ("F1".to_owned(), &Condition::Expression("F1>=0".into())),
            ("E1".to_owned(), &Condition::Contains("DUE".into())),
        ]
    );
    assert_eq!(
        rules.iter().map(|r| r.priority).collect::<Vec<_>>(),
        [1, 2, 3, 4, 5]
    );
    assert_eq!(rules[0].highlight, data.conditional_formats[0].highlight);
}

/// `TRAME-397`: a number with an exponent runs in an imported formula, and
/// leaves in it, beside the cell `E21`.
#[test]
fn a_number_with_an_exponent_survives_each_format() {
    let formula = "E21*1E+21";
    let book = workbook(vec![sheet(
        "Data",
        vec![
            ("A1", excel(formula, xl::Value::Number(2e21))),
            ("E21", num(2.0)),
        ],
    )]);
    let ods = ambre_xlsx::write_ods(&book)
        .expect("the workbook writes")
        .bytes;
    for format in [TrameExport::Xlsx, TrameExport::Ods] {
        let mut state = TrameState::new();
        match format {
            TrameExport::Ods => import_ods(&mut state, ods.clone()),
            _ => import(&mut state, file(&book)),
        };
        let first = CellPos::new(Pos::new(0), Pos::new(0));
        assert_eq!(state.cell_source(first).as_str(), format!("={formula}"));
        let id = state.active_cell_id(first);
        assert!(matches!(
            state.engine.evaluated_value(id),
            Some(CellValue::Number(n)) if n == 2e21
        ));
        let (back, _) = export_as(&mut state, format);
        assert_eq!(excel_text(content_at(&back, "Data", "A1")), formula);
    }
}

/// `TRAME-IO-127`, `TRAME-IO-128`: an anchored formula comes in as Excel or
/// OpenDocument wrote it, with no loss reported. It runs, and leaves with the
/// same anchors.
#[test]
fn an_anchored_formula_survives_each_format() {
    let formulas = [
        ("C1", "$A$1+1", 6.0),
        ("C2", "$A1+A$2", 12.0),
        ("C3", "SUM($A$1:A2)", 12.0),
        ("C4", "SUM($A:$A)", 12.0),
        ("C5", "SUM($1:$1)-$C$1", 5.0),
        ("C6", "Data!$A$1*2", 10.0),
    ];
    let mut cells = vec![("A1", num(5.0)), ("A2", num(7.0))];
    // Row 1 holds `C1` too, so `C5` takes that cell off.
    cells.extend(
        formulas
            .iter()
            .map(|(at, text, value)| (*at, excel(text, xl::Value::Number(*value)))),
    );
    // A codec writes its cells row by row.
    cells.sort_by_key(|(at, _)| (cell_ref(at).row, cell_ref(at).col));
    let book = workbook(vec![sheet("Data", cells)]);
    let ods = ambre_xlsx::write_ods(&book)
        .expect("the workbook writes")
        .bytes;
    for (export, came_as_ods) in [(TrameExport::Xlsx, false), (TrameExport::Ods, true)] {
        let mut state = TrameState::new();
        let report = if came_as_ods {
            import_ods(&mut state, ods.clone())
        } else {
            import(&mut state, file(&book))
        };
        let carried = report.count(
            TrameConstruct::Excel(XlsxConstruct::Formula),
            Outcome::Carried,
        );
        assert_eq!(carried.get(), 6, "each formula runs");
        for (at, text, value) in formulas {
            let place = cell_ref(at);
            let place = CellPos::new(Pos::new(place.row.get()), Pos::new(place.col.get()));
            let shown = state
                .pack_cells(crate::CellRect::cell(place))
                .into_iter()
                .next()
                .expect("a cell");
            assert_eq!(shown.raw, format!("={text}"), "{at}");
            assert_eq!(shown.text, value.to_string(), "{at}");
        }
        let (back, _) = export_as(&mut state, export);
        for (at, text, _) in formulas {
            assert_eq!(excel_text(content_at(&back, "Data", at)), text, "{at}");
        }
    }
}
