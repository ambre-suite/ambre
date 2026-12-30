use ambre_bus::interop::InteropAnswer;
use ambre_core::{Bounded, Weight};
use ambre_xlsx::model::{Content, Value, Workbook};

use super::*;
use crate::logic::pivot::live::tests::{by_month, by_region, orders, read_in_french, select};
use crate::logic::test_support::{at, rect};
use crate::logic::xlsx_tests::{content_at, export_as};
use crate::message::{CellFormat, Decimals, StylePatch, TrameExport};
use crate::{TrameCommand, TrameEvent};

/// The value each cell of `cells` holds on the first sheet of `book`.
fn held<const N: usize>(book: &Workbook, cells: [&str; N]) -> [Value; N] {
    cells.map(|at| match content_at(book, "Sheet1", at) {
        Content::Value(value) => value.clone(),
        other => panic!("{at} holds a value, not {other:?}"),
    })
}

fn text(words: &str) -> Value {
    Value::Text(words.to_owned())
}

/// The rows of the first sheet, as a CSV file writes them.
fn csv(state: &mut TrameState) -> String {
    let asked = TrameCommand::export(TrameExport::Csv {
        sheet_id: None,
        delimiter: None,
        range: None,
    });
    let answer = state.convert(asked);
    let file = answer.display.iter().find_map(|event| match event {
        TrameEvent::Interop(InteropAnswer::ExportReady { file, .. }) => Some(file.data.as_bytes()),
        _ => None,
    });
    String::from_utf8(file.expect("a file").to_vec()).expect("a text")
}

/// `PIVOT-012`: each format holds the titles, the figures and the totals as
/// values, over the style of the cells.
#[test]
fn a_workbook_file_holds_the_figures_of_a_table() {
    let mut state = orders(1);
    select(&mut state, rect(1, 2, 4, 2));
    state.handle_command(TrameCommand::SetCellStyle {
        patch: StylePatch {
            format: Some(CellFormat::Number),
            decimals: Some(Bounded::<Decimals>::new(2)),
            ..StylePatch::default()
        },
    });
    by_region(&mut state, at(0, 4));
    for format in [TrameExport::Xlsx, TrameExport::Ods] {
        let (book, _) = export_as(&mut state, format);
        assert_eq!(
            held(&book, ["E1", "F1", "E2", "F2", "E4", "F4"]),
            [
                text("Region"),
                text("Sum of Amount"),
                text("North"),
                Value::Number(15.0),
                text("Total"),
                Value::Number(36.0),
            ]
        );
        let style = |at: &str| {
            let cell = book.sheets[0].cells.iter().find(|c| c.at.to_string() == at);
            book.styles[cell.expect("a cell").style.slot().to_usize()].clone()
        };
        assert_eq!(style("E1").weight, Weight::Bold);
        assert_eq!(style("F2").format, style("C2").format);
    }
}

/// `PIVOT-038`: both formats hold the name of one figure in the corner, over
/// the labels, with the months of a date across.
#[test]
fn a_file_names_one_figure_in_its_corner() {
    let mut state = by_month();
    for format in [TrameExport::Xlsx, TrameExport::Ods] {
        let (book, _) = export_as(&mut state, format);
        assert_eq!(
            held(&book, ["F1", "G1", "F2", "G2", "H2", "I2", "F3", "G3"]),
            [
                text("Sum of Amount"),
                text("Day by month"),
                text("Region"),
                text("January"),
                text("February"),
                text("Total"),
                text("North"),
                Value::Number(10.0),
            ]
        );
    }
}

/// A file names no reader: its words are in the language of the workbook.
#[test]
fn a_file_speaks_the_language_of_the_workbook() {
    let mut state = orders(1);
    by_region(&mut state, at(0, 4));
    assert!(csv(&mut state).contains("Region,Sum of Amount"));
    read_in_french(&mut state);
    let (book, _) = export_as(&mut state, TrameExport::Xlsx);
    assert_eq!(held(&book, ["F1"]), [text("Somme de Amount")]);
    assert!(csv(&mut state).contains("Region,Somme de Amount"));
}

/// A stopped table leaves its error alone, and the cell in its way stays.
#[test]
fn a_stopped_table_leaves_its_error_in_a_file() {
    let mut state = orders(1);
    state.enter_text(Pos::new(2), Pos::new(5), "a note");
    by_region(&mut state, at(0, 4));
    let (book, _) = export_as(&mut state, TrameExport::Xlsx);
    assert_eq!(
        held(&book, ["E1", "F3"]),
        [
            Value::Error(ambre_xlsx::model::ErrorValue::Spill),
            text("a note")
        ]
    );
    let cells = &book.sheets[0].cells;
    assert!(cells.iter().all(|cell| cell.at.to_string() != "E2"));
}
