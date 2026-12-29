//! The case of the letters, from the button, the menu, the palette or the
//! keys to the text of the document.

use super::prose_page::Page;
use ambre_chrome::commands::ModifierKeys;
use wasm_bindgen_test::wasm_bindgen_test;

const BUTTON: &str = ".ambre-ctx-panel button[aria-label='Change case']";
const ROW: &str = ".ambre-creation-menu-list .ambre-menu-item";

fn text(page: &Page) -> Option<String> {
    page.state.text_of(&page.state.root_blocks()[1])
}

async fn select_all(page: &mut Page) {
    page.press_key("End", ModifierKeys::PRIMARY).await;
    page.press_key("Home", ModifierKeys::SHIFT).await;
}

/// `PROSE-UI-727`: the button opens the four cases, and each row writes its
/// own. The text stays selected, and what is typed next replaces it.
#[wasm_bindgen_test]
async fn the_case_button_writes_each_of_the_four_cases() {
    let mut page = Page::with(&["the red card means STOP. tell the desk."]).await;
    select_all(&mut page).await;
    for (row, wanted) in [
        ("UPPER CASE", "THE RED CARD MEANS STOP. TELL THE DESK."),
        (
            "Capital Per Word",
            "The Red Card Means Stop. Tell The Desk.",
        ),
        ("lower case", "the red card means stop. tell the desk."),
        ("Sentence case", "The red card means stop. Tell the desk."),
    ] {
        page.press_on(BUTTON).await;
        assert_eq!(
            page.texts(ROW),
            [
                "Sentence case",
                "lower case",
                "UPPER CASE",
                "Capital Per Word"
            ]
        );
        page.press_labelled(ROW, row).await;
        assert_eq!(page.count(ROW), 0, "the menu closes");
        assert_eq!(text(&page).as_deref(), Some(wanted));
        assert_eq!(page.selected().as_deref(), Some(wanted));
    }
    page.write("x").await;
    assert_eq!(text(&page).as_deref(), Some("x"));
}

/// `PROSE-UI-727`: the menu of the selection and the palette write a case
/// too, and the menu lists the four at its end.
#[wasm_bindgen_test]
async fn the_menu_of_the_selection_and_the_palette_write_a_case() {
    let mut page = Page::with(&["the red card"]).await;
    select_all(&mut page).await;
    page.choose_in_menu("UPPER CASE").await;
    assert_eq!(text(&page).as_deref(), Some("THE RED CARD"));
    page.choose_in_palette("Capital Per Word").await;
    assert_eq!(text(&page).as_deref(), Some("The Red Card"));
}

/// `PROSE-UI-728`: Shift+F3 goes from one case to the next, over the
/// selection or over the word of the caret. One undo takes one step back.
#[wasm_bindgen_test]
async fn shift_f3_goes_from_one_case_to_the_next() {
    let mut page = Page::with(&["the red card"]).await;
    select_all(&mut page).await;
    for wanted in ["The Red Card", "THE RED CARD", "the red card"] {
        page.press_key("F3", ModifierKeys::SHIFT).await;
        assert_eq!(text(&page).as_deref(), Some(wanted));
    }
    page.press_key("End", ModifierKeys::PRIMARY).await;
    page.press_key("F3", ModifierKeys::SHIFT).await;
    assert_eq!(text(&page).as_deref(), Some("the red Card"));
    page.write("s").await;
    assert_eq!(text(&page).as_deref(), Some("the red Cards"));
    page.press_key("z", ModifierKeys::PRIMARY).await;
    page.press_key("z", ModifierKeys::PRIMARY).await;
    assert_eq!(text(&page).as_deref(), Some("the red card"));
}

/// `PROSE-UI-729`: a reader has no button, and the keys change nothing.
#[wasm_bindgen_test]
async fn a_reader_changes_no_case() {
    let mut page = Page::with(&["the red card"]).await;
    select_all(&mut page).await;
    page.give_role(ambre_bus::Role::Viewer).await;
    assert_eq!(page.count(BUTTON), 0);
    page.press_key("F3", ModifierKeys::SHIFT).await;
    assert_eq!(text(&page).as_deref(), Some("the red card"));
}
