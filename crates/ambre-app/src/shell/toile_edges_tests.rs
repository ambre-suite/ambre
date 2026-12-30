//! What a board lays out stays inside its canvas, its group or its window,
//! under the stylesheet of the shell.

use super::page::{all, el, labelled};
use super::toile_page::Page;
use super::walk::{Styled, Width};
use ambre_toile::chrome::PresenterPanel;
use ambre_toile::message::{Broadcast, PresentMode, SlidePosition};
use ambre_toile::ui::PanelState;
use leptos::prelude::*;
use wasm_bindgen_test::wasm_bindgen_test;

const BAR: &str = ".ambre-selbar";
/// Half a pixel, for the lengths a browser rounds.
const SLACK: f64 = 0.5;

/// The left, the top, the right and the bottom of `of` on the page.
fn edges(of: &web_sys::Element) -> [f64; 4] {
    let rect = of.get_bounding_client_rect();
    [rect.left(), rect.top(), rect.right(), rect.bottom()]
}

/// Whether `of` lies whole inside `[left, top, right, bottom]`.
fn lies_in(of: &web_sys::Element, room: [f64; 4]) -> bool {
    let at = edges(of);
    at[0] >= room[0] - SLACK
        && at[1] >= room[1] - SLACK
        && at[2] <= room[2] + SLACK
        && at[3] <= room[3] + SLACK
}

fn window_room() -> [f64; 4] {
    let length = |of: Result<wasm_bindgen::JsValue, _>| of.unwrap().as_f64().unwrap();
    let window = web_sys::window().unwrap();
    [
        0.0,
        0.0,
        length(window.inner_width()),
        length(window.inner_height()),
    ]
}

/// `TOILE-UI-596`, `TOILE-UI-598`: over a shape at an edge of the window and
/// over a frame taller than it, the bar shows whole. So does each list that
/// opens from it.
#[wasm_bindgen_test]
async fn the_bar_and_its_lists_stay_inside_the_window() {
    let _styled = Styled::whole(Width::Desktop).await;
    let mut page = Page::open().await;
    let room = window_room();
    // The canvas of the page is 1200 px wide, and centred on the origin.
    let (left, right) = (-600.0, room[2] - 600.0);
    page.put_frame((left + 5.0, -390.0), (60.0, 700.0)).await;
    page.put_frame((right - 65.0, -390.0), (60.0, 300.0)).await;
    for at in [left + 5.0, right - 65.0] {
        page.press_board((at, -250.0)).await;
        let bar = el(BAR);
        assert!(lies_in(&bar, room), "{at}: {:?} in {room:?}", edges(&bar));
        for list in ["Fill", "Stroke", "React"] {
            labelled(&format!("{BAR} button"), list).click();
            page.settle().await;
            let open = el(&format!("{BAR} .ambre-color-popover"));
            assert!(lies_in(&open, room), "{list}: {:?}", edges(&open));
            assert!(open.scroll_width() <= open.client_width(), "{list} is cut");
            labelled(&format!("{BAR} button"), list).click();
            page.settle().await;
        }
    }
}

/// `TOILE-UI-598`: a page lays out in another face until its own is loaded. A
/// list of the bar holds its texts in a wider one too, in both languages.
#[wasm_bindgen_test]
async fn a_list_of_the_bar_has_room_for_a_wider_face() {
    let _styled = Styled::whole(Width::Desktop).await;
    let page = super::page::document();
    let wide = page.create_element("style").unwrap();
    // DejaVu Sans draws a digit 0.06 em wider than the face of the test.
    wide.set_text_content(Some("*, ::after { letter-spacing: 0.06em !important; }"));
    page.head().unwrap().append_child(&wide).unwrap();
    let (mut opened, mut cut) = (0, Vec::new());
    for locale in ambre_chrome::commands::Locale::ALL {
        ambre_chrome::set_language(locale);
        let mut page = Page::open().await;
        page.select_shapes(&[0]).await;
        for button in all(&format!("{BAR} .ambre-color > button")) {
            button.click();
            page.settle().await;
            let open = el(&format!("{BAR} .ambre-color-popover"));
            opened += 1;
            if open.scroll_width() > open.client_width() {
                cut.push((locale, button.get_attribute("aria-label")));
            }
            button.click();
            page.settle().await;
        }
    }
    wide.remove();
    ambre_chrome::set_language(ambre_chrome::commands::Locale::En);
    assert_eq!(opened, 6, "the lists of three buttons, twice");
    assert!(cut.is_empty(), "{cut:?}");
}

/// `TOILE-UI-602`: a press on another shape moves the bar, and keeps its
/// buttons and those of the panel in the page.
#[wasm_bindgen_test]
async fn the_bar_and_the_panel_keep_their_buttons_over_another_shape() {
    let _styled = Styled::whole(Width::Desktop).await;
    let mut page = Page::open().await;
    page.select_shapes(&[0]).await;
    let (bar, delete) = (el(BAR), labelled(&format!("{BAR} button"), "Delete"));
    let sections = all(".ambre-ctx-panel .ambre-ctx-section-body");
    assert!(!sections.is_empty());
    let before = edges(&bar);
    page.press_board(super::toile_page::middle(1)).await;
    assert!(delete.is_connected());
    assert!(sections.iter().all(|section| section.is_connected()));
    assert_ne!(edges(&bar), before, "it follows the selection");
}

/// `TOILE-UI-606`: Lock, then Unlock, makes no entry again that stays in the
/// bar, and takes no other out of it than those a lock holds.
#[wasm_bindgen_test]
async fn an_entry_of_the_bar_stays_while_others_come_and_go() {
    let _styled = Styled::whole(Width::Desktop).await;
    let mut page = Page::open().await;
    page.select_shapes(&[0]).await;
    let of = |label: &str| labelled(&format!("{BAR} button"), label);
    let (bar, react, fill) = (el(BAR), of("React"), of("Fill"));
    of("Lock").click();
    page.settle().await;
    assert!(!fill.is_connected(), "a lock holds the fill");
    of("Unlock").click();
    page.settle().await;
    assert!(of("Fill").is_connected());
    assert!(react.is_connected() && bar.is_connected());
}

/// `TOILE-UI-607`: the title of a frame, typed or still its number, reads on
/// its ground in the deck and in both themes.
#[wasm_bindgen_test]
async fn the_title_of_a_frame_reads_in_the_deck() {
    let _styled = Styled::whole(Width::Desktop).await;
    let mut page = Page::open().await;
    page.put_frame((-100.0, 100.0), (200.0, 120.0)).await;
    page.choose_in_palette("Order the deck").await;
    let field = el(".ambre-deck-panel input.ambre-deck-name");
    let window = web_sys::window().unwrap();
    let said = |of: &web_sys::Element, part: &str, what: &str| {
        let style = window.get_computed_style_with_pseudo_elt(of, part);
        style.unwrap().unwrap().get_property_value(what).unwrap()
    };
    let ink = |of: &web_sys::Element, part: &str, what: &str| {
        let said = said(of, part, what);
        let parts: Vec<u8> = said
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|n| n.parse().ok())
            .collect();
        let [r, g, b] = parts[..] else {
            panic!("{what} is {said}")
        };
        ambre_core::Rgb::from_channels(r, g, b)
    };
    let root = document().document_element().unwrap();
    for theme in ["light", "dark"] {
        root.set_attribute("data-theme", theme).unwrap();
        let own = said(&field, "", "background-color");
        assert_eq!(own, "rgba(0, 0, 0, 0)", "the panel is its ground");
        let ground = ink(&el(".ambre-deck-panel"), "", "background-color");
        for part in ["", "::placeholder"] {
            let read = ink(&field, part, "color").contrast(ground);
            assert!(read >= 4.5, "{theme}, {part:?}: {read}");
        }
    }
    root.remove_attribute("data-theme").unwrap();
}

/// `TOILE-UI-600`: each segment of the Layout section lies in its group, in
/// both languages.
#[wasm_bindgen_test]
async fn the_seats_of_the_layout_lie_in_their_group() {
    use ambre_chrome::commands::Locale;
    let _styled = Styled::whole(Width::Desktop).await;
    for language in [Locale::En, Locale::Fr] {
        ambre_chrome::set_language(language);
        let mut page = Page::open().await;
        page.put_frame((-100.0, 100.0), (200.0, 120.0)).await;
        page.press_board((-100.0, 160.0)).await;
        page.press_on(".ambre-ctx-panel .ambre-segments > button:nth-child(2)")
            .await;
        let groups = all(".ambre-ctx-panel .ambre-segments");
        assert!(groups.len() >= 4, "{language:?}: {}", groups.len());
        for group in groups {
            for seat in seats_of(&group) {
                assert!(
                    lies_in(&seat, edges(&group)),
                    "{language:?} {:?}: {:?} in {:?}",
                    seat.get_attribute("aria-label").or(seat.text_content()),
                    edges(&seat),
                    edges(&group)
                );
            }
        }
        drop(page);
    }
    ambre_chrome::set_language(Locale::En);
}

fn seats_of(group: &web_sys::Element) -> Vec<web_sys::Element> {
    let seats = group.children();
    (0..seats.length())
        .filter_map(|at| seats.item(at))
        .collect()
}

/// `TOILE-UI-601`: on a phone each button of the bar of the show lies in the
/// window.
#[wasm_bindgen_test]
async fn on_a_phone_the_bar_of_the_show_lies_in_the_window() {
    let (_frame, inner) = super::prose_phone::styled_frame(360);
    let _bar = super::test_mount::mount_owned(inner.body().unwrap(), move || {
        view! {
            <PresenterPanel
                open=RwSignal::new(PresentMode::Presenting)
                slide=RwSignal::new(SlidePosition::new(
                    ambre_core::index::Pos::new(11),
                    ambre_core::index::Len::new(24),
                ))
                notes=RwSignal::new(String::new())
                broadcasting=RwSignal::new(Broadcast::Private)
                show_bar=RwSignal::new(Default::default())
                show_intent=RwSignal::new(None)
                motion=RwSignal::new(Default::default())
                presenter_view=RwSignal::new(PanelState::Closed)
                on_intent=Callback::new(|_| {})
            />
        }
    });
    leptos::task::tick().await;
    let buttons = inner
        .query_selector_all(".ambre-presenter-nav button")
        .unwrap();
    assert!(buttons.length() >= 8);
    for at in 0..buttons.length() {
        use wasm_bindgen::JsCast;
        let button: web_sys::Element = buttons.item(at).unwrap().unchecked_into();
        assert!(
            lies_in(&button, [0.0, 0.0, 360.0, f64::MAX]),
            "{:?}: {:?}",
            button.get_attribute("aria-label"),
            edges(&button)
        );
    }
}
