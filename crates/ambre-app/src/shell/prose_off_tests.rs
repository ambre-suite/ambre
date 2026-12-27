//! The commands that cannot run where the caret is, off in each surface.

use super::prose_page::{Page, append};
use ambre_chrome::commands::ModifierKeys;
use ambre_core::index::Len;
use ambre_prose::message::{BlockInit, ProseCommand};
use wasm_bindgen_test::wasm_bindgen_test;

const NONE: ambre_core::Flags<ModifierKeys> = ModifierKeys::NONE;
const NO_TEXT: &str = "Select some text first";

/// A paragraph, then a table of two rows and two columns.
async fn with_table() -> Page {
    Page::of(|state| {
        append(state, BlockInit::Paragraph, "one two");
        let after_id = state.root_blocks().last().copied();
        let _ = state.handle_command(ProseCommand::InsertTable {
            parent_id: None,
            after_id,
            rows: Len::new(2),
            cols: Len::new(2),
        });
    })
    .await
}

/// The description of each control `selector` names that is off, one a line.
fn off(page: &Page, selector: &str) -> Vec<String> {
    let shown = page.all(&format!("{selector}:disabled")).into_iter();
    shown.filter_map(|el| el.text_content()).collect()
}

/// `PROSE-UI-689`, `CHROME-727`, `CHROME-728`: what acts on text is off with none selected:
/// in the panel, in the creation bar and in the palette. A selection brings it
/// back.
#[wasm_bindgen_test]
async fn what_acts_on_text_is_off_until_some_is_selected() {
    let mut page = with_table().await;
    let asks = |page: &Page| {
        let panel = off(page, ".ambre-ctx-panel .ambre-action");
        panel.iter().filter(|text| text.contains(NO_TEXT)).count()
    };
    assert_eq!(asks(&page), 3);
    let bar = format!(".ambre-creation-bar button[aria-label='{NO_TEXT}']");
    assert_eq!(page.count(&bar), 1);
    page.choose_in_palette("Clear formatting").await;
    assert_eq!(page.texts(".ambre-palette-said"), [NO_TEXT]);
    assert!(page.sent.iter().all(|command| !command.is_mutating()));
    page.press_key_in(".ambre-palette-query", "Escape", NONE)
        .await;
    page.press_key("ArrowRight", ModifierKeys::SHIFT).await;
    assert_eq!(asks(&page), 0);
    assert_eq!(page.count(&bar), 0);
}

/// `PROSE-UI-690`: over cells, the two chords of the format copy send nothing,
/// and a notice says why.
#[wasm_bindgen_test]
async fn a_format_chord_over_cells_says_why_it_does_nothing() {
    let mut page = with_table().await;
    page.press_key("ArrowDown", NONE).await;
    page.press_key("ArrowDown", NONE).await;
    page.press_key("ArrowRight", ModifierKeys::SHIFT).await;
    page.press_key("ArrowRight", ModifierKeys::SHIFT).await;
    page.sent.clear();
    page.told.clear();
    let chord = ModifierKeys::PRIMARY.with(ModifierKeys::ALT);
    for key in ["c", "v"] {
        page.press_key(key, chord).await;
    }
    assert_eq!(
        page.told,
        ["A format is copied from text, not from cells"; 2]
    );
    let copied = |command: &&ProseCommand| matches!(command, ProseCommand::CopyFormat { .. });
    assert_eq!(page.sent.iter().filter(copied).count(), 0);
}

/// `PROSE-UI-691`: a cell that is not merged shows Unmerge off in the panel
/// and in the menu. Outside a table, the palette asks for one.
#[wasm_bindgen_test]
async fn unmerge_asks_for_a_merged_cell() {
    let mut page = with_table().await;
    page.choose_in_palette("Unmerge").await;
    assert_eq!(
        page.texts(".ambre-palette-said"),
        ["Put the caret in a table first"]
    );
    page.press_key_in(".ambre-palette-query", "Escape", NONE)
        .await;
    page.press_key("ArrowDown", NONE).await;
    page.press_key("ArrowDown", NONE).await;
    page.press_labelled("[data-cell-part=merge] button", "Merge options")
        .await;
    let items = off(&page, ".ambre-split-item");
    let merge = "[data-cell-part=merge] button[aria-label='Select two cells or more first']";
    assert!(page.el(merge).has_attribute("disabled"));
    let merges = ["Merge horizontally", "Merge vertically", "Unmerge"];
    assert_eq!(items, merges);
    page.press_key("ContextMenu", NONE).await;
    let entries = page.texts(".ambre-ctx-disabled .ambre-ctx-label");
    assert!(entries.contains(&"Unmerge".to_owned()), "{entries:?}");
}

/// `PROSE-UI-440`: the chord of the formatting marks shows them, and hides
/// them again.
#[wasm_bindgen_test]
async fn the_chord_of_the_formatting_marks_shows_and_hides_them() {
    let mut page = Page::with(&["one"]).await;
    let shown = |page: &Page| page.view(|view| view.state().formatting_marks);
    let before = shown(&page);
    let chord = ModifierKeys::PRIMARY.with(ModifierKeys::SHIFT);
    page.press_key("8", chord).await;
    assert_ne!(shown(&page), before);
    page.press_key("8", chord).await;
    assert_eq!(shown(&page), before);
}

/// `PROSE-STYLE-019`: Show the format source leaves Page setup for the text
/// at the caret.
#[wasm_bindgen_test]
async fn show_the_format_source_leaves_page_setup() {
    let mut page = Page::with(&["one"]).await;
    page.choose_in_palette("Page setup").await;
    assert_eq!(page.texts(".ambre-ctx-panel h2").len(), 1);
    page.choose_in_palette("Show the format source").await;
    let head = page.texts(".ambre-ctx-head").join(" ");
    assert!(head.starts_with("Caret"), "{head}");
}

/// `PROSE-UI-706`: the chord of a heading in a block of code sends nothing,
/// and a notice says why.
#[wasm_bindgen_test]
async fn a_heading_chord_in_code_says_why_it_does_nothing() {
    let mut page = Page::of(|state| {
        let _ = append(state, BlockInit::CodeBlock { lang: None }, "let a = 1;");
    })
    .await;
    page.press_key("ArrowRight", NONE).await;
    page.sent.clear();
    let chord = ModifierKeys::PRIMARY.with(ModifierKeys::ALT);
    page.press_key("1", chord).await;
    assert_eq!(page.told, ["A block of code cannot be a heading"]);
    assert!(page.sent.iter().all(|command| !command.is_mutating()));
}

/// `PROSE-UI-707`: the chord of Justify in a header sends nothing, and a
/// notice says why.
#[wasm_bindgen_test]
async fn a_header_says_that_it_is_not_justified() {
    let mut page = Page::with(&["one"]).await;
    page.choose_in_palette("Header").await;
    page.sent.clear();
    page.press_key("j", ModifierKeys::PRIMARY.with(ModifierKeys::SHIFT))
        .await;
    assert_eq!(
        page.told,
        ["A header and a footer stand left, centred or right"]
    );
    assert!(page.sent.iter().all(|command| !command.is_mutating()));
}
