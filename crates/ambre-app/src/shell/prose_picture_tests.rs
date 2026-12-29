//! The selected picture of a text document, from the press, the menu row or
//! the field to the document.

use super::prose_page::{Page, append};
use ambre_canvas::PointerButton;
use ambre_chrome::commands::ModifierKeys;
use ambre_core::{Point, Px, Size, Validated, View};
use ambre_prose::message::{Align, BlockInit, ProseCommand};
use wasm_bindgen_test::wasm_bindgen_test;

const NONE: ambre_core::Flags<ModifierKeys> = ModifierKeys::NONE;
const PRIMARY: ambre_core::Flags<ModifierKeys> = ModifierKeys::PRIMARY;
const ALT: &str = ".ambre-ctx-panel textarea";
const CAPTION: &str = ".ambre-ctx-panel input.ambre-prose-words";
const HELP: &str = ".ambre-prose-words-help";

/// Press the picture with `button`, under the first paragraph. Answers where.
async fn select(page: &mut Page, button: PointerButton) -> Point<Px<View>> {
    let blocks = page.state.root_blocks();
    let above = page.point_of(blocks[1], 3);
    let at = Point::new(above.x, above.y + Px::new(60.0));
    if button == PointerButton::Secondary {
        page.right_press(at).await;
    } else {
        page.press_at(at, button).await;
    }
    assert!(picture(page), "the press selects the picture");
    at
}

/// Whether a picture is selected.
fn picture(page: &Page) -> bool {
    page.view(|view| view.state().toolbar().picture.is_some())
}

/// The alternative text and the caption the page holds for the selected
/// picture.
fn words(page: &Page) -> (String, String) {
    page.view(|view| {
        let words = view.state().picture_words().expect("a selected picture");
        (
            words.alt.as_str().to_owned(),
            words.caption.as_str().to_owned(),
        )
    })
}

/// How many commands of the page wrote a text of a picture.
fn writes(page: &Page) -> usize {
    let texts = page.sent.iter().filter(|command| {
        matches!(
            command,
            ProseCommand::SetImageAlt { .. } | ProseCommand::SetImageCaption { .. }
        )
    });
    texts.count()
}

/// A picture between two paragraphs.
async fn picture_page() -> Page {
    Page::of(|state| {
        let _ = append(state, BlockInit::Paragraph, "Before");
        let first = state.root_blocks()[1];
        let _ = state.insert_picture(
            None,
            Some(first),
            &Validated::parse("a".repeat(64)).unwrap(),
            &Validated::default(),
            Size::new(Px::new(400.0), Px::new(200.0)),
        );
        let _ = append(state, BlockInit::Paragraph, "After");
    })
    .await
}

fn blur(page: &Page, field: &str) {
    page.el(field).blur().unwrap();
}

/// `PROSE-UI-581`, `PROSE-UI-642`, `PROSE-UI-643`, `PROSE-UI-644`: with a picture
/// selected the panel is its own. Leaving a field writes its text on the picture, and one
/// undo takes back one text.
#[wasm_bindgen_test]
async fn the_fields_of_a_picture_write_its_two_texts() {
    let mut page = picture_page().await;
    let _ = select(&mut page, PointerButton::Primary).await;
    assert_eq!(page.count(HELP), 1);
    assert_eq!(page.count(".ambre-ctx-panel [aria-label='Bold']"), 0);
    page.el(ALT).focus().unwrap();
    page.type_in(ALT, "A red card on a door").await;
    assert_eq!(page.count(HELP), 0);
    assert_eq!(writes(&page), 0, "a letter writes nothing");
    blur(&page, ALT);
    page.settle().await;
    page.el(CAPTION).focus().unwrap();
    page.type_in(CAPTION, "Figure 1").await;
    blur(&page, CAPTION);
    page.settle().await;
    let both = ("A red card on a door".to_owned(), "Figure 1".to_owned());
    assert_eq!(words(&page), both);
    assert_eq!(writes(&page), 2);
    page.press_control("Centre").await;
    let align = page.view(|view| view.state().toolbar().picture.and_then(|p| p.align));
    assert_eq!(align.map(|a| a.of_text()), Some(Align::Center));
    page.press_key("z", PRIMARY).await;
    page.press_key("z", PRIMARY).await;
    let _ = select(&mut page, PointerButton::Primary).await;
    assert_eq!(words(&page), (both.0, String::new()));
    assert_eq!(page.value(CAPTION), "");
}

/// `PROSE-UI-643`, `PROSE-UI-646`: Enter writes the text once, though the user
/// leaves the field after it. Escape brings back the text the picture has, and writes nothing.
#[wasm_bindgen_test]
async fn enter_writes_a_text_of_a_picture_and_escape_brings_it_back() {
    let mut page = picture_page().await;
    let at = select(&mut page, PointerButton::Primary).await;
    page.el(CAPTION).focus().unwrap();
    page.type_in(CAPTION, "Figure 1").await;
    page.press_key_in(CAPTION, "Enter", NONE).await;
    assert_eq!(words(&page).1, "Figure 1");
    page.type_in(CAPTION, "Figure 12").await;
    page.press_key_in(CAPTION, "Escape", NONE).await;
    assert_eq!(page.value(CAPTION), "Figure 1");
    blur(&page, CAPTION);
    page.settle().await;
    assert_eq!(writes(&page), 1);
    // A press elsewhere leaves the field, whose text goes to its picture.
    page.el(CAPTION).focus().unwrap();
    page.type_in(CAPTION, "Figure 2").await;
    blur(&page, CAPTION);
    page.press_at(Point::new(at.x, Px::new(700.0)), PointerButton::Primary)
        .await;
    assert!(!picture(&page));
    let _ = select(&mut page, PointerButton::Primary).await;
    assert_eq!(words(&page).1, "Figure 2");
}

/// `PROSE-UI-645`, `PROSE-UI-647`: a right press on a picture opens its menu. Two entries go to
/// their field, and the last one deletes the picture.
#[wasm_bindgen_test]
async fn the_menu_of_a_picture_reaches_its_texts_and_deletes_it() {
    let mut page = picture_page().await;
    let _ = select(&mut page, PointerButton::Secondary).await;
    let menu = page.menu().join(" ");
    assert!(
        menu.contains("Copy") && !menu.contains("Bold"),
        "the menu of a picture: {menu}"
    );
    let rows = page.texts(".ambre-ctx-item");
    let delete = rows.iter().find(|row| row.starts_with("Delete picture"));
    assert!(
        delete.is_some_and(|row| row.ends_with("Del") || row.ends_with("Delete")),
        "the delete shows its key: {rows:?}"
    );
    for (entry, field) in [("Alternative text", ALT), ("Caption", CAPTION)] {
        page.press_key("ContextMenu", NONE).await;
        page.press_labelled(".ambre-ctx-item", entry).await;
        page.settle_later().await;
        let focused = super::page::document().active_element().unwrap();
        assert!(focused.is_same_node(Some(&page.el(field))), "{entry}");
    }
    page.choose_in_menu("Delete picture").await;
    assert!(!picture(&page));
    assert_eq!(page.state.root_blocks().len(), 3);
}

/// `PROSE-UI-644`: a reader is offered no field.
#[wasm_bindgen_test]
async fn a_reader_is_offered_no_field_of_a_picture() {
    let mut page = picture_page().await;
    let _ = select(&mut page, PointerButton::Primary).await;
    page.give_role(ambre_bus::Role::Viewer).await;
    assert_eq!((page.count(ALT), page.count(CAPTION)), (0, 0));
}

/// `PROSE-UI-739`: with a picture selected, the creation bar and the palette
/// show Cross reference off and say why. The caret back in the text, the entry
/// opens its picker.
#[wasm_bindgen_test]
async fn a_selected_picture_takes_no_cross_reference_and_says_so() {
    const WHY: &str = "Put the caret in a text first";
    const REFERENCE: &str = ".ambre-creation-bar [aria-label='Cross reference']";
    let mut page = picture_page().await;
    select(&mut page, PointerButton::Primary).await;
    // An entry that is off reads its reason in place of its name. The entry
    // of the special characters gives the same reason.
    let off = format!(".ambre-creation-bar button[aria-label='{WHY}']:disabled");
    assert_eq!((page.count(REFERENCE), page.count(&off)), (0, 2));
    page.choose_in_palette("Cross reference").await;
    assert_eq!(page.texts(".ambre-palette-said"), [WHY]);
    let asked = |page: &Page| {
        let mut sent = page.sent.iter();
        sent.any(|command| matches!(command, ProseCommand::ListRefTargets))
    };
    assert!(!asked(&page), "{:?}", page.sent);
    page.press_key_in(".ambre-palette-query", "Escape", NONE)
        .await;
    page.press_key("ArrowUp", NONE).await;
    page.press_on(REFERENCE).await;
    assert!(asked(&page), "{:?}", page.sent);
}
