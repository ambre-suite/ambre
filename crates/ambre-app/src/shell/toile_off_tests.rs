//! The commands of a board that cannot run on the selection, off in each
//! surface.

use super::toile_page::Page;
use ambre_chrome::commands::ModifierKeys;
use wasm_bindgen_test::wasm_bindgen_test;

const NONE: ambre_core::Flags<ModifierKeys> = ModifierKeys::NONE;
const NOTHING: &str = "Select an object first";

/// What the palette says once the row `label` is pressed, and the palette
/// closed again.
async fn said(page: &mut Page, label: &str) -> String {
    page.choose_in_palette(label).await;
    let said = super::page::texts(".ambre-palette-said").join(" ");
    super::page::send_key(&super::page::el(".ambre-palette-query"), "Escape", NONE);
    page.settle().await;
    said
}

/// `TOILE-UI-593`: the palette says what each command waits for, and nothing
/// is written.
#[wasm_bindgen_test]
async fn each_selection_says_what_it_lacks() {
    let mut page = Page::open().await;
    let _ = page.acts();
    for (label, why) in [
        ("Duplicate", NOTHING),
        ("Lock", NOTHING),
        ("Zoom to selection", NOTHING),
        ("Vote", "Select one note first"),
        ("Elbow line", "Select an arrow first"),
        ("Redo", "There is nothing to redo"),
    ] {
        assert_eq!(said(&mut page, label).await, why, "{label}");
    }
    page.select_shapes(&[0, 1]).await;
    assert_eq!(
        said(&mut page, "Distribute vertically").await,
        "Select three objects or more first"
    );
    let distribute = "[aria-label='Distribute vertically']";
    assert!(super::page::el(distribute).has_attribute("disabled"));
    assert!(page.acts().is_empty(), "nothing is written");
    page.select_shapes(&[0, 1, 2]).await;
    assert!(!super::page::el(distribute).has_attribute("disabled"));
}

/// `TOILE-UI-594`: two shapes apart keep their outline, and a notice says why.
#[wasm_bindgen_test]
async fn shapes_that_do_not_overlap_say_so() {
    let mut page = Page::open().await;
    page.select_shapes(&[0, 1]).await;
    let before = page.elements().len();
    page.choose_in_palette("Intersect").await;
    assert_eq!(page.told, ["The shapes do not overlap"]);
    assert_eq!(page.elements().len(), before);
}

/// `TOILE-UI-599`: over a locked shape, each chord of the panel says why
/// nothing happens. It writes nothing.
#[wasm_bindgen_test]
async fn a_chord_over_a_locked_shape_says_why() {
    let mut page = Page::open().await;
    page.select_shapes(&[1]).await;
    page.choose_in_palette("Lock").await;
    let _ = page.acts();
    let shifted = ModifierKeys::PRIMARY.with(ModifierKeys::SHIFT);
    for (key, mods) in [
        ("L", shifted),
        ("[", shifted),
        ("]", shifted),
        ("[", ModifierKeys::PRIMARY),
        ("]", ModifierKeys::PRIMARY),
    ] {
        page.told.clear();
        page.press_key(key, mods).await;
        assert_eq!(page.told, ["The selection is locked"], "{key}");
        assert!(page.acts().is_empty(), "{key}");
    }
}
