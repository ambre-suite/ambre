//! The table of contents of a text document, from the press, the menu row or
//! the key to the document.

use super::prose_page::{Page, append};
use ambre_chrome::commands::ModifierKeys;
use ambre_prose::message::{BlockInit, HeadingLevel, ProseCommand, TocNumbering};
use wasm_bindgen_test::wasm_bindgen_test;

const NONE: ambre_core::Flags<ModifierKeys> = ModifierKeys::NONE;
const PRIMARY: ambre_core::Flags<ModifierKeys> = ModifierKeys::PRIMARY;
const LEVEL: &str = ".ambre-ctx-panel [aria-label='Levels'] button";
const HINT: &str = ".ambre-prose-band-hint";

/// Rest until the view lists the headings again (`PROSE-FEAT-447`).
async fn pause(page: &mut Page) {
    page.settle().await;
    super::page::wait(600).await;
    page.settle().await;
}

/// A document that holds a table of contents over `headings`, the caret in the
/// table.
async fn contents_page(headings: &[(HeadingLevel, &str)]) -> Page {
    let mut page = Page::of(|state| {
        let _ = append(state, BlockInit::Paragraph, "Before");
        let first = state.root_blocks()[1];
        let _ = state.handle_command(ProseCommand::InsertToc {
            parent_id: None,
            after_id: Some(first),
            max_level: HeadingLevel::H3,
            numbered: TocNumbering::Plain,
        });
        for (level, text) in headings {
            let _ = append(state, BlockInit::Heading { level: *level }, text);
        }
    })
    .await;
    pause(&mut page).await;
    page.press_key("End", PRIMARY).await;
    for _ in 0..12 {
        if shown(&page).is_some() {
            break;
        }
        page.press_key("ArrowUp", NONE).await;
    }
    page
}

/// The depth and the numbers of the table that holds the caret.
fn shown(page: &Page) -> Option<(HeadingLevel, TocNumbering)> {
    let focus = page.view(|view| view.state().contents_focus());
    focus.map(|contents| (contents.max_level, contents.numbered))
}

/// The entries the view lists.
fn entries(page: &Page) -> Vec<String> {
    page.view(|view| {
        let tocs = &view.state().tocs;
        let toc = tocs.first().map(|(_, toc)| toc.entries.as_slice());
        let entries = toc.unwrap_or_default().iter();
        entries.map(|entry| entry.text.to_string()).collect()
    })
}

const TWO: [(HeadingLevel, &str); 2] = [(HeadingLevel::H1, "One"), (HeadingLevel::H2, "Two")];

/// `PROSE-UI-582`, `PROSE-UI-638`, `PROSE-UI-639`: with the caret in a table of
/// contents, the panel is its own. A level and the switch write one setting
/// each, two presses in a row keep both, and one undo takes back one press.
#[wasm_bindgen_test]
async fn the_panel_of_a_table_of_contents_sets_its_levels_and_its_numbers() {
    let mut page = contents_page(&TWO).await;
    assert_eq!(entries(&page), ["One", "Two"]);
    let panel = page.texts(".ambre-ctx-panel").join(" ");
    assert!(panel.contains("Table of contents"), "{panel}");
    page.press_labelled(LEVEL, "1").await;
    assert_eq!(shown(&page), Some((HeadingLevel::H1, TocNumbering::Plain)));
    assert_eq!(entries(&page), ["One"]);
    page.press_labelled(".ambre-switch", "Show numbers").await;
    let both = Some((HeadingLevel::H1, TocNumbering::Numbered));
    assert_eq!(shown(&page), both);
    page.press_key("z", PRIMARY).await;
    pause(&mut page).await;
    assert_eq!(shown(&page), Some((HeadingLevel::H1, TocNumbering::Plain)));
}

/// `PROSE-UI-640`: the context menu of a table of contents goes to its levels,
/// turns its numbers on, and deletes it.
#[wasm_bindgen_test]
async fn the_menu_of_a_table_of_contents_reaches_its_settings_and_deletes_it() {
    let mut page = contents_page(&TWO).await;
    page.press_key("ContextMenu", NONE).await;
    let menu = page.menu().join(" ");
    assert!(!menu.contains("Bold"), "{menu}");
    page.press_labelled(".ambre-ctx-item", "Levels").await;
    page.settle_later().await;
    let focused = super::page::document().active_element().unwrap();
    assert_eq!(focused.text_content().as_deref(), Some("1"));
    page.choose_in_menu("Show or hide the numbers").await;
    assert_eq!(
        shown(&page),
        Some((HeadingLevel::H3, TocNumbering::Numbered))
    );
    page.choose_in_menu("Delete table of contents").await;
    assert_eq!(shown(&page), None);
    let kept: Vec<_> = page.text().lines().map(str::to_owned).collect();
    assert_eq!(kept, ["Before", "One", "Two"]);
}

/// `PROSE-UI-647`: a right press on a table of contents opens the menu of that
/// table, wherever the caret was.
#[wasm_bindgen_test]
async fn a_right_press_on_a_table_of_contents_opens_its_menu() {
    let mut page = contents_page(&TWO).await;
    let table = page.view(|view| view.state().contents_focus()).unwrap();
    let at = page.point_of(table.block_id, 1);
    page.press_key("End", PRIMARY).await;
    assert_eq!(shown(&page), None);
    page.right_press(at).await;
    assert!(shown(&page).is_some());
    page.press_labelled(".ambre-ctx-item", "Delete table of contents")
        .await;
    assert_eq!(page.state.root_blocks().len(), 4);
}

/// `PROSE-UI-641`: a table that lists nothing tells a user who writes what
/// fills it, and tells a reader nothing. A reader is offered no setting.
#[wasm_bindgen_test]
async fn an_empty_table_of_contents_says_what_fills_it() {
    let mut page = contents_page(&[]).await;
    let hint = "No heading yet. Give a title a heading style, and it shows here.";
    assert_eq!(page.texts(HINT), [hint]);
    page.give_role(ambre_bus::Role::Viewer).await;
    assert_eq!((page.count(HINT), page.count(LEVEL)), (0, 0));
    let page = contents_page(&TWO).await;
    assert_eq!(page.count(HINT), 0);
}
