//! The language of a code block, from the press, the list or the key to the
//! document.

use super::prose_page::{Page, append};
use ambre_canvas::PointerButton;
use ambre_chrome::commands::ModifierKeys;
use ambre_prose::message::{BlockId, BlockInit, BlockType, CodeLang, ProseCommand};
use wasm_bindgen_test::wasm_bindgen_test;

const NONE: ambre_core::Flags<ModifierKeys> = ModifierKeys::NONE;
const PRIMARY: ambre_core::Flags<ModifierKeys> = ModifierKeys::PRIMARY;
const NAME: &str = ".ambre-code-name";
const LIST: &str = ".ambre-code-list";
const SEARCH: &str = ".ambre-code-list input";
const ROWS: &str = ".ambre-code-list [role='option']";
const FIELD: &str = ".ambre-ctx-panel .ambre-code-list-trigger";
const FACE: &str = ".ambre-ctx-panel [data-reach='property:prose.text.font']";

const STYLE: &str = ".ambre-ctx-panel [data-reach='property:prose.paragraph.kind']";

/// A paragraph, then a code block marked `lang`. Answers the code block.
async fn code_page(lang: Option<&str>) -> (Page, BlockId) {
    let lang = lang.map(|tag| ambre_core::Validated::<CodeLang>::parse(tag).unwrap());
    let page = Page::of(|state| {
        let _ = append(state, BlockInit::Paragraph, "Before");
        let _ = append(state, BlockInit::CodeBlock { lang }, "let a = 1;");
    })
    .await;
    let block = page.state.root_blocks()[2];
    (page, block)
}

/// Put the caret in the code by a press on its text.
async fn enter_code(page: &mut Page, block: BlockId) {
    let at = page.point_of(block, 3);
    page.press_at(at, PointerButton::Primary).await;
}

fn lang(page: &Page, block: BlockId) -> Option<String> {
    let tag = page.state.code_lang_of(&block)?;
    Some(tag.as_str().to_owned())
}

/// The text of the one element `selector` finds.
fn shown(page: &Page, selector: &str) -> String {
    page.texts(selector).join(" ").trim().to_owned()
}

/// How many commands of the page marked a code block.
fn marks(page: &Page) -> usize {
    let marks = |command: &&ProseCommand| matches!(command, ProseCommand::SetCodeLang { .. });
    page.sent.iter().filter(marks).count()
}

/// `PROSE-UI-676`, `PROSE-UI-677`, `PROSE-UI-678`: a press on the name opens
/// the list, a few letters narrow it, and Enter marks the block. The keys then
/// go to the page, where one undo takes the language back.
#[wasm_bindgen_test]
async fn a_press_on_the_name_of_a_code_block_picks_its_language() {
    let (mut page, block) = code_page(None).await;
    assert_eq!(shown(&page, NAME), "Plain text");
    page.press_on(NAME).await;
    assert_eq!(page.count(ROWS), 14);
    page.type_in(SEARCH, "script").await;
    assert_eq!(page.count(ROWS), 2);
    page.press_key_in(SEARCH, "ArrowDown", NONE).await;
    let _ = super::page::send_key(&page.el(SEARCH), "Enter", NONE);
    let page_takes_keys = page.el(".ambre-input").matches(":focus").unwrap();
    assert!(page_takes_keys, "before the next frame");
    page.settle().await;
    assert_eq!(lang(&page, block).as_deref(), Some("typescript"));
    assert_eq!(
        (page.count(LIST), shown(&page, NAME)),
        (0, "TypeScript".into())
    );
    enter_code(&mut page, block).await;
    page.press_key("z", PRIMARY).await;
    assert_eq!(lang(&page, block), None);
    assert_eq!(shown(&page, NAME), "Plain text");
}

/// `PROSE-UI-676`, `PROSE-UI-683`: the section of the panel opens the same
/// list. Escape closes it and marks nothing. The panel offers a code no style
/// and no list.
#[wasm_bindgen_test]
async fn the_panel_of_a_code_block_opens_the_same_list() {
    let (mut page, block) = code_page(Some("rs")).await;
    assert_eq!(page.count(FIELD), 0, "no caret in the code yet");
    enter_code(&mut page, block).await;
    assert_eq!(shown(&page, FIELD), "Rust");
    assert!(
        shown(&page, FACE).contains("Monospace"),
        "the face it draws in"
    );
    assert_eq!(page.count(STYLE), 0, "a code takes no style and no list");
    page.press_on(FIELD).await;
    page.press_key_in(SEARCH, "Escape", NONE).await;
    assert_eq!((page.count(LIST), marks(&page)), (0, 0));
    page.press_on(FIELD).await;
    page.type_in(SEARCH, "js").await;
    page.press_labelled(ROWS, "JavaScript").await;
    assert_eq!(lang(&page, block).as_deref(), Some("javascript"));
    page.press_on(FIELD).await;
    page.press_labelled(ROWS, "Plain text").await;
    assert_eq!(lang(&page, block), None);
}

/// `PROSE-UI-652`, `PROSE-UI-653`: a reader reads the name a file gave, which
/// the list lacks, and presses nothing. A plain block shows them no name.
#[wasm_bindgen_test]
async fn a_reader_reads_the_language_and_changes_none() {
    let (mut page, _) = code_page(Some("zig")).await;
    page.press_on(NAME).await;
    assert_eq!(page.count(ROWS), 15, "its own name is in the list");
    page.press_key_in(SEARCH, "Escape", NONE).await;
    page.give_role(ambre_bus::Role::Viewer).await;
    assert_eq!(shown(&page, NAME), "zig");
    assert_eq!(page.count("button.ambre-code-name"), 0);
    let (mut plain, _) = code_page(None).await;
    plain.give_role(ambre_bus::Role::Viewer).await;
    assert_eq!(plain.count(NAME), 0);
}

/// `PROSE-UI-654`, `PROSE-UI-655`: Enter in the code starts a line of the same
/// block. Enter on an empty last line ends the code, and what follows is a
/// paragraph.
#[wasm_bindgen_test]
async fn enter_keeps_the_code_in_one_block_until_an_empty_line() {
    let (mut page, block) = code_page(Some("rust")).await;
    enter_code(&mut page, block).await;
    page.press_key("End", NONE).await;
    page.press_key("Enter", NONE).await;
    page.write("let b;").await;
    assert_eq!(page.state.root_blocks().len(), 3);
    assert_eq!(page.count(NAME), 1);
    page.press_key("Enter", NONE).await;
    page.press_key("Enter", NONE).await;
    page.write("After").await;
    let blocks = page.state.root_blocks();
    let texts: Vec<_> = blocks
        .iter()
        .filter_map(|b| page.state.text_of(b))
        .collect();
    assert_eq!(texts[1..], ["Before", "let a = 1;\nlet b;", "After"]);
    assert_eq!(
        page.state.block_type_of(&blocks[3]),
        Some(BlockType::Paragraph)
    );
}
