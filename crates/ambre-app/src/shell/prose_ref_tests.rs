//! The picker of a cross reference, from the press, the menu row or the key to
//! the document.

use super::prose_page::{Page, append};
use ambre_chrome::commands::ModifierKeys;
use ambre_core::index::Pos;
use ambre_core::{Px, Size, Validated};
use ambre_prose::logic::document::CARRIER;
use ambre_prose::message::{BlockInit, DocChar, HeadingLevel, ProseCommand};
use wasm_bindgen_test::wasm_bindgen_test;

const NONE: ambre_core::Flags<ModifierKeys> = ModifierKeys::NONE;
const PRIMARY: ambre_core::Flags<ModifierKeys> = ModifierKeys::PRIMARY;
const ENTRY: &str = ".ambre-creation-bar [aria-label='Cross reference']";
const PICKER: &str = ".ambre-ref-picker";
const SEARCH: &str = ".ambre-ref-picker input[type='search']";
const OWN: &str = ".ambre-ref-picker input[type='text']";
const ROWS: &str = ".ambre-ref-picker [role='option']";
const SEGMENT: &str = ".ambre-ref-picker .ambre-segments button";
const BUTTON: &str = ".ambre-ref-picker .ambre-confirm-actions button";

/// The paragraph `See `, two headings, a picture with a caption and one with
/// none, then a paragraph that calls the note `why`. The caret is after
/// `See `.
async fn report() -> Page {
    let mut page = Page::of(|state| {
        let level = HeadingLevel::H1;
        let _ = append(state, BlockInit::Paragraph, "See ");
        let _ = append(state, BlockInit::Heading { level }, "Method");
        let _ = append(state, BlockInit::Heading { level }, "Results");
        for caption in ["The red card", ""] {
            let _ = state.insert_picture(
                None,
                state.root_blocks().last().copied(),
                &Validated::parse("a".repeat(64)).unwrap(),
                &Validated::default(),
                Size::new(Px::new(20.0), Px::new(20.0)),
            );
            let block = *state.root_blocks().last().unwrap();
            let caption = Validated::new(caption);
            let _ = state.handle_command(ProseCommand::SetImageCaption {
                block_id: block,
                caption,
            });
        }
        let last = append(state, BlockInit::Paragraph, "End");
        let _ = state.handle_command(ProseCommand::InsertFootnote {
            block_id: last,
            pos: Pos::<DocChar>::new(3),
            note_text: "why".to_owned(),
        });
    })
    .await;
    page.press_key("Home", PRIMARY).await;
    page.press_key("ArrowDown", NONE).await;
    page.press_key("End", NONE).await;
    page
}

/// What each reference of the document shows, in order.
fn shown(page: &Page) -> Vec<Option<String>> {
    page.view(|view| {
        let refs = view.state().cross_refs.list.iter();
        refs.map(|reference| reference.shown.clone()).collect()
    })
}

fn some(words: &[&str]) -> Vec<Option<String>> {
    words.iter().map(|word| Some((*word).to_owned())).collect()
}

/// The text of the paragraph that holds the caret of [`report`].
fn line(page: &Page) -> String {
    let block = page.state.root_blocks()[1];
    page.state.text_of(&block).unwrap()
}

/// How many commands of the page inserted a reference.
fn inserts(page: &Page) -> usize {
    let inserts = |command: &&ProseCommand| matches!(command, ProseCommand::InsertCrossRef { .. });
    page.sent.iter().filter(inserts).count()
}

/// `PROSE-UI-583`, `PROSE-UI-694`: the entry of the creation bar opens the
/// picker, a few letters narrow it, and Enter refers to the heading. What the
/// user types next follows the reference, and one undo takes it back.
#[wasm_bindgen_test]
async fn the_picker_refers_to_a_heading_from_the_keyboard() {
    let mut page = report().await;
    page.press_on(ENTRY).await;
    assert_eq!(page.texts(ROWS), ["Methodpage 1", "Resultspage 1"]);
    page.press_key_in(SEARCH, "ArrowDown", NONE).await;
    page.press_key_in(SEARCH, "ArrowDown", NONE).await;
    page.type_in(SEARCH, "RES").await;
    assert_eq!(page.texts(ROWS), ["Resultspage 1"]);
    page.press_key_in(SEARCH, "Enter", NONE).await;
    assert_eq!(page.count(PICKER), 0);
    page.write("!").await;
    assert_eq!(line(&page), format!("See {CARRIER}!"));
    assert_eq!(shown(&page), some(&["Results"]));
    page.press_key("z", PRIMARY).await;
    page.press_key("z", PRIMARY).await;
    assert_eq!(line(&page), "See ");
}

/// `PROSE-UI-583`: the slash menu opens the picker, and its text leaves the
/// document. The headings, the pictures and the notes each have a list.
#[wasm_bindgen_test]
async fn the_slash_menu_opens_the_picker_of_each_target() {
    let mut page = report().await;
    page.press_key("Home", NONE).await;
    page.write("/cross").await;
    page.press_key("Enter", NONE).await;
    assert_eq!((page.count(PICKER), line(&page)), (1, "See ".to_owned()));
    page.press_labelled(SEGMENT, "Figures").await;
    assert_eq!(
        page.texts(ROWS),
        ["The red cardpage 1", "Picture with no captionpage 1"]
    );
    page.press_labelled(BUTTON, "Insert").await;
    page.press_on(ENTRY).await;
    page.press_labelled(SEGMENT, "Notes").await;
    assert_eq!(page.texts(ROWS), ["1. whypage 1"]);
    let row = page.el(ROWS);
    let _ = row
        .dispatch_event(&super::prose_page::mouse("dblclick"))
        .unwrap();
    page.settle().await;
    assert_eq!(shown(&page), some(&["The red card", "1"]));
    assert_eq!(line(&page), format!("{CARRIER}{CARRIER}See "));
}

/// `PROSE-UI-583`: the picker asks what the reference shows. Own words that
/// hold none insert nothing.
#[wasm_bindgen_test]
async fn the_picker_asks_what_the_reference_shows() {
    let mut page = report().await;
    page.choose_in_palette("Cross reference").await;
    page.press_labelled(SEGMENT, "Page").await;
    page.press_labelled(BUTTON, "Insert").await;
    page.press_on(ENTRY).await;
    page.press_labelled(ROWS, "Results").await;
    page.press_labelled(SEGMENT, "Number").await;
    page.press_labelled(BUTTON, "Insert").await;
    page.press_on(ENTRY).await;
    page.press_labelled(SEGMENT, "Own words").await;
    page.type_in(OWN, "  ").await;
    page.press_key_in(OWN, "Enter", NONE).await;
    assert_eq!((page.count(PICKER), inserts(&page)), (1, 2));
    assert_eq!(
        page.count(".ambre-ref-picker .ambre-btn-primary:disabled"),
        1
    );
    page.type_in(OWN, "over there").await;
    page.press_key_in(OWN, "Enter", NONE).await;
    assert_eq!(shown(&page), some(&["1", "2", "over there"]));
}

/// `PROSE-UI-699`: Escape, Cancel and a press outside close the picker, and a
/// search that finds nothing offers no insert. None of them writes.
#[wasm_bindgen_test]
async fn the_picker_closes_and_writes_nothing() {
    let mut page = report().await;
    page.press_on(ENTRY).await;
    page.type_in(SEARCH, "zebra").await;
    assert_eq!(
        page.texts(".ambre-ref-picker [role='status']"),
        ["Nothing holds \"zebra\"."]
    );
    page.press_key_in(SEARCH, "Enter", NONE).await;
    assert_eq!(page.count(PICKER), 1);
    page.press_key_in(SEARCH, "Escape", NONE).await;
    assert_eq!(page.count(PICKER), 0);
    page.press_on(ENTRY).await;
    page.press_labelled(BUTTON, "Cancel").await;
    assert_eq!(page.count(PICKER), 0);
    page.press_on(ENTRY).await;
    super::prose_page::pointer_down(&page.el("canvas"));
    page.settle().await;
    assert_eq!((page.count(PICKER), inserts(&page)), (0, 0));
    page.write("on").await;
    assert_eq!(line(&page), "See on", "the keys are back in the page");
}

/// `PROSE-UI-694`: the keys are back in the page before the next frame, so
/// the letter typed right after Enter follows the reference. A second press
/// on the entry opens the picker again.
#[wasm_bindgen_test]
async fn a_letter_typed_right_after_the_pick_is_kept() {
    let mut page = report().await;
    page.press_on(ENTRY).await;
    let _ = super::page::send_key(&page.el(SEARCH), "Enter", NONE);
    assert!(
        page.el(".ambre-input").matches(":focus").unwrap(),
        "the page takes the next key"
    );
    page.write(",").await;
    assert_eq!(line(&page), format!("See {CARRIER},"));
    page.press_on(ENTRY).await;
    assert_eq!(page.count(PICKER), 1);
}

/// `PROSE-UI-583`: a reader is offered no picker, by the bar or the palette.
#[wasm_bindgen_test]
async fn a_reader_inserts_no_reference() {
    let mut page = report().await;
    page.give_role(ambre_bus::Role::Viewer).await;
    assert_eq!(page.count(ENTRY), 0);
    page.press_key("k", PRIMARY).await;
    let rows = page.texts(".ambre-palette-row");
    assert!(!rows.iter().any(|row| row.starts_with("Cross reference")));
}

/// `PROSE-UI-713`: a press shorter than a frame opens the picker again.
#[wasm_bindgen_test]
async fn the_picker_opens_again_after_a_close() {
    let mut page = report().await;
    for turn in 0..2 {
        super::walk::press(&super::page::el(ENTRY));
        page.settle().await;
        assert_eq!(super::page::all(PICKER).len(), 1, "press {turn}");
        page.press_key_in(SEARCH, "Escape", NONE).await;
        assert_eq!(super::page::all(PICKER).len(), 0, "Escape {turn}");
    }
}
