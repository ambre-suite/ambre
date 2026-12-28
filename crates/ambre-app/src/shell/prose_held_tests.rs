//! The marks pressed with no letter selected, from the chord, the button or
//! the palette to the text of the document.

use super::prose_page::{Page, append};
use ambre_chrome::commands::ModifierKeys;
use ambre_core::index::{Len, Pos};
use ambre_prose::message::{BlockId, BlockInit, DocChar, ProseCommand, ProseEvent, TriState};
use wasm_bindgen_test::wasm_bindgen_test;

const NONE: ambre_core::Flags<ModifierKeys> = ModifierKeys::NONE;
const PRIMARY: ambre_core::Flags<ModifierKeys> = ModifierKeys::PRIMARY;

/// The marks of the character at `at` of `block`: bold, italic, superscript.
fn marks(page: &mut Page, block: BlockId, at: u32) -> [TriState; 3] {
    let spot = |at| (block, Pos::<DocChar>::new(at));
    let read = page.state.handle_command(ProseCommand::ReadMarks {
        anchor: spot(at),
        focus: spot(at + 1),
    });
    let marks = read.display.into_iter().find_map(|event| match event {
        ProseEvent::SelectionMarks { marks, .. } => Some(marks),
        _ => None,
    });
    let marks = marks.expect("the marks of the character");
    [marks.bold, marks.italic, marks.superscript]
}

/// `PROSE-FEAT-523`, `PROSE-UI-707`: a mark pressed at a caret shows on the
/// bar and marks what is typed. The three come from Ctrl+B, the Italic button
/// and the Superscript entry of the palette.
#[wasm_bindgen_test]
async fn a_mark_pressed_at_a_caret_marks_what_is_typed() {
    let mut page = Page::with(&["Hello"]).await;
    page.press_key("End", PRIMARY).await;
    let body = page.state.root_blocks()[1];
    let pressed = "button[aria-label='Bold'][aria-pressed='true']";
    assert_eq!(page.count(pressed), 0);
    page.press_key("b", PRIMARY).await;
    assert!(page.count(pressed) > 0, "the button shows the mark");
    page.write("x").await;
    page.press_key("b", PRIMARY).await;
    assert_eq!(page.count(pressed), 0);
    page.press_on("button[aria-label='Italic']").await;
    page.write("y").await;
    page.press_key("ArrowLeft", NONE).await;
    page.press_key("End", PRIMARY).await;
    page.choose_in_palette("Superscript").await;
    page.write("z").await;
    assert_eq!(page.state.text_of(&body).as_deref(), Some("Helloxyz"));
    let (on, off) = (TriState::On, TriState::Off);
    assert_eq!(marks(&mut page, body, 4), [off, off, off], "o");
    assert_eq!(marks(&mut page, body, 5), [on, off, off], "x");
    assert_eq!(marks(&mut page, body, 6), [off, on, off], "y");
    assert_eq!(marks(&mut page, body, 7), [off, on, on], "z");
}

/// `PROSE-FEAT-523`: Ctrl+B over two empty cells marks what is typed there.
#[wasm_bindgen_test]
async fn a_mark_pressed_over_empty_cells_marks_what_is_typed() {
    let mut page = Page::of(|state| {
        append(state, BlockInit::Paragraph, "one");
        let after_id = state.root_blocks().last().copied();
        let _ = state.handle_command(ProseCommand::InsertTable {
            parent_id: None,
            after_id,
            rows: Len::new(2),
            cols: Len::new(2),
        });
    })
    .await;
    page.press_key("ArrowDown", NONE).await;
    page.press_key("ArrowDown", NONE).await;
    page.press_key("ArrowRight", ModifierKeys::SHIFT).await;
    assert!(page.view(|view| view.state().cell_range().is_some()));
    page.press_key("b", PRIMARY).await;
    page.write("x").await;
    let cell = page.view(|view| view.state().cursor.map(|caret| caret.block_id));
    let cell = cell.expect("a caret in the cell");
    assert_eq!(page.state.text_of(&cell).as_deref(), Some("x"));
    assert_eq!(marks(&mut page, cell, 0)[0], TriState::On);
}
