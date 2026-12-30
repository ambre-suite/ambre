use ambre_bus::interop::InteropAnswer;
use ambre_client_core::FileBytes;
use ambre_core::Payload;

use super::*;
use crate::logic::pivot::live::tests::{by_region, column, orders, select, view, write};
use crate::logic::pivot::record::PivotRecord;
use crate::logic::pivot::settings::Settings;
use crate::logic::test_support::{at, rect};
use crate::logic::xlsx::XLSX_SLICE;
use crate::logic::xlsx_tests::{export_as, import, import_ods};
use crate::message::{
    CellFormat, PivotField, PivotFigure, PivotPart, PivotPlace, PivotShare, PivotSource,
    PivotStanding, PivotWrite, SourceGrows, StylePatch, TrameExport,
};
use crate::{TrameCommand, TrameEvent};

type Import = fn(&mut TrameState, Payload<FileBytes>) -> TrameReport;

/// Each format, and the import that reads it.
const FORMATS: [(TrameExport, Import); 2] =
    [(TrameExport::Xlsx, import), (TrameExport::Ods, import_ods)];

/// The file `state` leaves as, and its report.
fn left_as(state: &mut TrameState, format: &TrameExport) -> (Payload<FileBytes>, TrameReport) {
    let (_, answer) = export_as(state, format.clone());
    let ready = answer.display.into_iter().find_map(|event| match event {
        TrameEvent::Interop(InteropAnswer::ExportReady { file, report }) => {
            Some((Payload::new(file.data.as_bytes().to_vec()), report))
        }
        _ => None,
    });
    ready.expect("a file")
}

/// The settings of each table of the workbook, with where it stands.
fn tables(state: &TrameState) -> Vec<(Standing, Grows, Settings)> {
    let tables = state.pivots.tables.iter();
    tables
        .map(|table| {
            let asked = table.asked();
            let grows = asked.source.map_or(Grows::No, |source| source.grows);
            (table.standing(), grows, asked.settings.clone())
        })
        .collect()
}

fn count(report: &TrameReport, outcome: Outcome) -> u32 {
    let pivots = TrameConstruct::Excel(XlsxConstruct::PivotTable);
    report.count(pivots, outcome).get()
}

/// Write `change` over the settings of the one table of the first sheet.
fn change(state: &mut TrameState, change: impl FnOnce(&mut PivotRecord)) {
    let sheet = state.active_sheet.clone();
    let (id, mut record) = state.pivot_records(&sheet).pop().expect("a table");
    change(&mut record);
    state.create_pivot(&sheet, &id, &record).expect("a write");
    state.doc.commit();
    state.settle_whole_pivots();
}

/// `PIVOT-027`: a table Ambre wrote comes back with all its settings, from
/// both formats, and its figures with it.
#[test]
fn a_table_of_ambre_comes_back_from_both_files() {
    let mut state = orders(1);
    by_region(&mut state, at(6, 4));
    let product = state.index.col_id(Pos::new(1)).expect("a column");
    change(&mut state, |record| {
        record.fields[0].1.order = SortOrder::Descending;
        record.fields.push((
            FieldName {
                column: product,
                part: Part::Month,
            },
            FieldRecord {
                area: PivotArea::Columns,
                rank: 1.0,
                order: SortOrder::Ascending,
            },
        ));
        record.values[0].1.share = Share::OfTotal;
        record
            .left_out
            .push((product, LabelKey::Text("milk".to_owned())));
        record.totals = Totals::Hidden;
    });
    let asked = tables(&state);
    assert!(matches!(asked[0].0, Standing::Over(_)));
    for (format, import) in FORMATS {
        let (file, _) = left_as(&mut state, &format);
        let mut again = TrameState::new();
        let report = import(&mut again, file);
        assert_eq!(count(&report, Outcome::Carried), 1);
        again.settle_whole_pivots();
        assert_eq!(tables(&again), asked);
        // A later sale enters the table, since it still reads its source.
        again.enter_text(Pos::new(5), Pos::new(0), "West");
        again.enter_text(Pos::new(5), Pos::new(1), "Tea");
        again.enter_text(Pos::new(5), Pos::new(2), "70");
        again.settle_whole_pivots();
        assert_ne!(tables(&again)[0].0, asked[0].0);
    }
}

/// `PIVOT-027`: the style of the user comes back with no trace of the look of the table.
#[test]
fn a_table_keeps_the_style_of_the_user_alone() {
    let mut state = orders(1);
    by_region(&mut state, at(0, 4));
    select(&mut state, rect(0, 4, 0, 4));
    state.handle_command(TrameCommand::SetCellStyle {
        patch: StylePatch {
            format: Some(CellFormat::Percent),
            ..StylePatch::default()
        },
    });
    for (format, import) in FORMATS {
        let (file, _) = left_as(&mut state, &format);
        let mut again = TrameState::new();
        import(&mut again, file);
        let own = again.styles.get(&at(0, 4)).expect("the style of the user");
        assert_eq!(own.format, CellFormat::Percent);
        assert_eq!(
            (own.bg, own.wrap),
            (None, crate::message::Wrapping::Overflow)
        );
        assert!(
            !again.bold.contains(&at(0, 4)),
            "the title is bold by itself"
        );
        assert!(!again.styles.contains_key(&at(1, 5)));
        assert!(matches!(view(&again).standing, PivotStanding::Over(_)));
    }
}

/// `PIVOT-028`: a table of another program lives on when it gives the figures
/// of the file, and leaves them as cells when it does not. LibreOffice wrote
/// this file, whose first table shows shares its settings no longer ask for.
#[test]
fn a_table_of_another_program_never_changes_a_figure_of_the_file() {
    let file =
        include_bytes!("../../../../ambre-xlsx/tests/fixtures/generated/pivots_resaved.xlsx");
    let mut state = TrameState::new();
    let report = import(&mut state, Payload::new(file.to_vec()));
    assert_eq!(count(&report, Outcome::Carried), 2);
    assert_eq!(count(&report, Outcome::Approximated), 1);
    let standing = tables(&state).into_iter().map(|(standing, ..)| standing);
    let mut standing: Vec<Standing> = standing.collect();
    standing.sort_by_key(|standing| format!("{standing:?}").len());
    assert_eq!(standing.len(), 2);
    assert!(standing.iter().all(|one| matches!(one, Standing::Over(_))));
    // The shares stay on their sheet, as numbers in cells.
    let mut names = state.sheet_names().into_iter();
    let crossed = names.find(|(_, name)| name.as_str() == "Crossed");
    state.activate_sheet(&crossed.expect("the sheet").0);
    let Some(CellValue::Number(share)) = state.value_at(at(5, 2)) else {
        panic!("a number stands there");
    };
    assert!((share * 143.0 - 7.0).abs() < 1e-9, "{share}");
}

/// `PIVOT-037`: LibreOffice worked out a crossed table of one figure in this
/// file. The same settings give each label, title and figure the same cell.
#[test]
fn a_crossed_table_stands_as_another_program_lays_it_out() {
    let file =
        include_bytes!("../../../../ambre-xlsx/tests/fixtures/generated/pivots_resaved.xlsx");
    let mut state = TrameState::new();
    import(&mut state, Payload::new(file.to_vec()));
    let named = |state: &TrameState, name: &str| {
        let mut names = state.sheet_names().into_iter();
        let sheet = names.find(|(_, held)| held.as_str() == name);
        sheet.expect("the sheet").0
    };
    let data = named(&state, "Data");
    let crossed = named(&state, "Crossed");
    state.activate_sheet(&crossed);
    let source = PivotSource {
        sheet: data,
        range: rect(0, 0, 6, 2),
        grows: SourceGrows::No,
    };
    // The table of LibreOffice stands in B4:E9 as cells.
    let place = PivotPlace::At(crossed, at(20, 1));
    write(&mut state, PivotWrite::Make { source, place });
    let id = view(&state).id;
    let [region, product, amount] = [0, 1, 2].map(|nth| column(&state, nth));
    for (column, area) in [
        (region.clone(), PivotArea::Rows),
        (product, PivotArea::Columns),
    ] {
        let id = id.clone();
        write(&mut state, PivotWrite::AddField { id, column, area });
    }
    let field = PivotField {
        column: region,
        part: PivotPart::Whole,
    };
    let order = SortOrder::Descending;
    let of = id.clone();
    let turned = PivotWrite::OrderField {
        id: of,
        field,
        order,
    };
    write(&mut state, turned);
    let of = id.clone();
    write(
        &mut state,
        PivotWrite::AddValue {
            id: of,
            column: amount,
        },
    );
    let share = PivotWrite::SetValue {
        value: view(&state).values[0].id.clone(),
        id,
        figure: PivotFigure::Sum,
        share: PivotShare::OfTotal,
    };
    write(&mut state, share);
    for cell in rect(0, 0, 5, 3).cells() {
        let (row, col) = (cell.row.get(), cell.col.get() + 1);
        let (theirs, ours) = (at(row + 3, col), at(row + 20, col));
        let same = match (state.value_at(theirs), state.value_at(ours)) {
            (Some(CellValue::Number(a)), Some(CellValue::Number(b))) => (a - b).abs() < 1e-9,
            (Some(CellValue::Text(a)), Some(CellValue::Text(b))) => {
                // Each program has its own words for the figure and the total.
                a == b || b == "Total" || b == "Sum of Amount (share)"
            }
            (a, b) => is_blank(a) && is_blank(b),
        };
        assert!(same, "{theirs:?}");
    }
}

fn is_blank(value: Option<CellValue>) -> bool {
    value.is_none_or(|value| matches!(value, CellValue::Empty))
}

/// `PIVOT-033`: two of the five tables of an Excel file use what Trame has too. Both give
/// the figures Excel wrote.
#[test]
fn the_tables_of_an_excel_file_live_on() {
    let file = include_bytes!("../../../../ambre-xlsx/tests/fixtures/calamine/pivots.xlsx");
    let mut state = TrameState::new();
    let report = import(&mut state, Payload::new(file.to_vec()));
    assert_eq!(count(&report, Outcome::Carried), 2);
    assert_eq!(count(&report, Outcome::Approximated), 3);
    assert_eq!(count(&report, Outcome::Dropped), 0);
}

/// One undo takes the whole import back, its tables with it.
#[test]
fn one_undo_takes_an_imported_table_back() {
    let mut state = orders(1);
    by_region(&mut state, at(0, 4));
    let (file, _) = left_as(&mut state, &TrameExport::Xlsx);
    let mut again = TrameState::new();
    import(&mut again, file);
    assert_eq!(tables(&again).len(), 1);
    again.handle_command(TrameCommand::Undo);
    assert!(tables(&again).is_empty());
}

/// `PIVOT-027`: an import longer than one slice ends at rest, with no command
/// after it. The table shows then too.
#[test]
fn a_table_shows_after_an_import_of_many_slices() {
    let mut state = orders(1);
    by_region(&mut state, at(0, 4));
    for row in 0..=XLSX_SLICE.get() {
        state.enter_text(Pos::new(row), Pos::new(9), "1");
    }
    for (format, import) in FORMATS {
        let (file, _) = left_as(&mut state, &format);
        let mut again = TrameState::new();
        import(&mut again, file);
        assert!(matches!(view(&again).standing, PivotStanding::Over(_)));
    }
}
