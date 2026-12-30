// ambre-app/src/shell/toile_text_bar_tests.rs
//
// Browser-tier tests of the bar over a text of Toile under edit, under the
// shell stylesheet, beside the phone surfaces of the page.

use ambre_bus::DocType;
use ambre_chrome::commands::Reading;
use ambre_chrome::{PhoneSheet, Selection};
use ambre_client_core::cover::{Cover, Surface};
use ambre_core::cell::CellVAlign;
use ambre_core::index::Len;
use ambre_core::{Char, Count, Css, Point, Px, TextAlign};
use ambre_toile::message::ElementStyle;
use ambre_toile::ui::floatbar::FloatBar;
use ambre_toile::ui::style::{StyleModel, Styled};
use ambre_toile::ui::text_shown::TextShown;
use leptos::prelude::*;
use wasm_bindgen_test::wasm_bindgen_test;

use super::phone_sheets::{Page, page};
use super::prose_phone::HEIGHT;

/// The model of one text, with `letters` when it is under edit.
fn text(letters: Option<Len<Char>>) -> StyleModel {
    StyleModel {
        chart: None,
        wire: None,
        text: Some(TextShown {
            paragraphs: ambre_toile::ui::text_shown::Paragraphs::Some,
            align: Reading::Uniform(TextAlign::Left),
            place: Reading::Uniform(CellVAlign::Top),
            list: Reading::Uniform(None),
            letters,
        }),
        base: ElementStyle::default(),
        mixed: Default::default(),
        on: letters.map_or(Styled::Elements(Vec::new()), |_| {
            Styled::Letters(ambre_core::id::Id::from_text("e".to_owned()))
        }),
        placement: None,
        lone: None,
        kinds: Vec::new(),
        drawn_size: None,
        marks: Default::default(),
        layout: None,
        combines: Default::default(),
        locks: Default::default(),
    }
}

/// The page of a board `width` wide with an element selected, its bar, and
/// what the bar covers.
async fn board(width: u32) -> (Page, RwSignal<Cover>, super::test_mount::Mounted) {
    let p = page(DocType::Toile, width, Some(Vec::new())).await;
    p.selection.set(Selection::Held);
    p.board.set(Some(text(None)));
    let (model, sheet) = (p.board, p.sheet);
    let at = Point::new(Px::<Css>::new(200.0), Px::<Css>::new(150.0));
    let bar = RwSignal::new(Some(FloatBar {
        at,
        count: Count::new(1),
        groups: ambre_toile::ui::menu::GroupHeld::NoGroup,
        locks: ambre_toile::ui::menu::LockMix::Unlocked,
        fill: None,
        mixed: Default::default(),
        lead: None,
    }));
    let cover = RwSignal::new(Cover::default());
    let handle = super::test_mount::mount_owned(p.inner.body().unwrap(), move || {
        view! {
            <ambre_toile::chrome::SelectionToolbar
                bar=bar
                model=model
                on_command=Callback::new(|_| {})
                edits=RwSignal::new(Vec::new())
                cover=cover
                sheet=sheet
            />
        }
    });
    leptos::task::tick().await;
    (p, cover, handle)
}

/// Whether the button named `label` of the bar takes a box.
fn has(p: &Page, label: &str) -> bool {
    let button = p.el(&format!(".toile-text-bar [aria-label=\"{label}\"]"));
    button.get_bounding_client_rect().width() > 0.0
}

/// `TOILE-UI-517`: on a phone the bar of a text under edit rests on the
/// on-screen keyboard, over the whole width. The quick sheet gives way, and
/// comes back at the close of the editor.
#[wasm_bindgen_test]
async fn on_a_phone_the_text_bar_rests_on_the_keyboard() {
    let (p, cover, _bar) = board(370).await;
    assert!(p.shown(".ambre-quick-sheet"));
    assert!(!p.shown(".ambre-selbar"), "an element has its quick sheet");

    p.board.set(Some(text(Some(Len::ZERO))));
    leptos::task::tick().await;
    assert!(!p.shown(".ambre-quick-sheet"), "the text bar replaces it");
    assert!(!p.shown(".ambre-fab"));
    let bar = p.el(".toile-text-bar");
    let rect = bar.get_bounding_client_rect();
    assert!((rect.bottom() - HEIGHT).abs() < 0.5, "{}", rect.bottom());
    assert!(rect.left().abs() < 0.5 && (rect.width() - 370.0).abs() < 0.5);
    assert!(
        f64::from(bar.scroll_width()) <= rect.width(),
        "each button has room"
    );
    for label in [
        "Bold",
        "Italic",
        "Underline",
        "Bulleted list",
        "Numbered list",
        "Formatting",
        "Hide the keyboard",
    ] {
        assert!(has(&p, label), "{label}");
    }
    assert!(!has(&p, "Strikethrough"), "the sheet holds it");
    assert_eq!(
        cover.get_untracked().of(Surface::ContextBar),
        None,
        "a bar under the text covers nothing above it"
    );
    bar.style().set_property("--keyboard", "250px").unwrap();
    let raised = bar.get_bounding_client_rect().bottom();
    assert!((raised - (HEIGHT - 250.0)).abs() < 0.5, "{raised}");

    p.board.set(Some(text(None)));
    leptos::task::tick().await;
    assert!(p.shown(".ambre-quick-sheet"));
}

/// `TOILE-UI-517`: `Aa` opens the sheet of the panel, which hides the
/// keyboard and takes the place of the bar. The keyboard key hides the
/// keyboard alone.
#[wasm_bindgen_test]
async fn the_two_keys_of_the_phone_bar_reach_the_sheet_and_the_keyboard() {
    let (p, _, _bar) = board(370).await;
    p.board.set(Some(text(Some(Len::ZERO))));
    leptos::task::tick().await;
    p.el(".toile-text-bar [aria-label=\"Formatting\"]").click();
    leptos::task::tick().await;
    assert_eq!(p.sheet.get_untracked(), PhoneSheet::Selection);
    assert!(p.shown(".ambre-ctx-panel"));
    assert!(!p.shown(".toile-text-bar"));
    p.sheet.set(PhoneSheet::Closed);
    leptos::task::tick().await;
    assert!(p.shown(".toile-text-bar"));
    assert!(!p.shown(".ambre-quick-sheet"));
}

/// `TOILE-UI-516`: a wider window keeps the bar over the text, with the
/// strikethrough and the colour, and without the two keys of a phone.
#[wasm_bindgen_test]
async fn a_wider_window_keeps_the_bar_over_the_text() {
    let (p, _, _bar) = board(800).await;
    p.board.set(Some(text(Some(Len::ZERO))));
    leptos::task::tick().await;
    let rect = p.el(".toile-text-bar").get_bounding_client_rect();
    assert!(rect.bottom() <= 150.0, "{}", rect.bottom());
    assert!(has(&p, "Bold") && has(&p, "Strikethrough"));
    assert!(!has(&p, "Formatting") && !has(&p, "Hide the keyboard"));
}
