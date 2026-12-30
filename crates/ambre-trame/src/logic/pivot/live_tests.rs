//! The pivot tables of a workbook, from the command to the cells and back.

use ambre_bus::CopyTicket;
use ambre_core::PeerId;
use ambre_core::id::{Id, Pivot, PivotColumn, PivotValue};
use ambre_core::index::Pos;

#[cfg(not(target_arch = "wasm32"))]
use crate::logic::floating::tests::{add as add_chart, chart_values};
use crate::logic::gestures;
use crate::logic::test_support::{at, move_commands, rect, sheet};
use crate::logic::{TrameOutcome, TrameState};
use crate::message::{
    CellPos, CellRect, ColumnHolds, LabelKept, PivotArea, PivotBlocker, PivotField, PivotFigure,
    PivotLabelView, PivotPart, PivotPlace, PivotSheet, PivotSource, PivotStanding, PivotTotals,
    PivotView, PivotWrite, SourceGrows, TrameRefusal,
};
use crate::{Row, TrameCommand, TrameEvent};

/// Four orders under their titles, in `A1:C5`.
const ORDERS: [[&str; 3]; 5] = [
    ["Region", "Product", "Amount"],
    ["North", "Tea", "10"],
    ["South", "Tea", "20"],
    ["North", "Milk", "5"],
    ["South", "Milk", "1"],
];

pub fn orders(peer: u64) -> TrameState {
    let mut state = TrameState::with_peer(PeerId::new(peer));
    for (row, cells) in ORDERS.iter().enumerate() {
        for (col, text) in cells.iter().enumerate() {
            state.enter_text(Pos::from_usize(row), Pos::from_usize(col), *text);
        }
    }
    state
}

/// Take the dates and the numbers as a French reader types them.
pub fn read_in_french(state: &mut TrameState) {
    state.handle_command(TrameCommand::SetDocumentLocale {
        locale: ambre_client_core::DocumentLocale::parse("fr").expect("a locale"),
    });
    state.handle_command(TrameCommand::SetReaderLocale {
        reader: ambre_client_core::ReaderLocale {
            own: ambre_client_core::DocumentLocale::parse("fr").expect("a locale"),
            convention: ambre_client_core::NumberConvention::AllMine,
        },
    });
}

pub fn select(state: &mut TrameState, range: CellRect) {
    state.handle_command(TrameCommand::SetActiveCell {
        row: range.top_left.row,
        col: range.top_left.col,
        corner_row: range.bottom_right.row,
        corner_col: range.bottom_right.col,
        extra: Vec::new(),
        kind: crate::SelectionKind::Cells,
    });
}

pub fn write(state: &mut TrameState, write: PivotWrite) -> TrameOutcome {
    state.handle_command(TrameCommand::Pivot { write })
}

pub fn source(state: &TrameState, range: CellRect) -> PivotSource {
    PivotSource {
        sheet: state.active_sheet.clone(),
        range,
        grows: SourceGrows::Under,
    }
}

/// The tables the last answer that names them left in the view.
pub fn told(outcome: &TrameOutcome) -> Option<&PivotSheet> {
    outcome.display.iter().rev().find_map(|event| match event {
        TrameEvent::Pivots(sheet) => Some(&**sheet),
        _ => None,
    })
}

fn refusal(outcome: &TrameOutcome) -> Option<&TrameRefusal> {
    outcome.display.iter().find_map(|event| match event {
        TrameEvent::Error { refusal } => Some(refusal),
        _ => None,
    })
}

/// The tables of the active sheet, as the view holds them.
fn views(state: &TrameState) -> Vec<PivotView> {
    match state.told_pivots() {
        Some(TrameEvent::Pivots(sheet)) => sheet.tables,
        _ => Vec::new(),
    }
}

/// The one table of the active sheet.
pub fn view(state: &TrameState) -> PivotView {
    views(state).pop().expect("a table")
}

pub fn column(state: &TrameState, nth: usize) -> Id<PivotColumn> {
    view(state).columns[nth].id.clone()
}

/// The sum of the amounts of each region, at `corner` of the active sheet.
pub fn by_region(state: &mut TrameState, corner: CellPos) -> Id<Pivot> {
    let source = source(state, rect(0, 0, 4, 2));
    let place = PivotPlace::At(state.active_sheet.clone(), corner);
    let made = write(state, PivotWrite::Make { source, place });
    let id = told(&made).and_then(|sheet| sheet.made.clone());
    let id = id.expect("the table is made");
    let (region, amount) = (column(state, 0), column(state, 2));
    write(
        state,
        PivotWrite::AddField {
            id: id.clone(),
            column: region,
            area: PivotArea::Rows,
        },
    );
    write(
        state,
        PivotWrite::AddValue {
            id: id.clone(),
            column: amount,
        },
    );
    id
}

/// The orders with a day each, in `A1:D5`, and at `F1` the sum of the amounts
/// of each region for each month.
#[cfg(not(target_arch = "wasm32"))]
pub fn by_month() -> TrameState {
    let mut state = orders(1);
    let days = [
        "Day",
        "2026-01-05",
        "2026-01-20",
        "2026-02-01",
        "2026-02-02",
    ];
    for (row, day) in days.into_iter().enumerate() {
        state.enter_text(Pos::from_usize(row), Pos::new(3), day);
    }
    let source = source(&state, rect(0, 0, 4, 3));
    let place = PivotPlace::At(state.active_sheet.clone(), at(0, 5));
    write(&mut state, PivotWrite::Make { source, place });
    let id = view(&state).id;
    let [region, amount, day] = [0, 2, 3].map(|nth| column(&state, nth));
    for (column, area) in [(region, PivotArea::Rows), (day, PivotArea::Columns)] {
        let id = id.clone();
        write(&mut state, PivotWrite::AddField { id, column, area });
    }
    write(&mut state, PivotWrite::AddValue { id, column: amount });
    state
}

/// What the cells of `rect` show, row by row.
fn shown(state: &TrameState, rect: CellRect) -> Vec<Vec<String>> {
    rect.rows()
        .into_iter()
        .map(|row| {
            rect.cols()
                .into_iter()
                .map(|col| state.cell_text(CellPos::new(row, col)))
                .collect()
        })
        .collect()
}

fn regions(state: &TrameState) -> Vec<Vec<String>> {
    shown(state, rect(0, 4, 3, 5))
}

const BY_REGION: [[&str; 2]; 4] = [
    ["Region", "Sum of Amount"],
    ["North", "15"],
    ["South", "21"],
    ["Total", "36"],
];

fn stored_cells(state: &TrameState) -> loro::LoroValue {
    let cells = state.sheet_map(crate::logic::SheetRoot::Cells, &state.active_sheet);
    cells.get_deep_value()
}

/// Bring `to` everything `from` holds.
fn sync(from: &TrameState, to: &mut TrameState) {
    let update = from
        .doc
        .export(loro::ExportMode::updates(&to.doc.oplog_vv()));
    let update = update.expect("an export");
    to.apply_remote(&ambre_core::Payload::new(update));
}

#[test]
fn a_table_sums_its_source_and_the_document_holds_no_figure() {
    let mut state = orders(1);
    let before = stored_cells(&state);
    by_region(&mut state, at(0, 4));
    assert_eq!(regions(&state), BY_REGION);
    assert_eq!(stored_cells(&state), before);
}

#[test]
fn a_new_sheet_takes_the_table_in_one_step() {
    let mut state = orders(1);
    let steps = state.undo_depth();
    let first = state.active_sheet.clone();
    let made = {
        let source = source(&state, rect(0, 0, 4, 2));
        let place = PivotPlace::NewSheet(sheet("Pivot"));
        write(&mut state, PivotWrite::Make { source, place })
    };
    assert!(made.update.is_some(), "{:?}", made.display);
    assert_ne!(state.active_sheet, first);
    assert_eq!(state.undo_depth(), steps + 1);
    assert_eq!(view(&state).corner, CellPos::ORIGIN);
    assert_eq!(view(&state).columns.len(), 3);
    state.handle_command(TrameCommand::Undo);
    assert_eq!(state.active_sheet, first);
    assert!(state.pivot_records(&first).is_empty());
}

#[test]
fn a_source_with_no_title_or_no_row_is_refused_whole() {
    let mut state = orders(1);
    let vv = state.doc.oplog_vv();
    let place = PivotPlace::NewSheet(sheet("Pivot"));
    for (range, refused) in [
        (rect(0, 0, 4, 3), TrameRefusal::PivotNeedsTitle(at(0, 3))),
        (rect(0, 0, 0, 2), TrameRefusal::PivotNeedsRows),
    ] {
        let source = source(&state, range);
        let place = place.clone();
        let outcome = write(&mut state, PivotWrite::Make { source, place });
        assert_eq!(refusal(&outcome), Some(&refused));
        assert_eq!(state.doc.oplog_vv(), vv);
    }
}

#[test]
fn the_form_starts_from_the_filled_cells_less_their_total() {
    let mut state = orders(1);
    state.enter_text(Pos::new(5), Pos::new(2), "=SUM(C2:C5)");
    state.handle_command(gestures::select(rect(2, 1, 2, 1)));
    let outcome = state.handle_command(TrameCommand::RequestPivotSource);
    let [TrameEvent::PivotProposed(Some(proposed))] = outcome.display.as_slice() else {
        panic!("a source is proposed: {:?}", outcome.display);
    };
    assert_eq!(proposed.range, rect(0, 0, 4, 2));
    assert_eq!(proposed.grows, SourceGrows::Under);
}

#[test]
fn a_heading_over_the_block_is_no_row_of_titles() {
    let mut state = TrameState::with_peer(PeerId::new(1));
    state.enter_text(Pos::new(0), Pos::new(0), "Orders of 2026");
    for (row, cells) in ORDERS.iter().enumerate() {
        for (col, text) in cells.iter().enumerate() {
            state.enter_text(Pos::from_usize(row + 1), Pos::from_usize(col), *text);
        }
    }
    let outcome = state.handle_command(TrameCommand::RequestPivotSource);
    let [TrameEvent::PivotProposed(Some(proposed))] = outcome.display.as_slice() else {
        panic!("a source is proposed: {:?}", outcome.display);
    };
    assert_eq!(proposed.range, rect(1, 0, 5, 2));
}

#[test]
fn an_edit_of_the_source_reaches_the_table_and_its_readers() {
    let mut state = orders(1);
    by_region(&mut state, at(0, 4));
    state.enter_text(Pos::new(8), Pos::new(0), "=F2*2");
    assert_eq!(state.cell_text(at(8, 0)), "30");
    let outcome = state.enter_text(Pos::new(1), Pos::new(2), "100");
    assert_eq!(state.cell_text(at(1, 5)), "105");
    assert_eq!(state.cell_text(at(8, 0)), "210");
    let repainted = outcome.display.iter().any(|event| match event {
        TrameEvent::DataReset => true,
        TrameEvent::CellsChanged { range, .. } => range.contains(at(1, 5)),
        _ => false,
    });
    assert!(repainted, "the table is drawn again");
}

#[test]
fn each_change_of_the_panel_is_one_step_and_leaves_the_other_settings() {
    let mut state = orders(1);
    let id = by_region(&mut state, at(0, 4));
    let product = column(&state, 1);
    let region = PivotField {
        column: column(&state, 0),
        part: PivotPart::Whole,
    };
    let value = view(&state).values[0].id.clone();
    let writes = [
        PivotWrite::AddField {
            id: id.clone(),
            column: product.clone(),
            area: PivotArea::Columns,
        },
        PivotWrite::OrderField {
            id: id.clone(),
            field: region.clone(),
            order: crate::message::SortOrder::Descending,
        },
        PivotWrite::SetValue {
            id: id.clone(),
            value,
            figure: PivotFigure::Largest,
            share: crate::message::PivotShare::Off,
        },
        PivotWrite::Totals {
            id: id.clone(),
            totals: PivotTotals::Hidden,
        },
        PivotWrite::MoveField {
            id: id.clone(),
            field: PivotField {
                column: product,
                part: PivotPart::Whole,
            },
            area: PivotArea::Rows,
            before: Some(region),
        },
        PivotWrite::Remove { id },
    ];
    let mut states = vec![(views(&state), regions(&state))];
    for change in writes {
        let depth = state.undo_depth();
        write(&mut state, change);
        assert_eq!(state.undo_depth(), depth + 1);
        states.push((views(&state), regions(&state)));
    }
    assert!(views(&state).is_empty());
    while let Some((told, cells)) = states.pop() {
        assert_eq!(views(&state), told);
        assert_eq!(regions(&state), cells);
        if !states.is_empty() {
            state.handle_command(TrameCommand::Undo);
        }
    }
}

#[test]
fn a_moved_field_takes_its_place_with_one_write() {
    let mut state = orders(1);
    let id = by_region(&mut state, at(0, 4));
    let (region, product) = (column(&state, 0), column(&state, 1));
    write(
        &mut state,
        PivotWrite::AddField {
            id: id.clone(),
            column: product.clone(),
            area: PivotArea::Rows,
        },
    );
    let field = |column| PivotField {
        column,
        part: PivotPart::Whole,
    };
    write(
        &mut state,
        PivotWrite::MoveField {
            id,
            field: field(product.clone()),
            area: PivotArea::Rows,
            before: Some(field(region.clone())),
        },
    );
    let rows: Vec<Id<PivotColumn>> = view(&state)
        .rows
        .into_iter()
        .map(|row| row.field.column)
        .collect();
    assert_eq!(rows, [product, region]);
}

#[test]
fn a_column_of_dates_groups_by_month_and_a_column_of_texts_counts() {
    let mut state = orders(1);
    read_in_french(&mut state);
    for (row, text) in [
        "Day",
        "05/01/2026",
        "20/01/2026",
        "01/02/2026",
        "02/02/2026",
    ]
    .iter()
    .enumerate()
    {
        state.enter_text(Pos::from_usize(row), Pos::new(3), *text);
    }
    let source = source(&state, rect(0, 0, 4, 3));
    let place = PivotPlace::At(state.active_sheet.clone(), at(0, 5));
    write(&mut state, PivotWrite::Make { source, place });
    let id = view(&state).id;
    let holds: Vec<ColumnHolds> = view(&state).columns.iter().map(|c| c.holds).collect();
    assert_eq!(
        holds,
        [
            ColumnHolds::Texts,
            ColumnHolds::Texts,
            ColumnHolds::Numbers,
            ColumnHolds::Dates
        ]
    );
    let (day, region) = (column(&state, 3), column(&state, 0));
    write(
        &mut state,
        PivotWrite::AddField {
            id: id.clone(),
            column: day.clone(),
            area: PivotArea::Rows,
        },
    );
    write(&mut state, PivotWrite::AddValue { id, column: region });
    let view = view(&state);
    assert_eq!(view.rows[0].field.part, PivotPart::Month);
    assert_eq!(view.values[0].figure, PivotFigure::Count);
    assert_eq!(state.cell_text(at(1, 6)), "2");
}

/// `PIVOT-036`: what points into a table of one figure reads the same figures
/// once it had two and has one again. With two, no line of figures moves.
// The chart reads through a converter, which the wasm test build links none of.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn what_points_into_a_table_holds_from_one_figure_to_two_and_back() {
    let mut state = by_month();
    let months = [
        ["Sum of Amount", "Day by month", "", ""],
        ["Region", "January", "February", "Total"],
        ["North", "10", "5", "15"],
        ["South", "20", "1", "21"],
        ["Total", "30", "6", "36"],
    ];
    let table = rect(0, 5, 4, 8);
    let words = |state: &TrameState| -> Vec<Vec<String>> {
        let forms = state.shown_forms();
        let text = |at| state.displayed_text(at, &forms);
        let row = |row| {
            table
                .cols()
                .into_iter()
                .map(|col| text(CellPos::new(row, col)))
                .collect()
        };
        table.rows().into_iter().map(row).collect()
    };
    assert_eq!(words(&state), months);
    for (row, formula) in ["=G3", "=SUM(G3:G4)", "=SUM(H3:H4)", "=G2"]
        .into_iter()
        .enumerate()
    {
        state.enter_text(Pos::from_usize(row), Pos::new(12), formula);
    }
    let read = |state: &TrameState| [0, 1, 2, 3].map(|row| state.cell_text(at(row, 12)));
    // A formula reads a month as its number.
    assert_eq!(read(&state), ["10", "30", "6", "1"]);
    // The chart reads the whole table but its totals. A month is a name.
    add_chart(&mut state, rect(0, 5, 3, 7));
    let drawn = chart_values(&mut state);
    let january = ("January".to_owned(), vec![10.0, 20.0]);
    let february = ("February".to_owned(), vec![5.0, 1.0]);
    assert_eq!(drawn, [january, february]);

    let id = view(&state).id;
    let amount = column(&state, 2);
    let of = id.clone();
    write(
        &mut state,
        PivotWrite::AddValue {
            id: of,
            column: amount,
        },
    );
    // The first column of figures keeps its cells, and the second one is new.
    assert_eq!(read(&state)[..2], ["10", "30"]);
    assert_eq!(state.cell_text(at(2, 7)), "10");
    let value = view(&state).values[1].id.clone();
    write(&mut state, PivotWrite::RemoveValue { id, value });
    assert_eq!(words(&state), months);
    assert_eq!(read(&state), ["10", "30", "6", "1"]);
    assert_eq!(chart_values(&mut state), drawn);
}

#[test]
fn a_filter_offers_each_label_and_leaves_one_out() {
    let mut state = orders(1);
    let id = by_region(&mut state, at(0, 4));
    let product = column(&state, 1);
    let labels = |state: &mut TrameState| -> Vec<PivotLabelView> {
        let asked = state.handle_command(TrameCommand::RequestPivotLabels {
            id: id.clone(),
            column: product.clone(),
        });
        match asked.display.as_slice() {
            [TrameEvent::PivotLabels(labels)] => labels.labels.clone(),
            other => panic!("the labels answer: {other:?}"),
        }
    };
    let held = labels(&mut state);
    let texts: Vec<&str> = held.iter().map(|label| label.text.as_str()).collect();
    assert_eq!(texts, ["Milk", "Tea"]);
    write(
        &mut state,
        PivotWrite::Keep {
            id: id.clone(),
            column: product.clone(),
            labels: vec![held[0].label.clone()],
            kept: LabelKept::LeftOut,
        },
    );
    assert_eq!(state.cell_text(at(3, 5)), "30");
    assert_eq!(view(&state).filtered, std::slice::from_ref(&product));
    let kept: Vec<LabelKept> = labels(&mut state).iter().map(|label| label.kept).collect();
    assert_eq!(kept, [LabelKept::LeftOut, LabelKept::Kept]);
    write(
        &mut state,
        PivotWrite::KeepAll {
            id: id.clone(),
            column: product.clone(),
        },
    );
    assert_eq!(regions(&state), BY_REGION);
}

#[test]
fn a_write_over_a_figure_names_the_source_and_changes_nothing() {
    let mut state = orders(1);
    by_region(&mut state, at(0, 4));
    let vv = state.doc.oplog_vv();
    let depth = state.undo_depth();
    let gestures: Vec<gestures::Gesture> = vec![
        gestures::enter(Pos::new(1), Pos::new(5), "7"),
        gestures::paste_text(at(1, 4), "7\t8").into(),
        TrameCommand::SetCellsBatch {
            cells: vec![(at(9, 9), "1".to_owned()), (at(2, 5), "2".to_owned())],
        }
        .into(),
        gestures::merge(rect(2, 4, 2, 5)),
        move_commands(rect(0, 4, 1, 5), at(12, 0), None).into(),
        move_commands(rect(1, 0, 1, 1), at(2, 4), None).into(),
    ];
    for gesture in gestures {
        let outcome = state.act(gesture);
        let Some(TrameRefusal::PivotFigure(Some(origin))) = refusal(&outcome) else {
            panic!("the write is refused: {:?}", outcome.display);
        };
        assert_eq!(origin.range, rect(0, 0, 4, 2));
        assert_eq!(state.doc.oplog_vv(), vv);
    }
    state.handle_command(gestures::select(rect(0, 5, 0, 5)));
    let cleared = state.handle_command(TrameCommand::ClearSelection);
    assert!(refusal(&cleared).is_some());
    assert_eq!(state.undo_depth(), depth);
    assert_eq!(regions(&state), BY_REGION);
}

#[test]
fn a_cell_in_the_way_stops_the_table_and_leaves_with_one_key() {
    let mut state = orders(1);
    state.enter_text(Pos::new(2), Pos::new(5), "a note");
    by_region(&mut state, at(0, 4));
    assert_eq!(
        view(&state).standing,
        PivotStanding::Blocked {
            at: at(2, 5),
            by: PivotBlocker::FilledCell,
            needs: rect(0, 4, 3, 5)
        }
    );
    assert_eq!(state.cell_text(at(2, 5)), "a note");
    state.enter_text(Pos::new(2), Pos::new(5), "");
    assert_eq!(regions(&state), BY_REGION);
}

#[test]
fn the_button_empties_the_cell_in_the_way_as_one_step() {
    let mut state = orders(1);
    state.enter_text(Pos::new(2), Pos::new(5), "a note");
    let id = by_region(&mut state, at(0, 4));
    write(&mut state, PivotWrite::MakeRoom { id: id.clone() });
    assert_eq!(regions(&state), BY_REGION);
    // A second press finds nothing in the way, and empties nothing.
    let stored = stored_cells(&state);
    write(&mut state, PivotWrite::MakeRoom { id });
    assert_eq!(stored_cells(&state), stored);
    state.handle_command(TrameCommand::Undo);
    assert_eq!(state.cell_text(at(2, 5)), "a note");
}

/// A table that loses its last field leaves its corner before
/// the table that counts that corner reads it.
#[test]
fn a_table_with_no_field_left_leaves_no_error_in_another() {
    let mut state = orders(1);
    by_region(&mut state, at(0, 4));
    // Its corner stands on the empty row just inside the wider source.
    let wide = PivotSource {
        grows: SourceGrows::No,
        ..source(&state, rect(0, 0, 5, 2))
    };
    let first = view(&state).id;
    write(
        &mut state,
        PivotWrite::Source {
            id: first,
            source: wide,
        },
    );
    let before = shown(&state, rect(0, 4, 5, 5));
    state.enter_text(Pos::new(6), Pos::new(0), "a note");
    let inner = PivotWrite::Make {
        source: source(&state, rect(0, 0, 4, 2)),
        place: PivotPlace::At(state.active_sheet.clone(), at(5, 0)),
    };
    write(&mut state, inner);
    let added = PivotWrite::AddField {
        id: view(&state).id,
        column: column(&state, 0),
        area: PivotArea::Rows,
    };
    write(&mut state, added);
    assert_ne!(shown(&state, rect(0, 4, 5, 5)), before);
    state.handle_command(TrameCommand::Undo);
    assert_eq!(shown(&state, rect(0, 4, 5, 5)), before);
}

#[test]
fn a_merged_block_in_the_way_is_no_cell_to_empty() {
    let mut state = orders(1);
    select(&mut state, rect(2, 5, 3, 5));
    state.handle_command(TrameCommand::MergeSelection);
    let id = by_region(&mut state, at(0, 4));
    let by = |state: &TrameState| match view(state).standing {
        PivotStanding::Blocked { by, .. } => Some(by),
        _ => None,
    };
    assert_eq!(by(&state), Some(PivotBlocker::MergedCells));
    write(&mut state, PivotWrite::MakeRoom { id });
    assert_eq!(by(&state), Some(PivotBlocker::MergedCells));
}

#[test]
fn a_copy_takes_the_figures_as_values() {
    let mut state = orders(1);
    by_region(&mut state, at(0, 4));
    state.handle_command(gestures::select(rect(0, 4, 3, 5)));
    let ticket = CopyTicket::FIRST;
    let copied = state.handle_command(TrameCommand::CopyRange(ticket));
    let payload = copied.display.into_iter().find_map(|event| match event {
        TrameEvent::Clipboard(_, payload) => Some(payload),
        _ => None,
    });
    state.handle_command(TrameCommand::PasteRange {
        target_row: Pos::new(10),
        target_col: Pos::new(0),
        payload: payload.expect("a copy"),
    });
    assert_eq!(shown(&state, rect(10, 0, 13, 1)), BY_REGION);
    assert_eq!(regions(&state), BY_REGION);
}

#[test]
fn a_find_meets_a_figure_and_a_replace_leaves_it() {
    use ambre_bus::app::find::{FindQuery, FindText};
    let mut state = orders(1);
    by_region(&mut state, at(0, 4));
    let query = || {
        Some(FindQuery {
            text: FindText::new("36".to_owned()).expect("a text to find"),
            options: crate::message::FindOptions::default(),
        })
    };
    let found = state.handle_command(TrameCommand::FindNext {
        query: query(),
        direction: ambre_core::StepDirection::Forward,
    });
    let hit = found.display.iter().any(
        |event| matches!(event, TrameEvent::FindResult { matches, .. } if *matches == [at(3, 5)]),
    );
    assert!(hit, "the figure is found: {:?}", found.display);
    let vv = state.doc.oplog_vv();
    state.handle_command(TrameCommand::ReplaceAll {
        query: query(),
        replacement: "9".to_owned(),
    });
    assert_eq!(state.doc.oplog_vv(), vv);
}

#[test]
fn an_empty_row_among_the_added_ones_keeps_those_under_it() {
    let mut state = orders(1);
    by_region(&mut state, at(0, 4));
    for (row, amount) in [(5, "100"), (6, "1000")] {
        state.enter_text(Pos::new(row), Pos::new(0), "North");
        state.enter_text(Pos::new(row), Pos::new(2), amount);
    }
    assert_eq!(state.cell_text(at(1, 5)), "1115");
    let depth = state.undo_depth();
    state.handle_command(gestures::select(rect(5, 0, 5, 2)));
    let cleared = state.handle_command(TrameCommand::ClearSelection);
    assert_eq!(state.cell_text(at(1, 5)), "1015");
    assert_eq!(
        view(&state).source.map(|source| source.range),
        Some(rect(0, 0, 6, 2))
    );
    assert_eq!(state.undo_depth(), depth + 1);
    // One delta carries the cells and the range.
    let mut peer = orders(1);
    let vv = peer.doc.oplog_vv();
    let all = state.doc.export(loro::ExportMode::updates(&vv));
    peer.apply_remote(&ambre_core::Payload::new(all.expect("an export")));
    assert!(cleared.update.is_some());
    assert_eq!(peer.cell_text(at(1, 5)), "1015");
    state.handle_command(TrameCommand::Undo);
    assert_eq!(state.cell_text(at(1, 5)), "1115");
}

#[test]
fn a_total_typed_among_the_added_rows_ends_the_source() {
    let mut state = orders(1);
    by_region(&mut state, at(0, 4));
    state.enter_text(Pos::new(5), Pos::new(0), "North");
    state.enter_text(Pos::new(5), Pos::new(2), "100");
    assert_eq!(state.cell_text(at(1, 5)), "115");
    state.enter_text(Pos::new(6), Pos::new(2), "=SUM(C2:C6)");
    assert_eq!(state.cell_text(at(1, 5)), "115");
}

#[test]
fn the_table_and_its_source_follow_the_lines() {
    let mut state = orders(1);
    by_region(&mut state, at(0, 4));
    state.insert_line(Pos::<Row>::new(0));
    assert_eq!(shown(&state, rect(1, 4, 4, 5)), BY_REGION);
    state.insert_line(Pos::<crate::Col>::new(1));
    assert_eq!(shown(&state, rect(1, 5, 4, 6)), BY_REGION);
    state.delete_line(Pos::<crate::Col>::new(1));
    state.delete_line(Pos::<Row>::new(1));
    // The row of the titles went, and with it the corner of the table. The
    // first order names the columns now.
    assert_eq!(view(&state).corner, at(1, 4));
    state.handle_command(TrameCommand::Undo);
    assert_eq!(shown(&state, rect(1, 4, 4, 5)), BY_REGION);
}

#[test]
fn a_source_cut_and_pasted_takes_the_settings_along() {
    let mut state = orders(1);
    let id = by_region(&mut state, at(0, 4));
    let product = column(&state, 1);
    write(
        &mut state,
        PivotWrite::Keep {
            id,
            column: product,
            labels: vec![crate::message::PivotLabel::Text("milk".to_owned())],
            kept: LabelKept::LeftOut,
        },
    );
    let before = regions(&state);
    assert_eq!(before[3][1], "30");
    state.act(move_commands(rect(0, 0, 4, 2), at(8, 8), None));
    assert_eq!(state.cell_text(at(8, 8)), "Region");
    assert_eq!(regions(&state), before);
    state.handle_command(TrameCommand::Undo);
    assert_eq!(regions(&state), before);
}

#[test]
fn two_peers_who_set_two_things_keep_both() {
    let mut alice = orders(1);
    let id = by_region(&mut alice, at(0, 4));
    let mut bob = TrameState::with_peer(PeerId::new(2));
    sync(&alice, &mut bob);
    assert_eq!(regions(&bob), BY_REGION);
    let product = column(&alice, 1);
    write(
        &mut alice,
        PivotWrite::AddField {
            id: id.clone(),
            column: product,
            area: PivotArea::Columns,
        },
    );
    let value: Id<PivotValue> = view(&bob).values[0].id.clone();
    write(
        &mut bob,
        PivotWrite::SetValue {
            id,
            value,
            figure: PivotFigure::Largest,
            share: crate::message::PivotShare::Off,
        },
    );
    sync(&alice, &mut bob);
    sync(&bob, &mut alice);
    assert_eq!(view(&alice), view(&bob));
    assert_eq!(view(&alice).across.len(), 1);
    assert_eq!(view(&alice).values[0].figure, PivotFigure::Largest);
    let block = rect(0, 4, 4, 7);
    assert_eq!(shown(&alice, block), shown(&bob, block));
}

#[test]
fn a_long_source_goes_on_at_rest_and_a_copy_waits_for_its_end() {
    let mut state = orders(1);
    // One write makes the lines, and the paste finds them made.
    state.enter_text(Pos::new(4_504), Pos::new(2), "1");
    let rows = "North\t\t1\n".repeat(4_500);
    state.handle_command(gestures::paste_text(at(5, 0), &rows));
    by_region(&mut state, at(0, 4));
    assert!(state.has_pending_work());
    let mut slices = 0;
    while state.has_pending_work() {
        state.resume();
        slices += 1;
    }
    assert!(slices >= 2, "{slices} slices");
    assert_eq!(state.cell_text(at(1, 5)), "4515");
    // The figures of before stay while the next pass runs.
    state.enter_text(Pos::new(1), Pos::new(2), "11");
    assert!(state.has_pending_work());
    assert_eq!(state.cell_text(at(1, 5)), "4515");
    state.handle_command(gestures::select(rect(1, 5, 1, 5)));
    state.enter_text(Pos::new(1), Pos::new(2), "12");
    state.handle_command(TrameCommand::CopyRange(CopyTicket::FIRST));
    assert_eq!(state.cell_text(at(1, 5)), "4517");
}

#[test]
fn a_switch_of_the_sheet_and_back_leaves_the_table_as_it_was() {
    let mut state = orders(1);
    by_region(&mut state, at(0, 4));
    let first = state.active_sheet.clone();
    state.handle_command(TrameCommand::CreateSheet {
        name: sheet("Other"),
    });
    let other = state
        .all_sheet_ids()
        .into_iter()
        .find(|id| *id != first)
        .expect("a second sheet");
    state.handle_command(TrameCommand::ActivateSheet { sheet_id: other });
    assert!(views(&state).is_empty());
    state.enter_text(Pos::new(0), Pos::new(0), "=Sheet1!F4");
    assert_eq!(state.cell_text(at(0, 0)), "36");
    state.handle_command(TrameCommand::ActivateSheet { sheet_id: first });
    assert_eq!(regions(&state), BY_REGION);
}
