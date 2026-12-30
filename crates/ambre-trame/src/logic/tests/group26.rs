// ambre-trame/src/logic/tests/group26.rs
// The date series of a fill (`TRAME-UI-257` to `TRAME-UI-262`).

use super::*;
use crate::message::{CellFormat, CellText, FillMode, SourceForm, StylePatch};

/// A workbook whose column A, or row 1 when `Axis::Row`, holds `values` in
/// `format`.
fn line(axis: Axis, values: &[&str], format: &CellFormat) -> TrameState {
    let mut state = TrameState::new();
    for (i, value) in (0..).zip(values) {
        let cell = axis.cell(i);
        state.enter_text(cell.row, cell.col, (*value).to_owned());
    }
    let last = axis.cell(values.len() as u32 - 1);
    state.handle_command(TrameCommand::SetActiveCell {
        row: Pos::<Row>::new(0),
        col: Pos::<Col>::new(0),
        corner_row: last.row,
        corner_col: last.col,
        extra: vec![],
        kind: crate::SelectionKind::Cells,
    });
    state.handle_command(TrameCommand::SetCellStyle {
        patch: StylePatch {
            format: Some(format.clone()),
            ..StylePatch::default()
        },
    });
    state
}

#[derive(Clone, Copy)]
enum Axis {
    Column,
    Row,
}

impl Axis {
    fn cell(self, i: u32) -> crate::CellPos {
        match self {
            Self::Column => at(i, 0),
            Self::Row => at(0, i),
        }
    }
}

/// The serial of an ISO date.
fn serial(iso: &str) -> String {
    ambre_client_core::NumberForms::NEUTRAL
        .typed_date(iso)
        .and_then(crate::logic::locale::day_serial)
        .expect("a date")
        .get()
        .to_string()
}

/// Fill `sources` from cells `first..` of the axis over `0..len`, and read
/// the whole line back as it is shown.
fn filled(axis: Axis, sources: &[&str], len: u32, mode: FillMode) -> Vec<String> {
    let serials: Vec<String> = sources.iter().map(|s| serial(s)).collect();
    let texts: Vec<&str> = serials.iter().map(String::as_str).collect();
    let mut state = line(axis, &texts, &CellFormat::Date);
    extend(&mut state, axis, sources.len() as u32, len, mode);
    (0..len)
        .map(|i| {
            let cell = axis.cell(i);
            read_cell(&mut state, cell.row.get(), cell.col.get())
        })
        .collect()
}

fn extend(state: &mut TrameState, axis: Axis, sources: u32, len: u32, mode: FillMode) {
    let sheet_id = state.active_sheet.clone();
    state.handle_command(TrameCommand::FillRange {
        sheet_id,
        src: crate::CellRect::spanning(at(0, 0), axis.cell(sources - 1)),
        dest: crate::CellRect::spanning(at(0, 0), axis.cell(len - 1)),
        mode,
    });
}

/// `TRAME-UI-257`: one date goes on by the day, over the end of a month and
/// of a year, down and to the right.
#[test]
fn one_date_fills_by_the_day() {
    for axis in [Axis::Column, Axis::Row] {
        assert_eq!(
            filled(axis, &["2027-12-30"], 4, FillMode::Auto),
            ["2027-12-30", "2027-12-31", "2028-01-01", "2028-01-02"]
        );
    }
}

/// `TRAME-UI-257`, `TRAME-UI-258`: a fill upwards or to the left goes back
/// in time.
#[test]
fn a_date_fills_backwards() {
    for (sources, before) in [
        (vec!["2028-03-01"], ["2028-02-28", "2028-02-29"]),
        (
            vec!["2028-03-31", "2028-04-30"],
            ["2028-01-31", "2028-02-29"],
        ),
    ] {
        for axis in [Axis::Column, Axis::Row] {
            let mut state = TrameState::new();
            for (i, date) in (2..).zip(&sources) {
                let cell = axis.cell(i);
                state.write_cell(cell, &CellText::<SourceForm>::new(serial(date)));
                state.format_typed(cell, &crate::logic::locale::TypedFormat::Date);
            }
            let last = axis.cell(1 + sources.len() as u32);
            let sheet_id = state.active_sheet.clone();
            state.handle_command(TrameCommand::FillRange {
                sheet_id,
                src: crate::CellRect::spanning(axis.cell(2), last),
                dest: crate::CellRect::spanning(at(0, 0), last),
                mode: FillMode::Auto,
            });
            let read = [0, 1].map(|i| {
                let cell = axis.cell(i);
                read_cell(&mut state, cell.row.get(), cell.col.get())
            });
            assert_eq!(read, before, "{sources:?}");
        }
    }
}

/// `TRAME-UI-258`: several dates go on by their own step, in days, in
/// months or in years. Dates on no constant step repeat.
#[test]
fn dates_fill_by_their_step() {
    for (sources, next) in [
        (
            vec!["2026-01-05", "2026-01-12"],
            ["2026-01-19", "2026-01-26"],
        ),
        (
            vec!["2026-01-12", "2026-01-05"],
            ["2025-12-29", "2025-12-22"],
        ),
        (
            vec!["2026-01-15", "2026-02-15"],
            ["2026-03-15", "2026-04-15"],
        ),
        (
            vec!["2026-02-15", "2026-01-15"],
            ["2025-12-15", "2025-11-15"],
        ),
        (
            vec!["2026-01-01", "2026-04-01"],
            ["2026-07-01", "2026-10-01"],
        ),
        (
            vec!["2024-02-29", "2025-02-28"],
            ["2026-02-28", "2027-02-28"],
        ),
        (
            vec!["2026-05-08", "2027-05-08"],
            ["2028-05-08", "2029-05-08"],
        ),
        (
            vec!["2026-01-01", "2026-02-01", "2026-03-01"],
            ["2026-04-01", "2026-05-01"],
        ),
        (
            vec!["2026-01-30", "2026-02-01", "2026-02-03"],
            ["2026-02-05", "2026-02-07"],
        ),
        (
            vec!["2026-01-05", "2026-01-05"],
            ["2026-01-05", "2026-01-05"],
        ),
        (
            vec!["2026-01-01", "2026-02-01", "2026-02-09"],
            ["2026-01-01", "2026-02-01"],
        ),
    ] {
        let from = sources.len();
        let read = filled(Axis::Column, &sources, from as u32 + 2, FillMode::Auto);
        assert_eq!(read[from..], next, "{sources:?}");
    }
}

/// `TRAME-UI-259`: a monthly series aims at the latest day of its sources. A
/// short month takes its last day, and the next long one is not shortened.
#[test]
fn a_monthly_series_keeps_its_day_past_a_short_month() {
    for (sources, next) in [
        (
            vec!["2026-01-31", "2026-02-28"],
            ["2026-03-31", "2026-04-30", "2026-05-31"],
        ),
        (
            vec!["2026-12-30", "2027-01-30"],
            ["2027-02-28", "2027-03-30", "2027-04-30"],
        ),
        (
            vec!["2024-02-29", "2025-02-28"],
            ["2026-02-28", "2027-02-28", "2028-02-29"],
        ),
    ] {
        let read = filled(Axis::Column, &sources, 5, FillMode::Auto);
        assert_eq!(read[2..], next, "{sources:?}");
    }
}

/// `TRAME-UI-260`: the modifier copies what the fill would extend, one date
/// as well as several values.
#[test]
fn the_modifier_copies_a_series() {
    assert_eq!(
        filled(Axis::Column, &["2026-01-31"], 3, FillMode::Inverted),
        ["2026-01-31"; 3]
    );
    assert_eq!(
        filled(
            Axis::Column,
            &["2026-01-31", "2026-02-28"],
            4,
            FillMode::Inverted
        ),
        ["2026-01-31", "2026-02-28", "2026-01-31", "2026-02-28"]
    );
}

/// `TRAME-UI-261`: one number the sheet shows as no date is copied, whatever
/// its size, and so is a text that reads like one.
#[test]
fn a_number_that_is_no_date_is_copied() {
    for (value, format) in [
        ("46000", CellFormat::General),
        ("46000", CellFormat::Number),
        ("0.5", CellFormat::Time),
        ("0.5", CellFormat::Custom("h:mm".to_owned())),
        ("5", CellFormat::Custom("0.0".to_owned())),
        ("'2026-01-31", CellFormat::Text),
    ] {
        let mut state = line(Axis::Column, &[value], &format);
        extend(&mut state, Axis::Column, 1, 2, FillMode::Auto);
        let copied = state.cell_raw(at(1, 0));
        assert_eq!(copied.as_str(), value, "{format:?}");
    }
}

/// `TRAME-UI-262`: a filled date takes the format of its source, and keeps
/// its time of day.
#[test]
fn a_filled_date_keeps_its_format_and_its_time() {
    let format = CellFormat::Custom("dd/mm/yyyy hh:mm".to_owned());
    let noon = |iso: &str| format!("{}.5", serial(iso));
    let (first, second) = (noon("2026-01-31"), noon("2026-02-28"));
    let mut state = line(Axis::Column, &[&first, &second], &format);
    extend(&mut state, Axis::Column, 2, 4, FillMode::Auto);
    assert_eq!(read_cell(&mut state, 2, 0), "31/03/2026 12:00");
    assert_eq!(read_cell(&mut state, 3, 0), "30/04/2026 12:00");
    let mut state = line(Axis::Column, &[&first], &format);
    extend(&mut state, Axis::Column, 1, 2, FillMode::Auto);
    assert_eq!(read_cell(&mut state, 1, 0), "01/02/2026 12:00");
}

/// `TRAME-UI-257`: a serial past any calendar extends with no overflow.
#[test]
fn a_date_past_any_calendar_overflows_nothing() {
    let mut state = line(Axis::Column, &["1e300", "1.5e300"], &CellFormat::Date);
    extend(&mut state, Axis::Column, 2, 3, FillMode::Auto);
    assert!(state.cell_raw(at(2, 0)).as_str().starts_with('2'));
}
