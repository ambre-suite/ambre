//! The suggestions of a text document, from the key or the press to the
//! document.

use super::prose_page::Page;
use ambre_canvas::InputEvent;
use ambre_chrome::commands::ModifierKeys;
use ambre_core::{Flags, Point, Px, View};
use ambre_prose::message::SuggestionKind;
use leptos::prelude::GetUntracked as _;
use wasm_bindgen_test::wasm_bindgen_test;

const NONE: Flags<ModifierKeys> = ModifierKeys::NONE;
const PRIMARY: Flags<ModifierKeys> = ModifierKeys::PRIMARY;
const CHIP: &str = ".ambre-mode-chip";
const MODE: &str = ".ambre-mode-chip-label";
const POPOVER: &str = ".ambre-prose-suggestion button";
const PANEL: &str = ".ambre-ctx-panel";

/// The letters the document holds as suggestions, each with its kind.
fn pending(page: &Page) -> Vec<(SuggestionKind, u32)> {
    let spans = page.state.suggestions().into_iter().flat_map(|s| s.spans);
    spans
        .map(|span| (span.kind, span.end.get() - span.start.get()))
        .collect()
}

/// Wait until the page holds the list of what was typed last.
async fn rest(page: &mut Page) {
    super::page::wait(700).await;
    page.settle_later().await;
}

/// A page that reads "Hello", with " you" suggested after it and the caret at
/// the end.
async fn suggested() -> Page {
    let mut page = Page::with(&["Hello"]).await;
    page.press_key("End", PRIMARY).await;
    page.press_on(CHIP).await;
    page.write(" you").await;
    rest(&mut page).await;
    assert_eq!(pending(&page), [(SuggestionKind::Insertion, 4)]);
    page
}

/// The middle of the suggestion the popover shows for, on the canvas.
fn shown_at(page: &Page) -> Point<Px<View>> {
    let shown = page.prose.hovered.get_untracked();
    let rect = shown.expect("a suggestion shows its popover").rect;
    let mid = |from: Px<View>, to: Px<View>| Px::new(f32::midpoint(from.get(), to.get()));
    Point::new(mid(rect.x0, rect.x1), mid(rect.y0, rect.y1))
}

/// `PROSE-UI-332`, `PROSE-UI-329`, `PROSE-FEAT-263`, `PROSE-FEAT-264`: the
/// chip, the chord and the palette each turn the mode on, then off. The chip
/// says which one is on, and what is typed next follows it (`PROSE-FEAT-265`).
#[wasm_bindgen_test]
async fn each_way_in_turns_the_mode_on_then_off() {
    async fn turn(page: &mut Page, way: &str) {
        match way {
            "chip" => page.press_on(CHIP).await,
            "chord" => {
                let mods = ModifierKeys::PRIMARY_ALT.with(ModifierKeys::SHIFT);
                page.press_key("z", mods).await;
            }
            _ => page.choose_in_palette("Suggest changes").await,
        }
    }
    for way in ["chip", "chord", "palette"] {
        let mut page = Page::with(&["Hello"]).await;
        page.press_key("End", PRIMARY).await;
        assert_eq!(page.texts(MODE)[0], "Editing");
        turn(&mut page, way).await;
        assert_eq!(page.texts(MODE)[0], "Suggesting", "{way}");
        page.write("ab").await;
        assert_eq!(pending(&page), [(SuggestionKind::Insertion, 2)], "{way}");
        turn(&mut page, way).await;
        assert_eq!(page.texts(MODE)[0], "Editing", "{way}");
        page.write("c").await;
        assert_eq!(page.text(), "Helloabc");
        assert_eq!(pending(&page), [(SuggestionKind::Insertion, 2)], "{way}");
    }
}

/// `PROSE-FEAT-087`, `PROSE-FEAT-088`, `PROSE-UI-730`: Backspace takes out the user's own
/// suggested letter, then marks the letters that were there before.
#[wasm_bindgen_test]
async fn backspace_marks_the_text_and_takes_out_a_suggested_letter() {
    let mut page = Page::with(&["Hello"]).await;
    page.press_key("End", PRIMARY).await;
    page.press_on(CHIP).await;
    page.write("!").await;
    page.press_key("Backspace", NONE).await;
    assert_eq!((page.text().as_str(), pending(&page)), ("Hello", vec![]));
    page.press_key("Backspace", NONE).await;
    page.press_key("Backspace", NONE).await;
    assert_eq!(page.text(), "Hello", "the letters stay until an accept");
    assert_eq!(pending(&page), [(SuggestionKind::Deletion, 2)]);
}

/// `PROSE-UI-148`, `PROSE-FEAT-269`, `PROSE-FEAT-004`: the pointer over a
/// suggestion shows Accept and Reject. One keeps the text, and the other
/// takes it out. Both end the suggestion.
#[wasm_bindgen_test]
async fn the_pointer_over_a_suggestion_offers_to_accept_or_reject_it() {
    for (label, text) in [("Accept", "Hello you"), ("Reject", "Hello")] {
        let mut page = suggested().await;
        page.press_key("ArrowLeft", NONE).await;
        let at = shown_at(&page);
        page.press_key("Home", PRIMARY).await;
        assert_eq!(page.count(POPOVER), 0, "neither the pointer nor the caret");
        page.raise(InputEvent::PointerMove { at }).await;
        assert_eq!(page.texts(POPOVER), ["Accept", "Reject"]);
        page.press_labelled(POPOVER, label).await;
        rest(&mut page).await;
        assert_eq!((page.text().as_str(), pending(&page)), (text, vec![]));
        assert_eq!(page.count(POPOVER), 0, "{label}");
    }
}

/// `PROSE-UI-272`, `PROSE-UI-273`: the caret in a suggestion shows the same
/// two buttons and a section of the panel. The two commands of the palette
/// decide on that suggestion.
#[wasm_bindgen_test]
async fn the_caret_in_a_suggestion_offers_to_accept_or_reject_it() {
    for (label, text) in [
        ("Accept the suggestion", "Hello you"),
        ("Reject the suggestion", "Hello"),
    ] {
        let mut page = suggested().await;
        assert_eq!(page.count(POPOVER), 0, "the caret stands after it");
        for _ in 0..2 {
            page.press_key("ArrowLeft", NONE).await;
        }
        assert_eq!(page.texts(POPOVER), ["Accept", "Reject"]);
        let panel = page.texts(PANEL).join(" ");
        assert!(panel.contains(label), "{panel}");
        page.choose_in_palette(label).await;
        rest(&mut page).await;
        assert_eq!((page.text().as_str(), pending(&page)), (text, vec![]));
        assert_eq!(page.count(POPOVER), 0, "{label}");
    }
}
