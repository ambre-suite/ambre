//! The find panel of a text document, from the chord to the match, on the
//! whole page.

use super::prose_page::Page;
use ambre_chrome::commands::ModifierKeys;
use wasm_bindgen_test::wasm_bindgen_test;

const NONE: ambre_core::Flags<ModifierKeys> = ModifierKeys::NONE;
const PRIMARY: ambre_core::Flags<ModifierKeys> = ModifierKeys::PRIMARY;
const SHIFT: ambre_core::Flags<ModifierKeys> = ModifierKeys::SHIFT;
const FIELD: &str = ".ambre-find-input";
const REPLACEMENT: &str = ".ambre-find-indent .ambre-find-input";

/// `FIND-018`, `FIND-019`, `FIND-020`, `FIND-023`, `FIND-024`: each change of
/// the query searches, and the steps walk both ways. Escape gives the keys
/// back to the text with the match selected (`PROSE-UI-592`).
#[wasm_bindgen_test]
async fn the_find_keys_search_step_and_leave_the_match_selected() {
    let mut page = Page::with(&["One plan", "Two plans", "No more"]).await;
    page.press_key("f", PRIMARY).await;
    assert_eq!(page.count(FIELD), 1, "the query field alone");
    page.type_in(FIELD, "plan").await;
    let mut counts = page.texts(".ambre-find-count");
    for mods in [NONE, NONE, SHIFT] {
        page.press_key_in(FIELD, "Enter", mods).await;
        counts.extend(page.texts(".ambre-find-count"));
    }
    assert_eq!(counts, ["1 of 2", "2 of 2", "1 of 2", "2 of 2"]);
    page.type_in(FIELD, "plane").await;
    assert_eq!(page.texts(".ambre-find-count"), ["No match"]);
    page.type_in(FIELD, "plans").await;
    page.press_key_in(FIELD, "Escape", NONE).await;
    assert_eq!(page.count(".ambre-find-panel"), 0);
    assert_eq!(page.selected().as_deref(), Some("plans"));
    page.write("drafts").await;
    assert_eq!(page.text(), "One plan\nTwo drafts\nNo more");
}

/// `FIND-020` and `FIND-021`: `Ctrl+H` opens the replacement field.
/// Replace rewrites the current match, Replace all the others.
/// The toast counts them, and its Undo takes them back at once
/// (`PROSE-UI-595`).
#[wasm_bindgen_test]
async fn the_replacement_rewrites_and_its_toast_undoes() {
    let mut page = Page::with(&["plan, plan, plan"]).await;
    page.press_key("h", PRIMARY).await;
    page.type_in(FIELD, "plan").await;
    page.type_in(REPLACEMENT, "map").await;
    page.press_on(".ambre-find-replace").await;
    assert_eq!(page.text(), "map, plan, plan");
    page.press_on(".ambre-find-replace-all").await;
    assert_eq!(page.text(), "map, map, map");
    let toasts = page.texts(".ambre-toast").concat();
    assert!(toasts.contains("Replaced 2 matches"), "{toasts}");
    page.press_labelled(".ambre-toast button", "Undo").await;
    assert_eq!(page.text(), "map, plan, plan");
}

/// `PROSE-UI-594`: the panel opens on the selected text of one paragraph.
/// Text selected across two paragraphs seeds nothing.
#[wasm_bindgen_test]
async fn the_panel_opens_on_the_text_selected_in_one_paragraph() {
    let mut page = Page::with(&["One plan", "Two"]).await;
    page.press_key("End", PRIMARY).await;
    for _ in 0..2 {
        page.press_key("ArrowLeft", SHIFT).await;
    }
    page.press_key("f", PRIMARY).await;
    assert_eq!(page.value(FIELD), "wo");
    assert_eq!(page.texts(".ambre-find-count"), ["1 of 1"]);
    page.press_key_in(FIELD, "Escape", NONE).await;
    page.press_key("ArrowRight", NONE).await;
    for _ in 0..5 {
        page.press_key("ArrowLeft", SHIFT).await;
    }
    page.press_key("f", PRIMARY).await;
    assert_eq!(page.value(FIELD), "");
}

/// `FIND-022`: a reader finds, and no key or control offers a replacement.
#[wasm_bindgen_test]
async fn a_reader_finds_and_replaces_nothing() {
    let mut page = Page::with(&["One plan"]).await;
    page.press_key("h", PRIMARY).await;
    page.type_in(FIELD, "plan").await;
    assert_eq!(page.count(REPLACEMENT), 1);
    page.give_role(ambre_bus::Role::Viewer).await;
    assert_eq!(page.count(REPLACEMENT), 0);
    assert_eq!(page.count(".ambre-find-toggle"), 0);
    assert_eq!(page.texts(".ambre-find-count"), ["1 of 1"]);
    page.press_key_in(FIELD, "Escape", NONE).await;
    page.press_key("h", PRIMARY).await;
    assert_eq!(page.count(REPLACEMENT), 0);
}
