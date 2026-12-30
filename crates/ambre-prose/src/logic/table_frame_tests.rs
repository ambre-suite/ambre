use ambre_core::{PrintLength, Pt};

use super::*;
use crate::logic::outcome::{block_id, tree_id};
use crate::logic::tables::tests::{cell_at, document_with_table, texts, the_table};
use crate::message::{ProseCommand, ProseEvent, ProseRefusal, TablePlace, TableValue};

fn refusal(outcome: &ProseOutcome) -> Option<ProseRefusal> {
    outcome.display.iter().find_map(|event| match event {
        ProseEvent::Error(error) => Some(error.reason.clone()),
        _ => None,
    })
}

fn widths(state: &ProseState, table: TreeID) -> Vec<f32> {
    state
        .column_widths(&table)
        .into_iter()
        .map(PrintLength::get)
        .collect()
}

fn header_rows(state: &ProseState, table: TreeID) -> u32 {
    document::header_rows(&document::blocks(state.document()), &table).get()
}

/// A table width scales every column to it, each keeping its share
/// (`PROSE-FEAT-419`).
#[test]
fn a_table_width_scales_every_column_and_keeps_its_share() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 1, 2);
    state.handle_command(ProseCommand::ResizeTableCol {
        table_id: block_id(table),
        col_index: ambre_core::index::Pos::new(1),
        width: PrintLength::<Pt>::new(216.0),
    });
    state.handle_command(ProseCommand::SetTableWidth {
        table_id: block_id(table),
        width: Some(PrintLength::<Pt>::new(144.0)),
    });
    assert_eq!(widths(&state, table), vec![36.0, 108.0]);
}

/// Full width fills the text column (`PROSE-FEAT-420`).
#[test]
fn full_width_fills_the_text_column() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 1, 3);
    state.handle_command(ProseCommand::SetTableWidth {
        table_id: block_id(table),
        width: None,
    });
    let column = state.text_column(&table).get();
    let sum: f32 = widths(&state, table).iter().sum();
    assert!((sum - column).abs() < 0.01, "{sum} against {column}");
}

/// A table on a page that lies on its side fills that page, new or resized
/// (`PROSE-FEAT-420`, `PROSE-FEAT-438`).
#[test]
fn a_table_fills_the_text_column_of_its_section() {
    use crate::message::{BlockInit, PageEdit, SectionEdit};
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 1, 3);
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(block_id(table)),
        init: BlockInit::SectionBreak,
        style_id: None,
    });
    let opened = state.sections()[1].opened_by.expect("a break");
    state.handle_command(ProseCommand::SetSection {
        block_id: block_id(opened),
        edit: SectionEdit::Page(PageEdit::Sheet {
            width: PrintLength::new(297.0),
            height: PrintLength::new(210.0),
        }),
    });
    state.handle_command(ProseCommand::PickTable {
        after_id: block_id(opened),
        rows: ambre_core::index::Len::new(1),
        cols: ambre_core::index::Len::new(2),
    });
    let place = state
        .root_blocks()
        .iter()
        .position(|id| *id == block_id(opened));
    let wide = tree_id(state.root_blocks()[place.expect("the break") + 1]);
    let sum = |state: &ProseState, table: TreeID| widths(state, table).iter().sum::<f32>();
    let column = PrintLength::<ambre_core::Mm>::new(257.0)
        .in_unit::<Pt>()
        .get();
    assert!((sum(&state, wide) - column).abs() < 0.1);
    for id in [table, wide] {
        state.handle_command(ProseCommand::SetTableWidth {
            table_id: block_id(id),
            width: None,
        });
    }
    let narrow = PrintLength::<ambre_core::Mm>::new(170.0)
        .in_unit::<Pt>()
        .get();
    assert!((sum(&state, wide) - column).abs() < 0.1);
    assert!((sum(&state, table) - narrow).abs() < 0.1);
}

/// A width past the text column is refused, keeps the stored widths and
/// names the widest width (`PROSE-FEAT-422`).
#[test]
fn a_width_past_the_text_column_is_refused() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 1, 2);
    let before = widths(&state, table);
    let widest = state.text_column(&table);
    let asked = PrintLength::<Pt>::new(widest.get() + 10.0);
    let outcome = state.handle_command(ProseCommand::SetTableWidth {
        table_id: block_id(table),
        width: Some(asked),
    });
    assert_eq!(
        refusal(&outcome),
        Some(ProseRefusal::BadTableValue(TableValue::TableWidth {
            asked,
            widest
        }))
    );
    assert!(outcome.update.is_none());
    assert_eq!(widths(&state, table), before);
}

/// A place stores the table at the left, the centre or the right
/// (`PROSE-FEAT-421`), and changes no width (`PROSE-FEAT-423`).
#[test]
fn a_place_is_stored_and_moves_no_width() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 1, 2);
    let before = widths(&state, table);
    assert_eq!(
        document::table_place(&document::blocks(state.document()), &table),
        TablePlace::Left
    );
    for place in [TablePlace::Centre, TablePlace::Right, TablePlace::Left] {
        state.handle_command(ProseCommand::SetTablePlace {
            table_id: block_id(table),
            place,
        });
        assert_eq!(
            document::table_place(&document::blocks(state.document()), &table),
            place
        );
    }
    assert_eq!(widths(&state, table), before);
}

fn repeat(state: &mut ProseState, table: TreeID, through: u32) -> ProseOutcome {
    state.handle_command(ProseCommand::RepeatHeaderRows {
        table_id: block_id(table),
        through: ambre_core::index::Pos::new(through),
    })
}

/// Repeat header rows marks every row from the first to the last the
/// selection spans (`PROSE-FEAT-416`). Over a header row it marks none
/// (`PROSE-FEAT-417`). Neither touches the text or the grid
/// (`PROSE-FEAT-418`).
#[test]
fn repeat_header_rows_marks_the_top_rows_through_the_selection() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 4, 2);
    let head = cell_at(&state, table, 0, 0);
    crate::logic::tables::tests::type_in(&mut state, head, "Head");
    let before = state.grid_of(&table).expect("a table");
    let text = texts(&state, table);
    assert_eq!(header_rows(&state, table), 0);
    repeat(&mut state, table, 1);
    assert_eq!(header_rows(&state, table), 2);
    repeat(&mut state, table, 0);
    assert_eq!(header_rows(&state, table), 0);
    repeat(&mut state, table, 2);
    assert_eq!(header_rows(&state, table), 3);
    assert_eq!(state.grid_of(&table).expect("a table").rows, before.rows);
    assert_eq!(texts(&state, table), text);
    let outcome = repeat(&mut state, table, 4);
    assert_eq!(refusal(&outcome), Some(ProseRefusal::OutsideTheGrid));
}

/// A width or a place changes no text, no cell format and no merge
/// (`PROSE-FEAT-423`).
#[test]
fn a_width_or_a_place_moves_no_text_and_no_merge() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
    state.handle_command(ProseCommand::MergeTableCells {
        table_id: block_id(table),
        start: crate::logic::tables::tests::pos((0, 0)),
        end: crate::logic::tables::tests::pos((0, 1)),
        mode: crate::message::MergeMode::All,
    });
    let body = cell_at(&state, table, 1, 1);
    crate::logic::tables::tests::type_in(&mut state, body, "Body");
    let regions =
        |state: &ProseState| document::regions(&document::blocks(state.document()), &table);
    let merged = regions(&state);
    let text = texts(&state, table);
    state.handle_command(ProseCommand::SetTableWidth {
        table_id: block_id(table),
        width: Some(PrintLength::<Pt>::new(200.0)),
    });
    state.handle_command(ProseCommand::SetTablePlace {
        table_id: block_id(table),
        place: TablePlace::Right,
    });
    assert_eq!(regions(&state), merged);
    assert_eq!(texts(&state, table), text);
}

/// A delete of a header row lowers the count, and a row inserted above the
/// last header row raises it (`PROSE-FEAT-431`, `PROSE-FEAT-432`).
#[test]
fn a_header_row_inserted_or_deleted_moves_the_count() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 4, 2);
    repeat(&mut state, table, 1);
    let rows = state.grid_of(&table).expect("a table").rows;
    state.add_table_row(block_id(table), Some(block_id(rows[0])));
    assert_eq!(header_rows(&state, table), 3);
    // A row inserted after the last header row is a body row.
    let rows = state.grid_of(&table).expect("a table").rows;
    state.add_table_row(block_id(table), Some(block_id(rows[2])));
    assert_eq!(header_rows(&state, table), 3);
    let rows = state.grid_of(&table).expect("a table").rows;
    state.remove_table_row(block_id(rows[1]));
    assert_eq!(header_rows(&state, table), 2);
    let rows = state.grid_of(&table).expect("a table").rows;
    state.remove_table_row(block_id(rows[4]));
    assert_eq!(header_rows(&state, table), 2);
    assert_eq!(the_table(&state), table);
}

/// A table is drawn at the left, the centre or the right of the text column,
/// as it stores (`PROSE-UI-483`).
#[test]
fn a_table_is_drawn_at_its_place() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 1, 2);
    state.handle_command(ProseCommand::SetTableWidth {
        table_id: block_id(table),
        width: Some(PrintLength::<Pt>::new(200.0)),
    });
    let spare = PrintLength::<Pt>::new(state.text_column(&table).get() - 200.0)
        .to_doc_px()
        .get();
    let first_x = |state: &mut ProseState| {
        let shape = state
            .shaped_layout()
            .tables
            .get(&table)
            .cloned()
            .expect("a drawn table");
        shape
            .cells
            .iter()
            .map(|cell| cell.x.get())
            .fold(f32::INFINITY, f32::min)
    };
    assert!(first_x(&mut state).abs() < 0.01);
    for (place, share) in [(TablePlace::Centre, 0.5), (TablePlace::Right, 1.0)] {
        state.handle_command(ProseCommand::SetTablePlace {
            table_id: block_id(table),
            place,
        });
        let x = first_x(&mut state);
        assert!(
            (x - spare * share).abs() < 0.01,
            "{place:?}: {x} against {}",
            spare * share
        );
    }
}
