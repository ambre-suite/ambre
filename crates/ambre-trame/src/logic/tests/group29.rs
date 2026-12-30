//! A text means one thing whatever way it enters a cell (`TRAME-445` to
//! `TRAME-455`).

use super::*;
use crate::logic::test_support::at;
use crate::message::{CellFormat, CsvImport};
use ambre_client_core::{DocumentLocale, NumberConvention, ReaderLocale};

/// A workbook of `document`, read and typed by a reader of `own`.
fn sheet(own: &str, document: &str) -> TrameState {
    let mut state = TrameState::new();
    let locale = |tag| DocumentLocale::parse(tag).unwrap();
    state.handle_command(TrameCommand::SetDocumentLocale {
        locale: locale(document),
    });
    state.handle_command(TrameCommand::SetReaderLocale {
        reader: ReaderLocale {
            own: locale(own),
            convention: NumberConvention::TypeMine,
        },
    });
    state
}

fn type_in(state: &mut TrameState, row: u32, text: &str) {
    state.enter_text(Pos::<Row>::new(row), Pos::<Col>::new(0), text.to_owned());
}

/// What the cell of `row` stores, and what it shows.
fn read(state: &mut TrameState, row: u32) -> (String, String) {
    let stored = state.cell_raw(at(row, 0)).into_string();
    (stored, read_cell(state, row, 0))
}

fn give_format(state: &mut TrameState, row: u32, format: CellFormat) {
    state.handle_command(crate::logic::gestures::select(crate::CellRect::cell(at(
        row, 0,
    ))));
    state.handle_command(TrameCommand::SetCellStyle {
        patch: crate::StylePatch {
            format: Some(format),
            ..Default::default()
        },
    });
}

const TEXTS: [&str; 7] = ["2026-01-10", "12.5%", "$9.90", "(5)", "18:00", "007", "3/4"];

/// `TRAME-445`: a text stores and shows the same thing in each way in. It is
/// typed, filled over a selection, pasted from another program or read from a
/// CSV file.
#[test]
fn the_four_ways_in_read_a_text_alike() {
    let mut typed = sheet("en", "en-US");
    for (row, text) in (0..).zip(TEXTS) {
        type_in(&mut typed, row, text);
    }
    let mut filled = sheet("en", "en-US");
    for (row, text) in (0..).zip(TEXTS) {
        filled.handle_command(TrameCommand::SetCellsBatch {
            cells: vec![(at(row, 0), text.to_owned())],
        });
    }
    let mut pasted = sheet("en", "en-US");
    pasted.handle_command(crate::logic::gestures::select(crate::CellRect::cell(at(
        0, 0,
    ))));
    pasted.paste_plain(TEXTS.join("\n"));
    let mut imported = sheet("en", "en-US");
    imported.convert(TrameCommand::import_csv(CsvImport {
        data: ambre_core::Payload::new(TEXTS.join("\n").into_bytes()),
        delimiter: crate::message::CsvDelimiter::new(b';').ok(),
        header: crate::HeaderRow::Absent,
        target_sheet_id: None,
        start_row: Pos::<Row>::ZERO,
        start_col: Pos::<Col>::ZERO,
    }));
    let expected = [
        ("46032", "1/10/2026"),
        ("0.125", "12.5%"),
        ("9.90", "$9.90"),
        ("-5", "-5"),
        ("0.75", "18:00:00"),
        ("'007", "007"),
        ("3/4", "3/4"),
    ];
    for (row, (stored, shown)) in (0..).zip(expected) {
        let expected = (stored.to_owned(), shown.to_owned());
        for state in [&mut typed, &mut filled, &mut pasted, &mut imported] {
            assert_eq!(read(state, row), expected);
        }
    }
}

/// `TRAME-453`: a cell in General takes the format of what it read, and a cell
/// with a format of its own keeps it. One in the Text format takes the text.
#[test]
fn a_general_cell_takes_the_format_of_what_it_read() {
    let mut state = sheet("fr", "fr-FR");
    type_in(&mut state, 0, "9,90 \u{20ac}");
    assert_eq!(
        read(&mut state, 0),
        ("9.90".to_owned(), "9,90\u{a0}\u{20ac}".to_owned())
    );
    let style = &state.styles[&at(0, 0)];
    assert_eq!(style.currency.as_ref().map(|c| c.as_str()), Some("EUR"));
    give_format(&mut state, 1, CellFormat::Number);
    type_in(&mut state, 1, "12,5 %");
    assert_eq!(read(&mut state, 1).0, "0.125");
    assert_eq!(state.styles[&at(1, 0)].format, CellFormat::Number);
    give_format(&mut state, 2, CellFormat::Text);
    for text in ["10/01/2026", "3,5", "007"] {
        type_in(&mut state, 2, text);
        assert_eq!(read(&mut state, 2), (text.to_owned(), text.to_owned()));
        assert_eq!(read_raw(&mut state, 2, 0), text, "and types it again");
    }
}

/// `TRAME-453`: the value and its format are one undo step.
#[test]
fn an_undo_takes_the_value_and_its_format() {
    let mut state = sheet("en", "en-US");
    type_in(&mut state, 0, "kept");
    type_in(&mut state, 0, "12%");
    state.handle_command(TrameCommand::Undo);
    assert_eq!(read(&mut state, 0).1, "kept");
    let format = state.styles.get(&at(0, 0)).map(|style| &style.format);
    assert!(format.is_none_or(|format| *format == CellFormat::General));
}

/// `TRAME-454`: a code keeps its digits, and is no number to a formula.
#[test]
fn a_code_keeps_its_digits() {
    let mut state = sheet("en", "en-US");
    for (row, text) in (0..).zip(["007", "1234567890123456", "1-2", "Jan 5"]) {
        type_in(&mut state, row, text);
        assert_eq!(read(&mut state, row).1, text);
    }
    type_in(&mut state, 5, "=ISNUMBER(A1)");
    assert_eq!(read(&mut state, 5).1, "false");
}

/// `TRAME-455`: the edit bar shows a date, a time and a percentage as they are
/// typed, and a commit of it changes nothing. A value no such text gives back
/// shows as the number it is.
#[test]
fn the_edit_bar_types_the_value_again() {
    let mut state = sheet("fr", "en-US");
    for (row, (typed, bar)) in (0..).zip([
        ("2026-01-10", "10/01/2026"),
        ("12,5%", "12,5%"),
        ("18:30", "18:30:00"),
        ("$9.90", "9,90"),
    ]) {
        type_in(&mut state, row, typed);
        let before = read(&mut state, row);
        assert_eq!(read_raw(&mut state, row, 0), bar);
        type_in(&mut state, row, bar);
        assert_eq!(read(&mut state, row), before, "{typed}");
    }
    give_format(&mut state, 5, CellFormat::Date);
    type_in(&mut state, 5, "46032,25");
    assert_eq!(read_raw(&mut state, 5, 0), "46032,25");
}
