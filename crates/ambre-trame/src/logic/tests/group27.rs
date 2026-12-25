// ambre-trame/src/logic/tests/group27.rs
// TrameState unit tests (group 27).
//
// What a cell too narrow for its value shows (`TRAME-UI-266` to
// `TRAME-UI-269`). The render tests hold how each answer is drawn.

use super::*;
use crate::message::{CellFormat, Overwide, StylePatch};

/// A sheet whose A1 holds `text` in `format`.
fn cell_in(text: &str, format: CellFormat) -> TrameState {
    let mut state = TrameState::new();
    state.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::ZERO,
        col: Pos::<Col>::ZERO,
        text: text.to_owned(),
    });
    state.handle_command(TrameCommand::SetCellStyle {
        patch: StylePatch {
            format: Some(format),
            ..Default::default()
        },
    });
    state
}

/// `TRAME-UI-266`, `TRAME-UI-267`: a number in a format that names its digits
/// shows marks, and one in General rounds first.
#[test]
fn a_number_is_marked_and_a_general_one_rounds() {
    for format in [
        CellFormat::Number,
        CellFormat::Currency,
        CellFormat::Percent,
        CellFormat::Scientific,
        CellFormat::Fraction,
        CellFormat::Date,
        CellFormat::Time,
        CellFormat::Custom("yyyy".to_owned()),
    ] {
        let mut state = cell_in("45000.25", format.clone());
        assert_eq!(
            read_display(&mut state, 0, 0).overwide,
            Overwide::Marks,
            "{format:?}"
        );
    }
    let mut state = cell_in("=1/3", CellFormat::General);
    assert_eq!(read_display(&mut state, 0, 0).overwide, Overwide::Round);
}

/// `TRAME-UI-268`: a text, a boolean, an error and a number in the Text format
/// are cut as text, whatever the format of the cell.
#[test]
fn a_word_a_boolean_and_an_error_show_no_mark() {
    for text in ["Revenue", "=1=1", "=1/0", "=\"12\"&\"a\"", ""] {
        for format in [CellFormat::General, CellFormat::Currency] {
            let mut state = cell_in(text, format);
            assert_eq!(
                read_display(&mut state, 0, 0).overwide,
                Overwide::Cut,
                "{text:?}"
            );
        }
    }
    let mut state = cell_in("0033123456789", CellFormat::Text);
    assert_eq!(read_display(&mut state, 0, 0).overwide, Overwide::Cut);
}

/// `TRAME-UI-269`: a copy of a cell too narrow for its value gives the value,
/// and the formula bar text stays whole.
#[test]
fn a_copy_of_a_marked_cell_gives_its_value() {
    let mut state = cell_in("1234567.891", CellFormat::Currency);
    state.handle_command(TrameCommand::ResizeCol {
        version: ambre_core::Seq::nth(1),
        sheet_id: default_sheet(),
        col: Pos::<Col>::ZERO,
        width: ambre_core::Px::<ambre_core::Doc>::new(24.0),
    });
    assert_eq!(read_raw(&mut state, 0, 0), "1234567.891");
    let out = state.handle_command(TrameCommand::CopyRange(ambre_bus::CopyTicket::FIRST));
    let TrameEvent::Clipboard(_, payload) = &out.display[0] else {
        panic!("expected a Clipboard event");
    };
    assert_eq!(payload.to_tsv(), "1234567.891");
    assert_eq!(
        payload.to_html(),
        "<table><tr><td>1234567.891</td></tr></table>"
    );
}

/// `TRAME-379`: a number the calendar holds no day for shows marks under a
/// date, whatever the width, and the cell keeps its value.
#[test]
fn a_number_past_the_calendar_shows_marks_under_a_date() {
    let formats = [
        CellFormat::Date,
        CellFormat::Custom("dd/mm/yyyy".to_owned()),
    ];
    for format in formats {
        for text in ["1e300", "-1e300", "9e18", "2958466", "-693594"] {
            let mut state = cell_in(text, format.clone());
            let shown = read_display(&mut state, 0, 0).text;
            assert!(
                !shown.is_empty() && shown.chars().all(|c| c == '#'),
                "{text} under {format:?} shows {shown:?}"
            );
            assert_eq!(read_raw(&mut state, 0, 0), text);
        }
        let mut state = cell_in("2958465", format.clone());
        let last = read_display(&mut state, 0, 0).text;
        assert!(last.contains("9999") && last.contains("31"), "{last:?}");
    }
}

/// `TRAME-380`: a date function given a day, a month or a year the calendar
/// does not hold answers `#NUM!`.
#[test]
fn a_date_function_past_the_calendar_answers_num() {
    for formula in [
        "=YEAR(10^300)",
        "=MONTH(-(10^300))",
        "=DAY(2958466)",
        "=EDATE(10^300,1)",
        "=EDATE(45000,10^300)",
        "=EDATE(2958465,1)",
        "=EOMONTH(45000,-(10^300))",
        "=DATE(10^300,1,1)",
        "=DATE(2024,10^300,1)",
        "=DATE(2024,1,-(10^300))",
    ] {
        let mut state = cell_in(formula, CellFormat::General);
        assert_eq!(read_cell(&mut state, 0, 0), "#NUM!", "{formula}");
    }
    let mut state = cell_in("=EDATE(DATE(2024,1,31),1)", CellFormat::General);
    assert_eq!(read_cell(&mut state, 0, 0), "45351");
}
