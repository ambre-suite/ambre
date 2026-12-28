//! The commands of a sheet that cannot run on the selection, off in each
//! surface.

use super::trame_page::{Page, cell};
use ambre_chrome::commands::ModifierKeys;
use wasm_bindgen_test::wasm_bindgen_test;

const NONE: ambre_core::Flags<ModifierKeys> = ModifierKeys::NONE;
const COLUMN: &[(u32, u32, &str)] = &[(0, 0, "3"), (1, 0, "1"), (2, 0, "2")];
const TWO_ROWS: &str = "Select cells of two rows or more first";

/// What the palette says once the row `label` is pressed, and the palette
/// closed again.
async fn said(page: &mut Page, label: &str) -> String {
    page.choose_in_palette(label).await;
    let said = page.texts(".ambre-palette-said").join(" ");
    let query = page.el(".ambre-palette-query");
    page.press_key_on(&query, "Escape", NONE).await;
    said
}

/// `TRAME-UI-351`, `TRAME-UI-352`, `TRAME-UI-353`: on one bare cell the
/// palette says what each command waits for, and nothing is written.
#[wasm_bindgen_test]
async fn one_bare_cell_says_what_each_command_waits_for() {
    let mut page = Page::with(COLUMN).await;
    page.press_point(cell(5, 0)).await;
    for (label, why) in [
        ("Merge cells", "Select two cells or more first"),
        (
            "Merge horizontally",
            "Select cells of two columns or more first",
        ),
        ("Merge vertically", TWO_ROWS),
        ("Unmerge", "Select a merged cell first"),
        ("Sort A to Z", TWO_ROWS),
        ("Open link", "The cell holds no link"),
        ("Remove link", "The cell holds no link"),
        ("Unfreeze rows and columns", "No row or column is frozen"),
        ("Remove filter", "The sheet has no filter"),
        ("Redo", "There is nothing to redo"),
        ("Delete the chart", "The sheet holds no chart"),
        ("Group thousands", "Select a cell with a number first"),
    ] {
        assert_eq!(said(&mut page, label).await, why, "{label}");
    }
    assert!(page.writes().is_empty());
}

/// `TRAME-UI-352`: the menu of a cell shows the sort off, and a range brings
/// it back.
#[wasm_bindgen_test]
async fn a_range_brings_the_sort_and_the_merge_back() {
    let mut page = Page::with(COLUMN).await;
    page.right_press(cell(1, 0)).await;
    let off = page.texts(".ambre-ctx-disabled .ambre-ctx-label");
    assert_eq!(off, ["Sort A to Z", "Sort Z to A", "Merge cells"]);
    page.press_key("Escape", NONE).await;
    page.select_range((0, 0), (2, 0)).await;
    page.choose_in_palette("Sort A to Z").await;
    assert_eq!(page.column(0, 3), ["1", "2", "3"]);
}

/// `TRAME-435`: the chord of a sort asks nothing before it leaves, and a
/// notice says why the sheet did not change.
#[wasm_bindgen_test]
async fn the_chord_of_a_sort_on_one_cell_says_why() {
    let mut page = Page::with(COLUMN).await;
    page.press_point(cell(1, 0)).await;
    page.press_key("s", ModifierKeys::ALT).await;
    let toasts = page.texts(".ambre-toast-message").join(" ");
    assert!(toasts.contains("there is nothing to sort"), "{toasts}");
    assert_eq!(page.column(0, 3), ["3", "1", "2"]);
}

/// `TRAME-UI-354`: the button that posts a comment waits for its words.
#[wasm_bindgen_test]
async fn an_empty_comment_is_not_posted() {
    let mut page = Page::with(COLUMN).await;
    page.choose_at(cell(1, 0), "Comment").await;
    let post = ".ambre-trame-comment-post";
    assert!(page.el(post).has_attribute("disabled"));
    page.type_in(".ambre-trame-comment-field", "why").await;
    assert!(!page.el(post).has_attribute("disabled"));
}

/// `TRAME-UI-355`: the palette checks the paper the sheet has, and the mark
/// follows a choice.
#[wasm_bindgen_test]
async fn the_palette_checks_the_page_setup_the_sheet_has() {
    let checked = async |page: &mut Page| {
        page.press_key("k", ModifierKeys::PRIMARY).await;
        page.type_in(".ambre-palette-query", "paper").await;
        let on = page.texts(".ambre-palette-row[aria-checked=true] .ambre-palette-label");
        let query = page.el(".ambre-palette-query");
        page.press_key_on(&query, "Escape", NONE).await;
        on
    };
    let mut page = Page::open().await;
    assert_eq!(checked(&mut page).await, ["Page setup: A4 paper"]);
    page.press_key("k", ModifierKeys::PRIMARY).await;
    let marks = async |page: &mut Page, query: &str| {
        page.type_in(".ambre-palette-query", query).await;
        page.el(".ambre-palette-row").get_attribute("aria-checked")
    };
    // Another choice says no, and a command that gives none says nothing.
    assert_eq!(marks(&mut page, "A3 paper").await.as_deref(), Some("false"));
    assert_eq!(marks(&mut page, "Bold").await, None);
    let query = page.el(".ambre-palette-query");
    page.press_key_on(&query, "Escape", NONE).await;
    page.choose_in_palette("Page setup: A3 paper").await;
    assert_eq!(checked(&mut page).await, ["Page setup: A3 paper"]);
}
