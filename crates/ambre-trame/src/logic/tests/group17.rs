// ambre-trame/src/logic/tests/group17.rs
// TrameState unit tests (group 17): the grouping of a number's whole part,
// and the decimal steps on a number in General
// (`ambre-spec-trame-number-formats.md`).

use super::*;
use crate::logic::document::schema::{SheetContainer, SheetRoot};
use crate::message::Grouping;
use crate::{CellFormat, DecimalsStep, StylePatch};
use ambre_client_core::{DocumentLocale, NumberConvention, ReaderLocale};
use loro::LoroValue;

fn select(state: &mut TrameState, r1: u32, c1: u32, r2: u32, c2: u32) {
    state.handle_command(TrameCommand::SetActiveCell {
        row: Pos::<Row>::new(r2),
        col: Pos::<Col>::new(c2),
        corner_row: Pos::<Row>::new(r1),
        corner_col: Pos::<Col>::new(c1),
        extra: vec![],
        kind: crate::SelectionKind::Cells,
    });
}

fn set(state: &mut TrameState, row: u32, col: u32, text: &str) {
    state.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(row),
        col: Pos::<Col>::new(col),
        text: text.to_owned(),
    });
}

fn style(state: &mut TrameState, patch: StylePatch) -> TrameOutcome {
    state.handle_command(TrameCommand::SetCellStyle { patch })
}

fn set_locale(state: &mut TrameState, tag: &str) {
    state.handle_command(TrameCommand::SetDocumentLocale {
        locale: DocumentLocale::parse(tag).unwrap(),
    });
}

fn set_reader(state: &mut TrameState, own: &str, convention: NumberConvention) {
    state.handle_command(TrameCommand::SetReaderLocale {
        reader: ReaderLocale {
            own: DocumentLocale::parse(own).unwrap(),
            convention,
        },
    });
}

fn grouped() -> StylePatch {
    StylePatch {
        grouping: Some(Grouping::Grouped),
        ..Default::default()
    }
}

fn format(family: CellFormat) -> StylePatch {
    StylePatch {
        format: Some(family),
        ..Default::default()
    }
}

fn cells(state: &TrameState) -> LoroValue {
    state
        .doc
        .get_map(SheetContainer::of(SheetRoot::Cells, &default_sheet()).as_str())
        .get_deep_value()
}

/// The format family and the decimals the active cell reports.
fn active_style(state: &TrameState) -> crate::CellStyle {
    match state.style_state_event() {
        TrameEvent::StyleApplied { style, .. } => style,
        other => panic!("a style state: {other:?}"),
    }
}

/// `TRAME-329`: a grouped number takes the group mark of the reader's
/// forms. English groups with a comma, French with a narrow no-break
/// space. Under `AllMine` the reader's own mark wins over the workbook's.
#[test]
fn a_grouped_number_takes_the_group_mark_of_the_readers_forms() {
    let mut state = TrameState::new();
    set_locale(&mut state, "en");
    set(&mut state, 0, 0, "1234567.891");
    select(&mut state, 0, 0, 0, 0);
    style(&mut state, format(CellFormat::Number));
    assert_eq!(read_cell(&mut state, 0, 0), "1234567.89");
    style(&mut state, grouped());
    assert_eq!(read_cell(&mut state, 0, 0), "1,234,567.89");
    set_locale(&mut state, "fr");
    assert_eq!(read_cell(&mut state, 0, 0), "1\u{202f}234\u{202f}567,89");
    set_locale(&mut state, "en");
    set_reader(&mut state, "fr", NumberConvention::AllMine);
    assert_eq!(read_cell(&mut state, 0, 0), "1\u{202f}234\u{202f}567,89");
    // The mark is the forms', never the cell's.
    assert_eq!(state.cell_raw(at(0, 0)).into_string(), "1234567.891");
}

/// `TRAME-329`: a percent groups when asked, a currency stops grouping when
/// asked, and a currency that names no grouping groups as it always drew.
#[test]
fn each_grouping_family_honours_its_grouping() {
    let mut state = TrameState::new();
    set_locale(&mut state, "en");
    set(&mut state, 0, 0, "1234.5");
    select(&mut state, 0, 0, 0, 0);
    style(&mut state, format(CellFormat::Currency));
    assert_eq!(read_cell(&mut state, 0, 0), "\u{20ac}1,234.50");
    style(
        &mut state,
        StylePatch {
            grouping: Some(Grouping::Ungrouped),
            ..Default::default()
        },
    );
    assert_eq!(read_cell(&mut state, 0, 0), "\u{20ac}1234.50");
    style(&mut state, format(CellFormat::Percent));
    style(&mut state, grouped());
    assert_eq!(read_cell(&mut state, 0, 0), "123,450%");
}

/// `TRAME-330`: grouping a number moves neither the engine's result nor
/// the text the document stores.
#[test]
fn grouping_keeps_the_computed_value() {
    let mut state = TrameState::new();
    set_locale(&mut state, "en");
    set(&mut state, 0, 0, "=1000*1234.5");
    select(&mut state, 0, 0, 0, 0);
    style(&mut state, format(CellFormat::Number));
    let id = state.active_cell_id(at(0, 0));
    let value = format!("{:?}", state.engine.evaluated_value(id));
    let before = cells(&state);
    style(&mut state, grouped());
    assert_eq!(read_cell(&mut state, 0, 0), "1,234,500.00");
    assert_eq!(format!("{:?}", state.engine.evaluated_value(id)), value);
    assert_eq!(cells(&state), before);
}

/// `TRAME-331`: the grouping sets each selected cell whose family groups,
/// and leaves a date, a text and a word in General alone.
#[test]
fn the_grouping_sets_each_cell_whose_family_groups() {
    let mut state = TrameState::new();
    set_locale(&mut state, "en");
    for (col, text) in ["12345", "46294", "12345", "a word"].iter().enumerate() {
        set(&mut state, 0, col as u32, text);
    }
    select(&mut state, 0, 0, 0, 0);
    style(&mut state, format(CellFormat::Number));
    select(&mut state, 0, 1, 0, 1);
    style(&mut state, format(CellFormat::Date));
    select(&mut state, 0, 2, 0, 2);
    style(&mut state, format(CellFormat::Text));
    select(&mut state, 0, 0, 0, 3);
    style(&mut state, grouped());
    assert_eq!(read_cell(&mut state, 0, 0), "12,345.00");
    assert_eq!(read_cell(&mut state, 0, 1), "9/29/2026");
    assert_eq!(read_cell(&mut state, 0, 2), "12345");
    assert_eq!(read_cell(&mut state, 0, 3), "a word");
    select(&mut state, 0, 3, 0, 3);
    assert_eq!(active_style(&state).format, CellFormat::General);
    // Ungrouping flips the cell back, one more restyle.
    select(&mut state, 0, 0, 0, 0);
    style(
        &mut state,
        StylePatch {
            grouping: Some(Grouping::Ungrouped),
            ..Default::default()
        },
    );
    assert_eq!(read_cell(&mut state, 0, 0), "12345.00");
}

/// `TRAME-332`: a decimal step on a number in General turns it to Number
/// with the places the value shows, then steps. A grouping does the same.
#[test]
fn a_step_on_a_number_in_general_turns_it_to_number() {
    let mut state = TrameState::new();
    set_locale(&mut state, "en");
    set(&mut state, 0, 0, "3.14159");
    set(&mut state, 1, 0, "3.14159");
    set(&mut state, 2, 0, "1234.5");
    set(&mut state, 3, 0, "42");
    select(&mut state, 0, 0, 0, 0);
    style(
        &mut state,
        StylePatch {
            decimals_step: Some(DecimalsStep::MORE),
            ..Default::default()
        },
    );
    assert_eq!(read_cell(&mut state, 0, 0), "3.141590");
    assert_eq!(active_style(&state).format, CellFormat::Number);
    select(&mut state, 1, 0, 1, 0);
    style(
        &mut state,
        StylePatch {
            decimals_step: Some(DecimalsStep::FEWER),
            ..Default::default()
        },
    );
    assert_eq!(read_cell(&mut state, 1, 0), "3.1416");
    select(&mut state, 2, 0, 2, 0);
    style(&mut state, grouped());
    assert_eq!(read_cell(&mut state, 2, 0), "1,234.5");
    select(&mut state, 3, 0, 3, 0);
    style(
        &mut state,
        StylePatch {
            decimals_step: Some(DecimalsStep::FEWER),
            ..Default::default()
        },
    );
    assert_eq!(read_cell(&mut state, 3, 0), "42");
    assert_eq!(active_style(&state).format, CellFormat::Number);
}

/// `TRAME-332`: a step on a word in General leaves the cell in General,
/// and so does a step on an empty cell. Neither shows a number.
#[test]
fn a_step_on_no_number_in_general_leaves_it_alone() {
    let mut state = TrameState::new();
    set(&mut state, 0, 0, "a word");
    select(&mut state, 0, 0, 0, 1);
    style(
        &mut state,
        StylePatch {
            decimals_step: Some(DecimalsStep::MORE),
            grouping: Some(Grouping::Grouped),
            ..Default::default()
        },
    );
    assert_eq!(active_style(&state).format, CellFormat::General);
    select(&mut state, 0, 0, 0, 0);
    assert_eq!(active_style(&state).format, CellFormat::General);
    assert_eq!(read_cell(&mut state, 0, 0), "a word");
}
