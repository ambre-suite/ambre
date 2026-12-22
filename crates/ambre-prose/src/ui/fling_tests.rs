//! A finger on the canvas: a long press on a cell asks for the page menu.

use ambre_core::{Instant, PageLoad, Point, Px, View};

use crate::logic::outcome::block_id;
use crate::logic::tables::tests::{cell_at, document_with_table, first_block_of, type_in};
use crate::message::BlockId;
use crate::ui::state::ProseUiState;

/// A table of two by two under the document's first paragraph, which holds
/// a word, laid out and in view. Answers the view, a point inside the text
/// of the last cell and a point inside the paragraph.
fn table_under_a_paragraph() -> (ProseUiState, Point<Px<View>>, Point<Px<View>>) {
    let (mut logic, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
    logic.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let before: BlockId = *logic.root_blocks().first().expect("a paragraph");
    logic.handle_command(crate::message::ProseCommand::InsertText {
        block_id: before,
        pos: ambre_core::index::Pos::ZERO,
        text: "above".to_owned(),
    });
    let cell = cell_at(&logic, table, 1, 1);
    type_in(&mut logic, cell, "word");
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(logic.shaped_layout());
    let inside = |block| {
        let at = ui
            .run_to_screen(block, Point::new(Px::new(2.0), Px::new(4.0)))
            .expect("the block is on screen");
        Point::new(at.x, at.y)
    };
    let in_cell = inside(block_id(first_block_of(&logic, cell)));
    let in_paragraph = inside(before);
    (ui, in_cell, in_paragraph)
}

fn at_ms(ms: f64) -> Instant<PageLoad> {
    Instant::<PageLoad>::new(ms)
}

/// `PROSE-UI-433`: a finger held still on a cell asks for the page menu
/// where it held. It still taps there, to put the caret in the cell.
#[test]
fn a_long_press_on_a_cell_asks_for_the_page_menu() {
    let (mut ui, in_cell, _) = table_under_a_paragraph();
    ui.touch_start(in_cell, at_ms(0.0));
    assert_eq!(
        ui.touch_end(at_ms(600.0)),
        Some(in_cell),
        "the tap still lands"
    );
    assert_eq!(ui.menu_at, Some(in_cell));
}

/// `PROSE-UI-433`: a short tap on a cell, or a long press outside a table,
/// asks for no menu.
#[test]
fn a_short_tap_or_a_press_outside_a_table_asks_for_no_menu() {
    let (mut ui, in_cell, in_paragraph) = table_under_a_paragraph();
    ui.touch_start(in_cell, at_ms(0.0));
    assert_eq!(ui.touch_end(at_ms(100.0)), Some(in_cell));
    assert_eq!(ui.menu_at, None, "a short tap");
    ui.touch_start(in_paragraph, at_ms(1000.0));
    assert_eq!(ui.touch_end(at_ms(1600.0)), Some(in_paragraph));
    assert_eq!(ui.menu_at, None, "a long press on a paragraph");
}
