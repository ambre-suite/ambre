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

/// How many buttons named `label` of the panel and of the bar show `state`.
fn pressed(page: &Page, label: &str, state: &str) -> usize {
    page.count(&format!(
        "button[aria-label='{label}'][aria-pressed='{state}']"
    ))
}

/// `PROSE-FEAT-544`: a quote is italic. Ctrl+I over part of it takes the
/// italic off there, on the page and on each Italic button, and a second press
/// gives it back. So do underline and strike-through under a style that draws
/// them.
#[wasm_bindgen_test]
async fn italic_pressed_in_a_quote_takes_its_italic_off() {
    use ambre_core::index::Pos;
    use ambre_prose::message::{DocChar, MarkKey, ParagraphKind, StyleCommand, StyleEdit, StyleId};
    let mut page = Page::of(|state| {
        let _ = state.handle_command(ProseCommand::SeedNewDocument);
        for key in ["u", "s"] {
            let _ = state.handle_command(ProseCommand::Style(StyleCommand::EditStyle {
                style: StyleId::new("quote".to_owned()),
                edit: StyleEdit::SetMark {
                    key: MarkKey::from(key),
                    value: None,
                },
            }));
        }
        let block = append(state, BlockInit::Paragraph, "Titre");
        let at = (block, Pos::<DocChar>::ZERO);
        let _ = state.handle_command(ProseCommand::SetSelectionKind {
            anchor: at,
            focus: at,
            kind: ParagraphKind::Quote,
        });
    })
    .await;
    page.press_key("Home", PRIMARY).await;
    for _ in 0..3 {
        page.press_key("ArrowRight", SHIFT).await;
    }
    for (label, key) in [("Italic", "i"), ("Underline", "u"), ("Strikethrough", "x")] {
        assert!(pressed(&page, label, "true") > 0, "{label} shows on");
        let mods = if key == "x" {
            PRIMARY.with(SHIFT)
        } else {
            PRIMARY
        };
        page.press_key(key, mods).await;
        assert_eq!(pressed(&page, label, "true"), 0, "{label} is off");
        page.press_control(label).await;
        assert!(pressed(&page, label, "true") > 0, "{label} is back");
        page.press_control(label).await;
        assert_eq!(pressed(&page, label, "true"), 0, "{label} is off again");
    }
    // The letters outside the selection keep the look of the quote.
    page.press_key("End", PRIMARY).await;
    assert!(
        pressed(&page, "Italic", "true") > 0,
        "the rest stays italic"
    );
}
