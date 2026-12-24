//! The size picker of a new table, mounted in headless Chrome
//! (`features/ambre-spec-prose-table-configuration.md section 4`, the size
//! picker).
//!
//! The chrome is wasm-only Leptos, so these tests run under
//! `wasm-bindgen-test-runner` in headless Chrome. On the host target the
//! whole file is empty.
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_bus::app::grid::{Col, Row};
use ambre_core::index::Len;
use ambre_prose::chrome::{self, ProseSignals};
use ambre_prose::ui::table_picker::TablePick;
use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

fn mount(view: impl FnOnce() -> AnyView + 'static) -> web_sys::Element {
    let container = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&container).unwrap();
    let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
    StoredValue::new_local(mount_to(target, view));
    container
}

/// The creation entry of a table, mounted alone.
fn mount_entry(signals: ProseSignals) -> web_sys::Element {
    mount(move || chrome::table_entry(signals).view.run())
}

fn one(root: &web_sys::Element, selector: &str) -> web_sys::HtmlElement {
    root.query_selector(selector)
        .unwrap()
        .and_then(|e| e.dyn_into().ok())
        .expect(selector)
}

fn count(root: &web_sys::Element, selector: &str) -> u32 {
    root.query_selector_all(selector).unwrap().length()
}

fn text(root: &web_sys::Element, selector: &str) -> String {
    one(root, selector).text_content().unwrap_or_default()
}

fn pointer_enter(el: &web_sys::HtmlElement) {
    let event = web_sys::PointerEvent::new("pointerenter").unwrap();
    el.dispatch_event(&event).unwrap();
}

/// `PROSE-UI-485`: the table entry opens a grid of 10 columns by 8 rows.
/// The pointer shades the size under it, and the picker names it.
#[wasm_bindgen_test]
async fn the_entry_opens_a_grid_that_shades_and_names_the_size() {
    let signals = ProseSignals::new();
    let root = mount_entry(signals);
    leptos::task::tick().await;
    assert_eq!(count(&root, ".ambre-prose-picker-cell"), 0, "closed");
    one(&root, "button").click();
    leptos::task::tick().await;
    assert_eq!(count(&root, ".ambre-prose-picker-cell"), 80);
    let target = one(&root, ".ambre-prose-picker-cell[aria-label=\"3 x 4\"]");
    pointer_enter(&target);
    leptos::task::tick().await;
    assert_eq!(count(&root, "[data-shaded=\"true\"]"), 12);
    assert_eq!(text(&root, ".ambre-prose-picker-size"), "3 x 4");
    target.click();
    leptos::task::tick().await;
    assert_eq!(
        signals.table_pick.get_untracked(),
        Some(TablePick::Size(Len::<Row>::new(3), Len::<Col>::new(4)))
    );
    root.remove();
}

/// `PROSE-UI-487`: under the grid, two steppers take a row count and a
/// column count, then Insert hands that size.
#[wasm_bindgen_test]
async fn two_steppers_and_insert_follow_the_grid() {
    let signals = ProseSignals::new();
    let root = mount_entry(signals);
    one(&root, "button").click();
    leptos::task::tick().await;
    let picker = root
        .query_selector(".ambre-prose-table-picker")
        .unwrap()
        .unwrap();
    let children = picker.children();
    let classes: Vec<String> = (0..children.length())
        .filter_map(|i| children.item(i).map(|c| c.class_name()))
        .collect();
    let grid = classes
        .iter()
        .position(|c| c.contains("picker-grid"))
        .unwrap();
    let steppers = classes
        .iter()
        .position(|c| c.contains("picker-steppers"))
        .unwrap();
    assert!(grid < steppers, "the steppers come under the grid");
    assert_eq!(
        count(&root, ".ambre-prose-picker-steppers .ambre-stepper"),
        2
    );
    let more = one(&root, "[aria-label=\"Rows: more\"]");
    more.click();
    more.click();
    leptos::task::tick().await;
    one(&root, ".ambre-prose-picker-insert").click();
    leptos::task::tick().await;
    assert_eq!(
        signals.table_pick.get_untracked(),
        Some(TablePick::Size(Len::<Row>::new(5), Len::<Col>::new(3)))
    );
    root.remove();
}

/// `PROSE-UI-501`: the picker publishes the size it shows, which Enter in
/// the page takes: the steppers' one, or the one the pointer shades. It
/// takes it back when it closes. Enter in a stepper's field inserts too.
#[wasm_bindgen_test]
async fn the_picker_hands_enter_the_size_it_shows() {
    let signals = ProseSignals::new();
    let at = ambre_core::Point::new(
        ambre_core::Px::<ambre_core::View>::new(20.0),
        ambre_core::Px::<ambre_core::View>::new(20.0),
    );
    let root = mount(move || view! { <chrome::ProseTablePicker signals=signals /> }.into_any());
    let shown = move || signals.picker_size.get_untracked();
    let size = |r: u32, c: u32| (Len::<Row>::new(r), Len::<Col>::new(c));
    assert_eq!(shown(), None, "no picker is drawn");
    signals.table_picker.set(Some(at));
    leptos::task::tick().await;
    leptos::task::tick().await;
    assert_eq!(shown(), Some(size(3, 3)));
    one(&root, "[aria-label=\"Rows: more\"]").click();
    leptos::task::tick().await;
    assert_eq!(shown(), Some(size(4, 3)));
    let cell = one(&root, "[aria-label=\"2 x 5\"]");
    cell.dispatch_event(&web_sys::Event::new("pointerenter").unwrap())
        .unwrap();
    leptos::task::tick().await;
    assert_eq!(shown(), Some(size(2, 5)));
    let field = one(&root, "input[aria-label=\"Columns\"]");
    let init = web_sys::KeyboardEventInit::new();
    init.set_key("Enter");
    init.set_bubbles(true);
    let enter =
        web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap();
    field.dispatch_event(&enter).unwrap();
    assert_eq!(
        signals.table_pick.get_untracked(),
        Some(TablePick::Size(Len::<Row>::new(4), Len::<Col>::new(3)))
    );
    signals.table_picker.set(None);
    leptos::task::tick().await;
    assert_eq!(shown(), None, "a closed picker shows no size");
    root.remove();
}

/// `PROSE-UI-489`: with the caret in a cell, the table entry shows
/// disabled, and its name says that a cell holds no table.
#[wasm_bindgen_test]
async fn in_a_cell_the_entry_shows_disabled() {
    let signals = ProseSignals::new();
    let root = mount_entry(signals);
    leptos::task::tick().await;
    let button = one(&root, "button");
    assert!(!button.has_attribute("disabled"));
    signals
        .table_room
        .set(ambre_prose::ui::table_picker::TableRoom::Closed);
    leptos::task::tick().await;
    let button = one(&root, "button");
    assert!(button.has_attribute("disabled"));
    assert_eq!(
        button.get_attribute("aria-label").as_deref(),
        Some("A cell holds no table")
    );
    root.remove();
}

/// `PROSE-UI-486`: the slash item and the palette open the same picker,
/// under the caret, at the place the view publishes.
#[wasm_bindgen_test]
async fn the_picker_of_the_caret_hangs_where_the_view_puts_it() {
    let signals = ProseSignals::new();
    let root = mount(move || view! { <chrome::ProseTablePicker signals=signals /> }.into_any());
    leptos::task::tick().await;
    assert_eq!(count(&root, ".ambre-prose-table-picker"), 0);
    signals.table_picker.set(Some(ambre_core::Point::new(
        ambre_core::Px::<ambre_core::View>::new(120.0),
        ambre_core::Px::<ambre_core::View>::new(60.0),
    )));
    leptos::task::tick().await;
    assert_eq!(count(&root, ".ambre-prose-picker-cell"), 80);
    assert_eq!(
        one(&root, ".ambre-prose-table-float")
            .style()
            .get_property_value("left")
            .unwrap(),
        "120px"
    );
    root.remove();
}

/// `PROSE-UI-488`: on a phone, the picker shows the two steppers and
/// Insert, with no grid.
#[wasm_bindgen_test]
async fn on_a_phone_the_picker_shows_the_steppers_and_no_grid() {
    const STYLES: &str = include_str!("../../ambre-app/styles.css");
    const TOKENS: &str = include_str!("../../ambre-canvas/src/theme.css");
    let frame: web_sys::HtmlIFrameElement = document()
        .create_element("iframe")
        .unwrap()
        .dyn_into()
        .unwrap();
    frame
        .set_attribute("style", "width:370px;height:600px;border:0")
        .unwrap();
    document().body().unwrap().append_child(&frame).unwrap();
    let inner = frame.content_document().unwrap();
    for css in [TOKENS, STYLES] {
        let sheet = inner.create_element("style").unwrap();
        sheet.set_text_content(Some(css));
        inner.head().unwrap().append_child(&sheet).unwrap();
    }
    let signals = ProseSignals::new();
    signals.table_picker.set(Some(ambre_core::Point::new(
        ambre_core::Px::<ambre_core::View>::new(20.0),
        ambre_core::Px::<ambre_core::View>::new(20.0),
    )));
    let handle = mount_to(inner.body().unwrap(), move || {
        view! { <chrome::ProseTablePicker signals=signals /> }
    });
    leptos::task::tick().await;
    let _ = frame.offset_width();
    let display = |selector: &str| {
        let element = inner.query_selector(selector).unwrap().expect(selector);
        frame
            .content_window()
            .unwrap()
            .get_computed_style(&element)
            .unwrap()
            .unwrap()
            .get_property_value("display")
            .unwrap()
    };
    assert_eq!(display(".ambre-prose-picker-grid"), "none");
    assert_eq!(display(".ambre-prose-picker-steppers"), "flex");
    assert_ne!(display(".ambre-prose-picker-insert"), "none");
    drop(handle);
    frame.remove();
}
