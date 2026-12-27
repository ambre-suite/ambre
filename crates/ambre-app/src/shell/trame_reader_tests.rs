//! What a sheet offers a user who may only read it, from the real page.

use super::trame_page::{Page, cell, row_header};
use ambre_bus::Role;
use ambre_chrome::commands::ModifierKeys;
use wasm_bindgen_test::wasm_bindgen_test;

const COLUMN: &[(u32, u32, &str)] = &[(0, 0, "3"), (1, 0, "1"), (2, 0, "2")];

/// The controls that stand on the page of an editor and write the sheet.
const WRITERS: [&str; 4] = [
    ".ambre-creation-bar",
    ".ambre-fab",
    ".tab-add",
    ".ambre-quick-sheet",
];

/// `CHROME-696`, `CHROME-699`: the controls that write leave the page of a
/// reader and come back with the right to write, on the same page.
#[wasm_bindgen_test]
async fn the_controls_that_write_come_and_go_with_the_role() {
    let mut page = Page::with(COLUMN).await;
    page.select_range((0, 0), (2, 0)).await;
    for (role, count) in [(Role::Viewer, 0), (Role::Editor, 1), (Role::Viewer, 0)] {
        page.give_role(role).await;
        for selector in WRITERS {
            assert_eq!(page.all(selector).len(), count, "{selector} for {role:?}");
        }
        let input: web_sys::HtmlInputElement =
            wasm_bindgen::JsCast::unchecked_into(page.el("#ambre-formula-input"));
        assert_eq!(input.read_only(), count == 0, "{role:?}");
    }
    assert!(page.all(".ambre-range-bar").is_empty());
}

/// `CHROME-696`, `CHROME-697`: the menus and the palette of a reader list the
/// commands that read, the filter of their own among them. A menu left with
/// none does not open.
#[wasm_bindgen_test]
async fn the_menus_of_a_reader_list_what_reads() {
    let mut page = Page::with(COLUMN).await;
    page.give_role(Role::Viewer).await;
    page.right_press(cell(1, 0)).await;
    assert_eq!(page.menu(), ["Copy", "Filter the column"]);
    page.press_entry("Copy").await;
    page.right_press(row_header(0)).await;
    assert!(page.all(".ambre-ctx-menu").is_empty());
    page.press_key("k", ModifierKeys::PRIMARY).await;
    let rows = page.texts(".ambre-palette-row");
    let lists = |label: &str| rows.iter().any(|row| row.starts_with(label));
    for label in ["Copy", "Find", "Export CSV", "Fit to window", "Settings"] {
        assert!(lists(label), "{label} in {rows:?}");
    }
    for label in [
        "Paste", "Undo", "Sort", "Import", "Freeze", "Merge", "Comment",
    ] {
        assert!(!lists(label), "{label} in {rows:?}");
    }
}

/// `CHROME-698`: the panel says the document is read only, and holds no
/// control that writes.
#[wasm_bindgen_test]
async fn the_panel_of_a_reader_says_so() {
    let mut page = Page::with(COLUMN).await;
    page.give_role(Role::Viewer).await;
    let panel = page.el(".ambre-ctx-panel");
    let text = panel.text_content().unwrap_or_default();
    assert!(text.contains("read only"), "{text}");
    assert!(text.contains("You can read this document."), "{text}");
    for control in ["[data-reach]", "textarea", "select"] {
        assert!(
            panel.query_selector(control).unwrap().is_none(),
            "{control}"
        );
    }
}

/// `CHROME-700`: the key of a hidden command changes nothing, and the page
/// says why.
#[wasm_bindgen_test]
async fn the_key_of_a_hidden_command_is_refused_aloud() {
    let mut page = Page::with(COLUMN).await;
    page.select_range((0, 0), (2, 0)).await;
    page.give_role(Role::Viewer).await;
    page.writes();
    page.press_key("s", ModifierKeys::ALT).await;
    page.press_key("b", ModifierKeys::PRIMARY).await;
    assert!(page.writes().is_empty());
    assert_eq!(page.column(0, 3), ["3", "1", "2"]);
    let toasts = page.texts(".ambre-toast-message");
    let refusals = toasts
        .iter()
        .filter(|words| *words == "You can read this document, not change it.");
    assert_eq!(refusals.count(), 1, "{toasts:?}");
}

/// `CHROME-696`: a double press and a right press on a sheet tab change
/// nothing for a reader. They still go from sheet to sheet.
#[wasm_bindgen_test]
async fn a_reader_goes_from_sheet_to_sheet_and_renames_none() {
    let mut page = Page::with(COLUMN).await;
    page.press_on(".tab-add").await;
    page.give_role(Role::Viewer).await;
    page.writes();
    let tab = page.all(".statusbar-tabs .tab").remove(0);
    assert_eq!(tab.get_attribute("draggable").as_deref(), Some("false"));
    for kind in ["dblclick", "contextmenu"] {
        let init = web_sys::MouseEventInit::new();
        init.set_bubbles(true);
        let event = web_sys::MouseEvent::new_with_mouse_event_init_dict(kind, &init).unwrap();
        tab.dispatch_event(&event).unwrap();
        page.settle().await;
        assert!(
            page.all(".tab-rename, .ambre-tab-menu").is_empty(),
            "{kind}"
        );
    }
    assert!(page.writes().is_empty());
    tab.click();
    page.settle().await;
    assert_eq!(page.texts(".tab.active"), ["Sheet1"]);
}
