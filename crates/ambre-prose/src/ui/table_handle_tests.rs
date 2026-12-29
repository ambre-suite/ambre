//! The handle of a table, shown and pressed as a host drives it.

use ambre_core::index::Pos;
use ambre_core::{Doc, Point, Px, View};
use loro::TreeID;

use crate::logic::ProseState;
use crate::logic::outcome::{block_id, tree_id};
use crate::logic::tables::tests::{cell_at, document_with_table, first_block_of};
use crate::message::{BlockId, DocChar};
use crate::ui::cell_selection::Whole;
use crate::ui::input::ProseInput;
use crate::ui::state::{ProseUiState, SendResult};

/// A table of two by two after the document's first paragraph, laid out
/// and in view.
fn table_in_view() -> (ProseState, ProseUiState, TreeID) {
    let (mut logic, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
    logic.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(logic.shaped_layout());
    (logic, ui, table)
}

fn cell_block(logic: &ProseState, table: TreeID, row: usize, col: usize) -> BlockId {
    block_id(first_block_of(logic, cell_at(logic, table, row, col)))
}

/// A point of the column, on the canvas.
fn on_canvas(ui: &ProseUiState, x: f64, y: f64) -> Point<Px<View>> {
    let scale = ui.viewport.scale();
    let y = Px::<Doc>::new(y as f32) - ui.viewport.scroll_y;
    Point::new(
        ui.column.left(&ui.viewport) + Px::<View>::new(x as f32 * scale),
        Px::<View>::new(y.get() * scale),
    )
}

/// `PROSE-FEAT-446`: the handle shows while the table holds the caret, and
/// stands outside its top left corner. A caret outside the table shows none.
#[test]
fn the_handle_shows_while_the_table_holds_the_caret() {
    let (logic, mut ui, table) = table_in_view();
    let before = *logic.root_blocks().first().expect("a paragraph");
    ui.set_caret((before, Pos::<DocChar>::ZERO));
    assert_eq!(ui.table_handle(), None, "a caret outside shows no handle");

    ui.set_caret((cell_block(&logic, table, 1, 1), Pos::<DocChar>::ZERO));
    let handle = ui
        .table_handle()
        .expect("a caret in a cell shows the handle");
    let (top, _) = ui
        .flow_span(
            cell_block(&logic, table, 0, 0),
            Pos::<DocChar>::ZERO,
            crate::logic::layout::run::Affinity::Downstream,
        )
        .expect("the first cell is laid out");
    let left = ui.shaped.layout.first_part.sheet.margin_left
        + ui.text_left(cell_block(&logic, table, 0, 0));
    assert!(handle.x1 < f64::from(left.get()), "left of the first cell");
    assert!(handle.y1 < f64::from(top.get()), "above the first row");
}

/// `PROSE-FEAT-446`: a press on the handle selects the whole table, sends
/// nothing and leaves the caret in the table. A press beside it places a
/// caret as before.
#[test]
fn a_press_on_the_handle_selects_the_whole_table() {
    let (logic, mut ui, table) = table_in_view();
    ui.set_caret((cell_block(&logic, table, 1, 1), Pos::<DocChar>::ZERO));
    let handle = ui.table_handle().expect("the handle shows");
    let at = on_canvas(
        &ui,
        (handle.x0 + handle.x1) / 2.0,
        (handle.y0 + handle.y1) / 2.0,
    );
    let mut sent = Vec::new();
    let consumed = ui.handle_input(
        &ProseInput::Press {
            at,
            mods: ambre_commands::ModifierKeys::NONE,
            now: ambre_core::Instant::<ambre_core::PageLoad>::new(0.0),
        },
        &mut |command| {
            sent.push(command);
            SendResult::Sent
        },
    );
    assert!(consumed.is_yes());
    let range = ui.cell_range().expect("a selection of cells");
    assert_eq!(tree_id(range.table), table);
    assert_eq!(range.whole, Whole::Table);
    assert!(
        sent.iter()
            .all(|command| matches!(command, crate::message::ProseCommand::Sync { .. })),
        "the pick writes nothing: {sent:?}"
    );
}
