//! The blocks a user moves, from the key, the panel or the palette to the
//! document.

use super::prose_page::{Page, append};
use ambre_chrome::commands::ModifierKeys;
use ambre_core::index::Len;
use ambre_prose::message::{BlockInit, ListStyle, ProseCommand};
use wasm_bindgen_test::wasm_bindgen_test;

const NONE: ambre_core::Flags<ModifierKeys> = ModifierKeys::NONE;
const PRIMARY: ambre_core::Flags<ModifierKeys> = ModifierKeys::PRIMARY;
const SHIFT: ambre_core::Flags<ModifierKeys> = ModifierKeys::SHIFT;
/// The keys held with an arrow to move a block.
const MOVE: ambre_core::Flags<ModifierKeys> = ModifierKeys::ALT.with(ModifierKeys::SHIFT);

/// Four paragraphs, with the caret after the second letter of `three`.
async fn four() -> Page {
    let mut page = Page::with(&["one", "two", "three", "four"]).await;
    page.press_key("Home", PRIMARY).await;
    for _ in 0..3 {
        page.press_key("ArrowDown", NONE).await;
    }
    page.press_key("Home", NONE).await;
    page.press_key("ArrowRight", NONE).await;
    page.press_key("ArrowRight", NONE).await;
    page.sent.clear();
    page
}

/// How many commands of the page asked for a move.
fn moves(page: &Page) -> usize {
    let asked = |command: &&ProseCommand| matches!(command, ProseCommand::MoveSelection { .. });
    page.sent.iter().filter(asked).count()
}

/// `PROSE-UI-700`: the two chords move the paragraph of the caret, which stays
/// between the same letters. One undo takes a move back.
#[wasm_bindgen_test]
async fn a_chord_moves_the_block_of_the_caret() {
    let mut page = four().await;
    page.press_key("ArrowUp", MOVE).await;
    page.write("-").await;
    assert_eq!(page.text(), "one\nth-ree\ntwo\nfour");
    page.press_key("Backspace", NONE).await;
    page.press_key("ArrowDown", MOVE).await;
    page.press_key("ArrowDown", MOVE).await;
    assert_eq!(page.text(), "one\ntwo\nfour\nthree");
    page.press_key("z", PRIMARY).await;
    assert_eq!(page.text(), "one\ntwo\nthree\nfour");
    page.press_key("ArrowUp", MOVE).await;
    assert_eq!(page.text(), "one\nthree\ntwo\nfour");
}

/// `PROSE-UI-700`: a chord moves every paragraph the selection touches, and
/// they stay selected, so a second chord moves them again.
#[wasm_bindgen_test]
async fn a_chord_moves_every_block_of_the_selection() {
    let mut page = four().await;
    page.press_key("ArrowUp", SHIFT).await;
    page.press_key("ArrowUp", MOVE).await;
    assert_eq!(page.text(), "two\nthree\none\nfour");
    page.press_key("ArrowDown", MOVE).await;
    page.press_key("ArrowDown", MOVE).await;
    assert_eq!(page.text(), "one\nfour\ntwo\nthree");
}

/// `PROSE-UI-700`: the panel and the palette move the block as the chord does.
#[wasm_bindgen_test]
async fn the_panel_and_the_palette_move_the_block() {
    let mut page = four().await;
    page.press_labelled(".ambre-ctx-panel .ambre-action", "Move up")
        .await;
    assert_eq!(page.text(), "one\nthree\ntwo\nfour");
    page.choose_in_palette("Move down").await;
    assert_eq!(page.text(), "one\ntwo\nthree\nfour");
    assert_eq!(moves(&page), 2);
}

/// `PROSE-UI-701`: a block moved past the foot of the window brings its caret
/// back into view.
#[wasm_bindgen_test]
async fn a_moved_block_stays_in_view() {
    let long = "a paragraph that fills several lines of the page, ".repeat(30);
    let texts: Vec<&str> = std::iter::once("one")
        .chain(std::iter::repeat_n(long.as_str(), 5))
        .collect();
    let mut page = Page::with(&texts).await;
    page.press_key("Home", PRIMARY).await;
    page.press_key("ArrowDown", NONE).await;
    for _ in 0..4 {
        page.press_key("ArrowDown", MOVE).await;
    }
    let block = page.state.root_blocks()[5];
    assert_eq!(page.state.text_of(&block).as_deref(), Some("one"));
    // It panics when the block is not on the canvas.
    let _ = page.point_of(block, 1);
}

/// `PROSE-UI-700`: a reader moves nothing.
#[wasm_bindgen_test]
async fn a_reader_moves_nothing() {
    let mut page = four().await;
    page.give_role(ambre_bus::Role::Viewer).await;
    page.press_key("ArrowUp", MOVE).await;
    assert_eq!(moves(&page), 0);
    assert_eq!(page.text(), "one\ntwo\nthree\nfour");
}

/// `PROSE-UI-702`: while the user suggests changes, a chord moves nothing and
/// a notice says why. The panel shows both moves off.
#[wasm_bindgen_test]
async fn a_move_is_off_while_the_user_suggests() {
    let mut page = four().await;
    page.choose_in_palette("Suggest changes").await;
    page.told.clear();
    page.press_key("ArrowUp", MOVE).await;
    assert_eq!(page.told, ["Move: off while you suggest changes"]);
    assert_eq!(moves(&page), 0);
    let off = page.all(".ambre-ctx-panel .ambre-action:disabled");
    let words = off.into_iter().filter_map(|el| el.text_content());
    assert_eq!(words.filter(|text| text.contains("Move:")).count(), 2);
}

/// `PROSE-UI-717`: at an end of the document the move that way is off, and a
/// chord says why. A second move sent before the page is drawn still leaves.
#[wasm_bindgen_test]
async fn a_move_past_an_end_is_off() {
    let off = |page: &Page| -> Vec<String> {
        let found = page.all(".ambre-ctx-panel .ambre-action:disabled");
        let words = found.into_iter().filter_map(|el| el.text_content());
        words.filter(|text| text.contains("Move ")).collect()
    };
    let mut page = four().await;
    assert!(off(&page).is_empty());
    page.press_key("Home", PRIMARY).await;
    page.told.clear();
    page.press_key("ArrowUp", MOVE).await;
    assert_eq!(page.told, ["Move up: nothing stands above"]);
    let shown = off(&page);
    assert!(matches!(shown.as_slice(), [up] if up.contains("Move up")));
    page.press_key("End", PRIMARY).await;
    page.press_key("ArrowDown", MOVE).await;
    assert_eq!(page.told[1..], ["Move down: nothing stands below"]);
    assert_eq!(moves(&page), 0);
}

/// `PROSE-UI-717`: a table at the end of the document has nothing below, and
/// neither has the last item nested under another.
#[wasm_bindgen_test]
async fn a_table_and_a_nested_item_know_their_ends() {
    let mut page = Page::of(|state| {
        append(state, BlockInit::Paragraph, "before");
        let after_id = state.root_blocks().last().copied();
        let _ = state.handle_command(ProseCommand::InsertTable {
            parent_id: None,
            after_id,
            rows: Len::new(1),
            cols: Len::new(1),
        });
    })
    .await;
    page.press_key("End", PRIMARY).await;
    page.told.clear();
    page.press_key("ArrowDown", MOVE).await;
    assert_eq!(page.told, ["Move down: nothing stands below"]);
    page.press_key("ArrowUp", MOVE).await;
    assert_eq!(moves(&page), 1);
    let mut page = Page::of(|state| {
        for text in ["first", "nested", "last"] {
            append(
                state,
                BlockInit::ListItem {
                    style: ListStyle::Bullet,
                },
                text,
            );
        }
    })
    .await;
    page.press_key("End", PRIMARY).await;
    page.press_key("ArrowUp", NONE).await;
    page.press_key("Tab", NONE).await;
    page.told.clear();
    page.press_key("ArrowDown", MOVE).await;
    page.press_key("ArrowUp", MOVE).await;
    let ends = [
        "Move down: nothing stands below",
        "Move up: nothing stands above",
    ];
    assert_eq!(page.told, ends);
}

/// `PROSE-UI-700`: from a cell the table moves whole, and an item of a list
/// goes past the item before it.
#[wasm_bindgen_test]
async fn a_table_and_an_item_move() {
    let mut page = Page::of(|state| {
        append(state, BlockInit::Paragraph, "before");
        for text in ["first", "second"] {
            let style = ListStyle::Bullet;
            append(state, BlockInit::ListItem { style }, text);
        }
        let after_id = state.root_blocks().last().copied();
        let _ = state.handle_command(ProseCommand::InsertTable {
            parent_id: None,
            after_id,
            rows: Len::new(2),
            cols: Len::new(2),
        });
    })
    .await;
    page.press_key("Home", PRIMARY).await;
    for _ in 0..3 {
        page.press_key("ArrowDown", NONE).await;
    }
    page.press_key("ArrowUp", MOVE).await;
    assert_eq!(page.text(), "before\nsecond\nfirst");
    let table = *page.state.root_blocks().last().unwrap();
    page.press_key("ArrowDown", NONE).await;
    page.press_key("ArrowDown", NONE).await;
    page.press_key("ArrowUp", MOVE).await;
    assert_eq!(page.state.root_blocks()[3], table);
}
