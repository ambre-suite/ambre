//! What the panel and the bar read of a text whose style gives its look, and a
//! press on Bold there.

use super::prose_page::{Page, append};
use ambre_chrome::commands::ModifierKeys;
use ambre_prose::message::{BlockInit, ProseCommand};
use wasm_bindgen_test::wasm_bindgen_test;

const PRIMARY: ambre_core::Flags<ModifierKeys> = ModifierKeys::PRIMARY;
const SHIFT: ambre_core::Flags<ModifierKeys> = ModifierKeys::SHIFT;
const FONT: &str = ".ambre-ctx-panel button[aria-label='Font']";
const SIZE: &str = ".ambre-ctx-panel button[aria-label='Font size']";
/// The line that says a value is set here.
const SET: &str = ".ambre-ctx-panel .ambre-prose-set button";

/// How many Bold buttons of the panel and of the bar show `state`.
fn bold(page: &Page, state: &str) -> usize {
    page.count(&format!(
        "button[aria-label='Bold'][aria-pressed='{state}']"
    ))
}

/// A new document with one line of text, the caret in it.
async fn new_page() -> Page {
    let mut page = Page::of(|state| {
        let _ = state.handle_command(ProseCommand::SeedNewDocument);
        append(state, BlockInit::Paragraph, "Titre");
    })
    .await;
    page.press_key("End", PRIMARY).await;
    page
}

/// `PROSE-UI-747`, `PROSE-UI-748`: Ctrl+Alt+1 makes a heading. The panel then
/// reads its sans font, its 22 points and its bold. It names nothing as set
/// here, for a caret and for the whole text.
#[wasm_bindgen_test]
async fn the_panel_reads_the_look_a_heading_gives() {
    let mut page = new_page().await;
    assert_eq!(bold(&page, "true"), 0);
    let ctrl_alt = PRIMARY.with(ModifierKeys::ALT);
    page.press_key("1", ctrl_alt).await;
    for step in ["End", "Home"] {
        let mods = if step == "Home" {
            PRIMARY.with(SHIFT)
        } else {
            PRIMARY
        };
        page.press_key(step, mods).await;
        assert!(
            page.texts(FONT)[0].contains("Sans"),
            "{:?}",
            page.texts(FONT)
        );
        assert!(page.texts(SIZE)[0].contains("22"), "{:?}", page.texts(SIZE));
        assert!(bold(&page, "true") > 0, "bold shows on");
        assert_eq!(bold(&page, "false"), 0);
        assert_eq!(page.count(SET), 0, "the user set nothing");
    }
}

/// `PROSE-FEAT-544`: Ctrl+B over a heading takes its bold off, on the page and
/// on every Bold button. A second press gives it back to the style.
#[wasm_bindgen_test]
async fn bold_pressed_in_a_heading_takes_its_bold_off() {
    let mut page = new_page().await;
    page.press_key("1", PRIMARY.with(ModifierKeys::ALT)).await;
    page.press_key("Home", PRIMARY.with(SHIFT)).await;
    page.press_key("b", PRIMARY).await;
    assert_eq!(bold(&page, "true"), 0);
    page.press_control("Bold").await;
    assert_eq!(bold(&page, "false"), 0);
    // At a caret, the letters typed next take the regular weight.
    page.press_key("End", PRIMARY).await;
    page.press_key("b", PRIMARY).await;
    page.write("x").await;
    assert_eq!(bold(&page, "true"), 0);
}
