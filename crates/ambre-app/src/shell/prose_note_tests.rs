//! The footnotes of a text document, from the press, the menu row or the key
//! to the document.

use super::prose_page::Page;
use ambre_canvas::{InputEvent, PointerButton};
use ambre_chrome::commands::ModifierKeys;
use ambre_core::index::Pos;
use ambre_core::{Doc, Point, Px, View};
use ambre_draw::HitTest as _;
use ambre_prose::logic::document::CARRIER;
use ambre_prose::message::{BlockId, EditMode};
use leptos::prelude::GetUntracked as _;
use wasm_bindgen_test::wasm_bindgen_test;

const NONE: ambre_core::Flags<ModifierKeys> = ModifierKeys::NONE;
const PRIMARY: ambre_core::Flags<ModifierKeys> = ModifierKeys::PRIMARY;
const ENTRY: &str = ".ambre-creation-bar [aria-label='Footnote']";
const TIP: &str = ".ambre-prose-note-tip";
const PANEL: &str = ".ambre-ctx-panel";

/// A page of `Hello world` whose first word calls a note that reads `why`.
/// The caret is in the note.
async fn noted() -> Page {
    let mut page = Page::with(&["Hello world"]).await;
    page.press_key("Home", PRIMARY).await;
    page.press_key("ArrowDown", NONE).await;
    for _ in 0..5 {
        page.press_key("ArrowRight", NONE).await;
    }
    page.press_on(ENTRY).await;
    page.write("why").await;
    super::page::wait(700).await;
    page.settle_later().await;
    page
}

fn notes(page: &Page) -> Vec<(Option<u32>, String)> {
    let notes = page.state.footnotes().into_iter();
    notes
        .map(|note| (note.ordinal.map(|n| n.get()), note.text))
        .collect()
}

/// The middle of the call of [`noted`]: from there on, a press lands after it.
fn call(page: &Page) -> Point<Px<View>> {
    let body = page.state.root_blocks()[1];
    let x = page.point_of(body, 6).x;
    // `point_of` answers a point under the line. The first height that hits
    // the paragraph is its top.
    page.view(|view| {
        let hits = |y: &f32| {
            let hit = view.state().hit_test(Point::new(x, Px::<View>::new(*y)));
            hit.is_some_and(|(block, _)| block == body)
        };
        let top = (0..900).map(|y| y as f32).find(hits).expect("the line");
        Point::new(x, Px::<View>::new(top + 8.0))
    })
}

/// A point of the first line of the note, `x` from the left of the text.
fn in_note(page: &Page, x: f32) -> Point<Px<View>> {
    page.view(|view| {
        let state = view.state();
        let bottom = state.shaped.layout.first_part.body_top()
            + state.shaped.layout.first_part.body_height();
        let left = state.shaped.layout.first_part.sheet.margin_left + Px::<Doc>::new(x);
        let y = bottom - Px::<Doc>::new(6.0);
        state
            .column
            .doc_to_screen(&state.viewport, Pos::ZERO, left, y)
    })
}

fn caret(page: &Page) -> Option<(BlockId, u32)> {
    page.view(|view| {
        let cursor = view.state().cursor?;
        Some((cursor.block_id, cursor.offset.get()))
    })
}

/// `PROSE-UI-621`, `PROSE-UI-625`: the entry of the creation bar puts the
/// number at the caret and the caret in the note, which the panel names.
#[wasm_bindgen_test]
async fn the_entry_of_the_creation_bar_adds_a_note() {
    let page = noted().await;
    assert_eq!(page.text(), format!("Hello{CARRIER} world"));
    assert_eq!(notes(&page), [(Some(1), "why".to_owned())]);
    let panel = page.texts(PANEL).join(" ");
    assert!(panel.contains("Footnote 1"), "{panel}");
}

/// `PROSE-UI-621`, `PROSE-UI-624`: `Ctrl+Alt+F` adds a note, and Escape goes
/// back after its number.
#[wasm_bindgen_test]
async fn the_chord_adds_a_note_and_escape_goes_back() {
    let mut page = Page::with(&["Hello"]).await;
    page.press_key("End", PRIMARY).await;
    page.press_key("f", ModifierKeys::PRIMARY_ALT).await;
    page.write("why").await;
    page.press_key("Escape", NONE).await;
    page.write("!").await;
    assert_eq!(page.text(), format!("Hello{CARRIER}!"));
    assert_eq!(notes(&page), [(Some(1), "why".to_owned())]);
}

/// `PROSE-UI-629`: the empty note says what to write in it.
#[wasm_bindgen_test]
async fn an_empty_note_says_what_to_write() {
    const HINT: &str = ".ambre-prose-band-hint";
    let mut page = Page::with(&["Hello"]).await;
    page.press_key("End", PRIMARY).await;
    page.press_on(ENTRY).await;
    assert_eq!(page.texts(HINT), ["Write the note"]);
    page.write("w").await;
    assert_eq!(page.count(HINT), 0);
}

/// `PROSE-UI-623`, `PROSE-UI-624`, `PROSE-UI-626`: the pointer over the
/// number shows the note, and a press goes to it. A press on the number of
/// the note goes back.
#[wasm_bindgen_test]
async fn the_number_shows_its_note_and_a_press_goes_there_and_back() {
    let mut page = noted().await;
    let note = caret(&page).expect("a caret").0;
    page.press_key("Escape", NONE).await;
    let at = call(&page);
    page.raise(InputEvent::PointerMove { at }).await;
    assert_eq!(page.texts(TIP), ["why"]);
    page.press_at(at, PointerButton::Primary).await;
    assert_eq!(caret(&page), Some((note, 3)));
    assert_eq!(page.count(TIP), 0);
    page.press_at(in_note(&page, 2.0), PointerButton::Primary)
        .await;
    let body = page.state.root_blocks()[1];
    assert_eq!(caret(&page), Some((body, 6)));
}

/// `PROSE-UI-630`, `PROSE-UI-631`, `PROSE-UI-632`: a right press in the note
/// opens a menu that goes to its number, and one that deletes it.
#[wasm_bindgen_test]
async fn the_menu_of_a_note_goes_to_its_number_and_deletes_it() {
    let mut page = noted().await;
    page.press_key("Escape", NONE).await;
    page.right_press(in_note(&page, 20.0)).await;
    let menu = page.menu();
    assert!(menu.ends_with(&["Go to its number".into(), "Delete footnote".into()]));
    page.press_labelled(".ambre-ctx-item", "Go to its number")
        .await;
    let body = page.state.root_blocks()[1];
    assert_eq!(caret(&page), Some((body, 6)));
    page.right_press(in_note(&page, 20.0)).await;
    page.press_labelled(".ambre-ctx-item", "Delete footnote")
        .await;
    assert_eq!(page.text(), "Hello world");
    assert_eq!(notes(&page), []);
}

/// `PROSE-UI-633`: a note whose number is deleted shows in the panel, and its
/// Delete button removes it.
#[wasm_bindgen_test]
async fn the_panel_lists_a_note_with_no_number() {
    const ROW: &str = ".ambre-prose-lost-note";
    let mut page = noted().await;
    page.press_key("Escape", NONE).await;
    assert_eq!(page.count(ROW), 0);
    page.press_key("Backspace", NONE).await;
    super::page::wait(700).await;
    page.settle_later().await;
    assert_eq!(notes(&page), [(None, "why".to_owned())]);
    assert_eq!(page.count(ROW), 1);
    assert!(page.texts(ROW)[0].starts_with("why"));
    page.press_labelled(".ambre-prose-lost-note button", "Delete")
        .await;
    assert_eq!(notes(&page), []);
    assert_eq!(page.count(ROW), 0);
}

/// `PROSE-UI-622`, `PROSE-UI-632`: while the user suggests changes, the
/// entry is off and says why, and the menu of a note deletes nothing.
#[wasm_bindgen_test]
async fn a_suggestion_holds_no_footnote() {
    let mut page = noted().await;
    page.press_key("Escape", NONE).await;
    page.choose_in_palette("Suggest changes").await;
    assert_eq!(page.prose.mode.get_untracked(), EditMode::Suggesting);
    let off =
        page.all(".ambre-creation-bar button:disabled:not([aria-label='Select some text first'])");
    let names: Vec<_> = off
        .iter()
        .filter_map(|el| el.get_attribute("aria-label"))
        .collect();
    let mut off = [
        "Footnote: off while you suggest changes",
        "Cross reference: off while you suggest changes",
    ];
    off.sort_unstable();
    let mut names = names;
    names.sort_unstable();
    assert_eq!(names, off);
    page.right_press(in_note(&page, 20.0)).await;
    page.press_labelled(".ambre-ctx-item", "Delete footnote")
        .await;
    assert_eq!(notes(&page), [(Some(1), "why".to_owned())]);
}

/// `PROSE-UI-636`: a reader sees the note over its number and both jumps. No
/// control of their page writes a note.
#[wasm_bindgen_test]
async fn a_reader_reads_the_notes_and_deletes_none() {
    let mut page = noted().await;
    page.press_key("Escape", NONE).await;
    page.give_role(ambre_bus::Role::Viewer).await;
    let at = call(&page);
    page.raise(InputEvent::PointerMove { at }).await;
    assert_eq!(page.texts(TIP), ["why"]);
    page.right_press(in_note(&page, 20.0)).await;
    let menu = page.menu();
    assert!(menu.contains(&"Go to its number".to_owned()), "{menu:?}");
    assert!(!menu.contains(&"Delete footnote".to_owned()), "{menu:?}");
    assert_eq!(page.count(ENTRY), 0);
}

/// `PROSE-UI-634`: the bar of a phone offers the marks of a note and the way
/// back to the text.
#[wasm_bindgen_test]
async fn the_phone_bar_of_a_note_goes_back_to_the_text() {
    const BAR: &str = ".ambre-prose-text-bar button";
    let mut page = noted().await;
    let names: Vec<_> = page
        .all(BAR)
        .iter()
        .filter_map(|el| el.get_attribute("aria-label"))
        .collect();
    assert_eq!(names, ["Bold", "Italic", "Link"]);
    page.press_labelled(BAR, "Back to the text").await;
    let body = page.state.root_blocks()[1];
    assert_eq!(caret(&page), Some((body, 6)));
}
