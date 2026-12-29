//! The chords of a text on the two keyboards, from the key pressed to the text
//! each application holds (`UI-THREAD-096`).

use super::page::send_key;
use ambre_chrome::commands::{Keyboard, ModifierKeys, set_keyboard};
use ambre_core::Flags;
use ambre_toile::message::DisplayGeom;
use wasm_bindgen_test::wasm_bindgen_test;

const NONE: Flags<ModifierKeys> = ModifierKeys::NONE;
const PRIMARY: Flags<ModifierKeys> = ModifierKeys::PRIMARY;
const ALT: Flags<ModifierKeys> = ModifierKeys::ALT;
const SHIFT: Flags<ModifierKeys> = ModifierKeys::SHIFT;
/// Short enough for one line of a cell.
const LETTERS: &str = "to be us";

/// The keyboard of one test, put back at its end.
struct On(Keyboard);

impl On {
    fn new(keyboard: Keyboard) -> Self {
        Self(set_keyboard(keyboard))
    }
}

impl Drop for On {
    fn drop(&mut self) {
        set_keyboard(self.0);
    }
}

type Press = (&'static str, Flags<ModifierKeys>);

/// Keys pressed at the end of the letters, and the text once a bar is typed
/// after them.
type Row = (&'static [Press], &'static str);

const MAC: &[Row] = &[
    (&[("ArrowLeft", ALT)], "to be |us"),
    (&[("ArrowLeft", ALT), ("ArrowRight", ALT)], "to be us|"),
    (&[("ArrowLeft", PRIMARY)], "|to be us"),
    (
        &[("ArrowLeft", PRIMARY), ("ArrowRight", PRIMARY)],
        "to be us|",
    ),
    (&[("ArrowUp", PRIMARY)], "|to be us"),
    (&[("ArrowUp", PRIMARY), ("ArrowDown", PRIMARY)], "to be us|"),
    (&[("ArrowLeft", ALT.with(SHIFT))], "to be |"),
    (&[("ArrowLeft", PRIMARY.with(SHIFT))], "|"),
    (&[("Backspace", ALT)], "to be |"),
    (&[("ArrowLeft", PRIMARY), ("Delete", ALT)], "| be us"),
    (&[("Backspace", PRIMARY)], "|"),
    (&[("ArrowLeft", ALT), ("Backspace", PRIMARY)], "|us"),
];

const OTHER: &[Row] = &[
    (&[("ArrowLeft", PRIMARY)], "to be |us"),
    (&[("Backspace", PRIMARY)], "to be |"),
    (&[("Home", NONE), ("Delete", PRIMARY)], "| be us"),
];

/// Off a Mac, the browser keeps each of these.
const LEFT: [Press; 4] = [
    ("ArrowLeft", ALT),
    ("ArrowRight", ALT),
    ("Backspace", ALT),
    ("Delete", ALT),
];

/// Press `key` in the text field of the canvas. Answers whether the page took
/// it from the browser.
fn press((key, mods): Press) -> bool {
    send_key(&super::page::el(".ambre-input"), key, mods)
}

/// Each row of both keyboards, then the keys the browser keeps. `read` answers
/// the text of a fresh page once the keys and the bar went in.
macro_rules! each_row {
    ($read:ident) => {{
        for (keyboard, rows) in [(Keyboard::Mac, MAC), (Keyboard::Other, OTHER)] {
            let _on = On::new(keyboard);
            for &(keys, wanted) in rows {
                let (text, taken) = $read(keys).await;
                assert_eq!(text, wanted, "{keyboard:?} {keys:?}");
                assert!(taken.iter().all(|took| *took), "{keyboard:?} {keys:?}");
            }
        }
        let (text, taken) = $read(&LEFT).await;
        assert_eq!(text, "to be us|", "the text keeps still");
        assert_eq!(taken, [false; 4], "the browser keeps them");
    }};
}

async fn prose(keys: &[Press]) -> (String, Vec<bool>) {
    let mut page = super::prose_page::Page::with(&[LETTERS]).await;
    page.press_key("End", PRIMARY).await;
    let mut taken = Vec::new();
    for &key in keys {
        taken.push(press(key));
        page.settle().await;
    }
    page.write("|").await;
    // The text starts in the empty paragraph a new document opens on.
    let blocks = page.state.root_blocks();
    let texts = blocks.iter().filter_map(|block| page.state.text_of(block));
    (texts.collect(), taken)
}

async fn trame(keys: &[Press]) -> (String, Vec<bool>) {
    let mut page = super::trame_page::Page::open().await;
    page.load_letters().await;
    page.type_in(".ambre-input", LETTERS).await;
    let mut taken = Vec::new();
    for &key in keys {
        taken.push(press(key));
        page.settle().await;
    }
    page.type_in(".ambre-input", "|").await;
    page.press_key("Enter", NONE).await;
    (page.text(0, 0), taken)
}

async fn toile(keys: &[Press]) -> (String, Vec<bool>) {
    let mut page = super::toile_page::Page::open().await;
    page.load_letters().await;
    page.double_press(super::toile_page::middle(0)).await;
    page.type_in(".ambre-input", LETTERS).await;
    let mut taken = Vec::new();
    for &key in keys {
        taken.push(press(key));
        page.settle().await;
    }
    page.type_in(".ambre-input", "|").await;
    page.press_key("Escape", NONE).await;
    let first = page.elements().into_iter().next().expect("a shape");
    let DisplayGeom::Rect(body) = first.geom else {
        panic!("a rectangle");
    };
    (body.text().to_owned(), taken)
}

/// `UI-THREAD-096`: a paragraph.
#[wasm_bindgen_test]
async fn a_paragraph_answers_the_chords_of_the_keyboard() {
    each_row!(prose);
}

/// `UI-THREAD-096`: a cell under edit.
#[wasm_bindgen_test]
async fn a_cell_under_edit_answers_the_chords_of_the_keyboard() {
    each_row!(trame);
}

/// `UI-THREAD-096`: the text of a shape.
#[wasm_bindgen_test]
async fn the_text_of_a_shape_answers_the_chords_of_the_keyboard() {
    each_row!(toile);
}

/// `UI-THREAD-096`: with no text under edit, Alt with an arrow goes back in
/// the browser off a Mac. The selection of a sheet and of a board stays.
#[wasm_bindgen_test]
async fn alt_with_an_arrow_stays_with_the_browser_outside_a_text() {
    let mut sheet = super::trame_page::Page::open().await;
    sheet.press_cell(1, 1);
    sheet.settle().await;
    let range = sheet.range();
    assert!(!press(("ArrowLeft", ALT)) && !press(("ArrowRight", ALT)));
    sheet.settle().await;
    assert_eq!(sheet.range(), range);
    drop(sheet);

    let mut board = super::toile_page::Page::open().await;
    board.load_letters().await;
    board.select_shapes(&[0]).await;
    assert!(!press(("ArrowLeft", ALT)) && !press(("ArrowRight", ALT)));
    board.settle().await;
    assert!(board.acts().is_empty(), "the shape did not move");
}
