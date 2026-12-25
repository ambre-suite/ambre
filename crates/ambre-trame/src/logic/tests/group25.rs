// ambre-trame/src/logic/tests/group25.rs
// TrameState unit tests (group 25).
//
// What a cell too narrow for its value shows (`TRAME-UI-266` to
// `TRAME-UI-258`). The render tests hold how each answer is drawn.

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

/// `TRAME-UI-257`: a text, a boolean, an error and a number in the Text format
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

/// `TRAME-UI-258`: a copy of a cell too narrow for its value gives the value,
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
