//! The controls of a sheet that stay on the page keep their element while the
//! sheet around them changes (`CHROME-753`).

use super::trame_page::{Page, cell};
use ambre_chrome::commands::ModifierKeys;
use ambre_core::index::Pos;
use leptos::prelude::*;
use wasm_bindgen_test::wasm_bindgen_test;

/// Two columns under a header.
const CELLS: &[(u32, u32, &str)] = &[
    (0, 0, "Town"),
    (0, 1, "Visits"),
    (1, 0, "Lyon"),
    (1, 1, "3"),
    (2, 0, "Brest"),
    (2, 1, "1"),
];

/// Two columns of figures under their headers.
const TWO_SERIES: &[(u32, u32, &str)] = &[
    (0, 0, "Town"),
    (0, 1, "Visits"),
    (0, 2, "Sales"),
    (1, 0, "Lyon"),
    (1, 1, "3"),
    (1, 2, "30"),
    (2, 0, "Brest"),
    (2, 1, "1"),
    (2, 2, "12"),
];

/// Each element of `held` still stands in the page, `when` telling why it may
/// not.
fn kept(held: &[web_sys::HtmlElement], when: &str) {
    assert!(!held.is_empty(), "nothing was held: {when}");
    let gone = held.iter().filter(|el| !el.is_connected());
    let gone: Vec<_> = gone.map(|el| el.outer_html()).collect();
    assert!(gone.is_empty(), "{when}: built again {gone:?}");
}

/// The list of the sheets comes again with each write of a member. A rename
/// and a new sheet change the tabs they name.
#[wasm_bindgen_test]
async fn the_tabs_stay_while_a_member_writes() {
    let mut page = Page::with(CELLS).await;
    let held = page.all("button.tab");
    page.sheets.update(|_| {});
    page.settle().await;
    kept(&held, "the same list again");
    page.sheets.update(|tabs| {
        let mut other = tabs[0].clone();
        tabs[0].name = ambre_trame::message::SheetName::new("Towns").unwrap();
        other.id = ambre_core::id::Id::from_text("other".to_owned());
        tabs.insert(0, other);
    });
    page.settle().await;
    kept(&held, "another name and another place");
    assert_eq!(page.texts("button.tab"), ["Sheet1", "Towns"]);
}

/// The bar of a range follows its anchor.
#[wasm_bindgen_test]
async fn the_bar_of_a_range_stays_while_the_range_grows() {
    let mut page = Page::with(CELLS).await;
    page.select_range((1, 0), (2, 1)).await;
    let held = page.all(".ambre-range-bar button");
    let place = |page: &Page| page.el(".ambre-format-bar").get_attribute("style");
    let before = place(&page);
    page.press_key("ArrowRight", ModifierKeys::SHIFT).await;
    page.settle().await;
    assert_ne!(place(&page), before, "the bar did not follow the range");
    kept(&held, "a wider range");
    page.press_point(cell(0, 0)).await;
    assert!(
        page.all(".ambre-format-bar").is_empty(),
        "one cell has no bar"
    );
}

/// The bar of a chart follows it, and the line of a series keeps its buttons
/// under each kind of chart.
#[wasm_bindgen_test]
async fn the_controls_of_a_chart_stay_while_it_changes() {
    let mut page = Page::with(CELLS).await;
    page.select_range((0, 0), (2, 1)).await;
    page.choose_in_palette("Insert a chart").await;
    page.settle().await;
    let bar = page.all(".ambre-chart-bar button");
    let acts = page.all(".ambre-trame-rule-act");
    page.press_key("ArrowRight", ModifierKeys::NONE).await;
    page.settle().await;
    kept(&bar, "a chart one step to the right");
    for kind in ["Lines", "Pie", "Columns"] {
        page.press_labelled(".ambre-chart-bar button", kind).await;
        page.settle().await;
        kept(&acts, kind);
        kept(&bar, kind);
    }
}

/// A member renames a series: its colour, its lists and its buttons take the
/// new name and stay.
#[wasm_bindgen_test]
async fn the_controls_of_a_series_stay_when_its_name_changes() {
    let mut page = Page::with(TWO_SERIES).await;
    page.select_range((0, 0), (2, 2)).await;
    page.choose_in_palette("Insert a chart").await;
    page.settle().await;
    page.press_labelled(".ambre-chart-bar button", "Combined")
        .await;
    page.settle().await;
    let held = page.all(".ambre-trame-rule button");
    let names = |held: &[web_sys::HtmlElement], of: &str| {
        let names = held.iter().filter_map(|el| el.get_attribute("aria-label"));
        names.filter(|name| name.contains(of)).count()
    };
    assert_eq!((names(&held, "Visits"), names(&held, "Guests")), (5, 0));
    page.member(|peer| {
        let _ = peer.enter_text(Pos::ZERO, Pos::new(1), "Guests");
    });
    page.settle().await;
    kept(&held, "another name of the series");
    assert_eq!((names(&held, "Visits"), names(&held, "Guests")), (0, 5));
}

/// `CHROME-705`: fitted to the window, a chart fills the page, and each button
/// of its bar still shows whole inside the window.
#[wasm_bindgen_test]
async fn the_bar_of_a_chart_stays_in_the_window_after_a_fit() {
    let mut page = Page::with(CELLS).await;
    page.select_range((0, 0), (2, 1)).await;
    page.choose_in_palette("Insert a chart").await;
    page.settle().await;
    page.choose_in_palette("Fit to window").await;
    page.settle_later().await;
    let window = web_sys::window().unwrap();
    let side = |value: Result<wasm_bindgen::JsValue, _>| value.unwrap().as_f64().unwrap();
    let (width, height) = (side(window.inner_width()), side(window.inner_height()));
    let buttons = page.all(".ambre-chart-bar button");
    assert!(!buttons.is_empty(), "the chart kept its bar");
    for button in buttons {
        let at = button.get_bounding_client_rect();
        assert!(
            at.left() >= 0.0 && at.top() >= 0.0 && at.right() <= width && at.bottom() <= height,
            "{} at {},{} to {},{} of {width}x{height}",
            button.get_attribute("aria-label").unwrap_or_default(),
            at.left(),
            at.top(),
            at.right(),
            at.bottom()
        );
    }
}
