use ambre_bus::app::grid::{Col, Row};
use ambre_core::index::Pos;
use ambre_core::{PrintLength, Pt, Rgb};

use super::*;
use crate::logic::layout::pass::{cell_style, row_min_height};
use crate::logic::outcome::block_id;
use crate::logic::tables::tests::{
    cell_at, document_with_table, first_block_of, pos, texts, type_in,
};
use crate::message::{
    Align, CellFormat, ColSize, MergeMode, ProseCommand, ProseEvent, ProseRefusal, TableValue,
    VAlign,
};

const PEACH: Rgb = Rgb::from_bits(0xfb_e7d2);

fn format(
    state: &mut ProseState,
    table: TreeID,
    start: (u32, u32),
    end: (u32, u32),
    format: CellFormat,
) -> ProseOutcome {
    state.handle_command(ProseCommand::FormatTableCells {
        table_id: block_id(table),
        start: pos(start),
        end: pos(end),
        format,
    })
}

fn fill_of(state: &ProseState, table: TreeID, row: usize, col: usize) -> Option<Rgb> {
    let cell = cell_at(state, table, row, col);
    cell_style(&document::blocks(state.document()), &cell)
        .fill
        .map(|fill| fill.rgb())
}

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

/// A fill, a vertical alignment and a padding are written on each selected
/// cell no region covers (`PROSE-FEAT-395`). A covered cell takes none.
#[test]
fn a_cell_format_is_written_on_each_selected_cell_no_region_covers() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 3, 3);
    state.handle_command(ProseCommand::MergeTableCells {
        table_id: block_id(table),
        start: pos((0, 0)),
        end: pos((0, 1)),
        mode: MergeMode::All,
    });
    format(
        &mut state,
        table,
        (0, 0),
        (1, 1),
        CellFormat::Fill(Some(PEACH)),
    );
    format(
        &mut state,
        table,
        (0, 0),
        (1, 1),
        CellFormat::VAlign(VAlign::Middle),
    );
    format(
        &mut state,
        table,
        (0, 0),
        (1, 1),
        CellFormat::Padding(PrintLength::<Pt>::new(6.0)),
    );
    let tree = document::blocks(state.document());
    for (row, col) in [(0, 0), (1, 0), (1, 1)] {
        let style = cell_style(&tree, &cell_at(&state, table, row, col));
        assert_eq!(style.fill.map(|f| f.rgb()), Some(PEACH), "({row}, {col})");
        assert_eq!(style.valign, VAlign::Middle);
        assert_eq!(style.padding, PrintLength::<Pt>::new(6.0).to_doc_px());
    }
    assert_eq!(fill_of(&state, table, 0, 1), None, "the covered cell");
}

/// A horizontal alignment is written on each paragraph of each selected
/// cell (`PROSE-FEAT-396`).
#[test]
fn a_horizontal_alignment_is_written_on_each_paragraph_of_each_cell() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
    let cell = cell_at(&state, table, 0, 0);
    let first = first_block_of(&state, cell);
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: Some(block_id(cell)),
        after_id: Some(block_id(first)),
        init: crate::message::BlockInit::Paragraph,
        style_id: None,
    });
    format(
        &mut state,
        table,
        (0, 0),
        (0, 1),
        CellFormat::HAlign(Align::Right),
    );
    let tree = document::blocks(state.document());
    for row_cell in [cell, cell_at(&state, table, 0, 1)] {
        let blocks = document::children_of(&tree, Some(row_cell));
        assert!(!blocks.is_empty());
        for block in blocks {
            assert_eq!(
                document::read_paragraph_style(&tree, &block).align,
                Some(Align::Right)
            );
        }
    }
    let other = first_block_of(&state, cell_at(&state, table, 1, 0));
    assert_eq!(document::read_paragraph_style(&tree, &other).align, None);
}

/// A gesture of the cell section over many cells is one undo item
/// (`PROSE-FEAT-397`).
#[test]
fn a_format_over_many_cells_is_one_undo_item() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
    format(
        &mut state,
        table,
        (0, 0),
        (1, 1),
        CellFormat::Fill(Some(PEACH)),
    );
    state.handle_command(ProseCommand::Undo);
    for (row, col) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        assert_eq!(fill_of(&state, table, row, col), None);
    }
}

/// A format writes no cell outside the selection (`PROSE-FEAT-398`).
#[test]
fn a_format_writes_no_cell_outside_the_selection() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 3, 3);
    format(
        &mut state,
        table,
        (1, 1),
        (2, 2),
        CellFormat::Fill(Some(PEACH)),
    );
    for (row, col) in [(0, 0), (0, 1), (0, 2), (1, 0), (2, 0)] {
        assert_eq!(fill_of(&state, table, row, col), None, "({row}, {col})");
    }
    assert_eq!(fill_of(&state, table, 2, 2), Some(PEACH));
}

/// A width typed in the column field is written on each column the
/// selection spans (`PROSE-FEAT-402`).
#[test]
fn a_typed_width_is_written_on_each_column_the_selection_spans() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 1, 3);
    let before = widths(&state, table);
    state.handle_command(ProseCommand::SizeTableCols {
        table_id: block_id(table),
        first: Pos::<Col>::new(0),
        last: Pos::<Col>::new(1),
        size: ColSize::Width(PrintLength::<Pt>::new(90.0)),
    });
    assert_eq!(widths(&state, table), vec![90.0, 90.0, before[2]]);
}

/// Distribute columns gives each column the mean of their widths
/// (`PROSE-FEAT-405`).
#[test]
fn distribute_gives_each_column_the_mean_of_their_widths() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 1, 3);
    for (col, width) in [(0, 60.0), (1, 120.0), (2, 200.0)] {
        state.handle_command(ProseCommand::ResizeTableCol {
            table_id: block_id(table),
            col_index: Pos::new(col),
            width: PrintLength::<Pt>::new(width),
        });
    }
    state.handle_command(ProseCommand::SizeTableCols {
        table_id: block_id(table),
        first: Pos::<Col>::new(0),
        last: Pos::<Col>::new(1),
        size: ColSize::Distribute,
    });
    assert_eq!(widths(&state, table), vec![90.0, 90.0, 200.0]);
}

/// A width under half a centimetre is refused, keeps the stored width and
/// says why (`PROSE-FEAT-406`).
#[test]
fn a_width_under_half_a_centimetre_is_refused() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 1, 2);
    let before = widths(&state, table);
    let asked = PrintLength::<Pt>::new(10.0);
    let outcome = state.handle_command(ProseCommand::SizeTableCols {
        table_id: block_id(table),
        first: Pos::<Col>::new(0),
        last: Pos::<Col>::new(0),
        size: ColSize::Width(asked),
    });
    assert_eq!(
        refusal(&outcome),
        Some(ProseRefusal::BadTableValue(TableValue::NarrowColumn {
            asked,
            narrowest: NARROWEST_COLUMN,
        }))
    );
    assert_eq!(widths(&state, table), before);
}

/// A row height is written on each row from the first to the last, as the
/// height it keeps at least (`PROSE-FEAT-403`, `PROSE-FEAT-404`).
#[test]
fn a_row_height_is_written_on_each_row_the_selection_spans() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 3, 2);
    state.handle_command(ProseCommand::ResizeTableRows {
        table_id: block_id(table),
        first: Pos::<Row>::new(0),
        last: Pos::<Row>::new(1),
        height: PrintLength::<Pt>::new(30.0),
    });
    let rows = state.grid_of(&table).expect("a table").rows;
    let tree = document::blocks(state.document());
    let heights: Vec<_> = rows.iter().map(|row| row_min_height(&tree, row)).collect();
    let thirty = Some(PrintLength::<Pt>::new(30.0));
    assert_eq!(heights, vec![thirty, thirty, None]);
}

/// A size changes no text, no merge and no line outside the selection
/// (`PROSE-FEAT-407`).
#[test]
fn a_size_moves_no_text_no_merge_and_no_other_line() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 3);
    let cell = cell_at(&state, table, 1, 2);
    type_in(&mut state, cell, "Kept");
    state.handle_command(ProseCommand::MergeTableCells {
        table_id: block_id(table),
        start: pos((0, 0)),
        end: pos((0, 1)),
        mode: MergeMode::All,
    });
    let regions =
        |state: &ProseState| document::regions(&document::blocks(state.document()), &table);
    let (merged, text, before) = (regions(&state), texts(&state, table), widths(&state, table));
    state.handle_command(ProseCommand::SizeTableCols {
        table_id: block_id(table),
        first: Pos::<Col>::new(1),
        last: Pos::<Col>::new(1),
        size: ColSize::Width(PrintLength::<Pt>::new(80.0)),
    });
    state.handle_command(ProseCommand::ResizeTableRows {
        table_id: block_id(table),
        first: Pos::<Row>::new(0),
        last: Pos::<Row>::new(0),
        height: PrintLength::<Pt>::new(40.0),
    });
    assert_eq!(regions(&state), merged);
    assert_eq!(texts(&state, table), text);
    let after = widths(&state, table);
    assert_eq!((after[0], after[2]), (before[0], before[2]));
    let last = state.grid_of(&table).expect("a table").rows[1];
    assert_eq!(
        row_min_height(&document::blocks(state.document()), &last),
        None
    );
}
