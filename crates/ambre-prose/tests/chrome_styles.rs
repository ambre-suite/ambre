//! The Style and the Styles sections of the Prose context panel, mounted in
//! headless Chrome (`features/ambre-spec-prose-style-management.md section 4`).
//!
//! The chrome is wasm-only Leptos, so these tests run under
//! `wasm-bindgen-test-runner` in headless Chrome (`just test-wasm`).
//! On the host target the whole file is empty.
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_chrome::commands::Reach;
use ambre_prose::chrome::{self, ProseSignals};
use ambre_prose::logic::document::sheet::StyleKind;
use ambre_prose::message::{SelectionValues, StyleChoice, StyleId};
use ambre_prose::ui::commands::{DELETE_STYLE, NEW_STYLE, RENAME_STYLE, UPDATE_STYLE};
use ambre_prose::ui::panel::{TextSelected, TextValue};
use ambre_prose::ui::style_list::{STYLES, StylePanel};
use ambre_prose::ui::toolbar::ToolbarState;
use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

/// Mount the page's context panel over `signals`, and return the container.
fn mount_panel(signals: ProseSignals) -> web_sys::Element {
    use ambre_chrome::{ContextPanel, DockSide, Fold, PanelPrefs, PanelWidth};
    let prefs = PanelPrefs::new(DockSide::Right, PanelWidth::DEFAULT, Fold::Open);
    let container = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&container).unwrap();
    let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
    StoredValue::new_local(mount_to(target, move || {
        let content = chrome::prose_panel(signals);
        view! { <ContextPanel prefs=prefs title=content.title sections=content.sections cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> }
    }));
    container
}

/// Two styles of the document: a paragraph style and a character style.
fn styles() -> Vec<StyleChoice> {
    vec![
        StyleChoice {
            id: StyleId::new("u:1".to_owned()),
            name: ambre_core::Redacted::new("Lead".to_owned()),
            kind: StyleKind::Paragraph,
        },
        StyleChoice {
            id: StyleId::new("u:2".to_owned()),
            name: ambre_core::Redacted::new("Strong".to_owned()),
            kind: StyleKind::Character,
        },
    ]
}

/// The panel over `held`, with the reading that lists [`styles`].
fn signals_over(held: TextSelected) -> ProseSignals {
    let signals = ProseSignals::new();
    signals.toolbar.set(ToolbarState {
        anchor: None,
        active: None,
        values: Some(SelectionValues {
            styles: styles(),
            ..SelectionValues::default()
        }),
        held,
    });
    signals
}

fn reaches(root: &web_sys::Element, id: ambre_core::StaticKey<ambre_core::Commands>) -> bool {
    let reach = Reach::Command(id);
    ambre_chrome::reach_markers(root)
        .iter()
        .any(|m| reach.matches_marker(m))
}

/// Over a selection, the Style section shows the style list, then New style
/// and Update to match. Edit style lands with the edit view.
#[wasm_bindgen_test]
async fn the_style_section_shows_the_list_then_its_actions() {
    let signals = signals_over(TextSelected::Held);
    let root = mount_panel(signals);
    leptos::task::tick().await;
    let section = root
        .query_selector("[data-section=\"prose.paragraph_style\"]")
        .unwrap()
        .expect("the Style section shows");
    let head = section
        .query_selector(".ambre-ctx-section-head > span")
        .unwrap()
        .and_then(|h| h.text_content());
    assert_eq!(head.as_deref(), Some("Style"));
    assert!(
        section
            .query_selector(".ambre-select-trigger")
            .unwrap()
            .is_some(),
        "the style list"
    );
    assert!(reaches(&section, NEW_STYLE) && reaches(&section, UPDATE_STYLE));
    assert!(ambre_chrome::unreached_controls(&root).is_empty());
    root.remove();
}

/// `PROSE-STYLE-016`: with nothing in focus, the Styles section shows one
/// row per live style, each with Rename and Delete.
#[wasm_bindgen_test]
async fn the_styles_section_shows_one_row_per_style() {
    let signals = signals_over(TextSelected::Empty);
    let root = mount_panel(signals);
    leptos::task::tick().await;
    let section = root
        .query_selector(&format!("[data-section=\"{}\"]", STYLES.as_str()))
        .unwrap()
        .expect("the Styles section shows");
    let rows = section
        .query_selector_all(".ambre-prose-style-row")
        .unwrap();
    assert_eq!(rows.length(), 2);
    let first: web_sys::Element = rows.item(0).unwrap().dyn_into().unwrap();
    assert_eq!(
        first.get_attribute("aria-label").as_deref(),
        Some("Lead, paragraph style")
    );
    assert!(reaches(&first, RENAME_STYLE) && reaches(&first, DELETE_STYLE));
    root.remove();
}

/// Press `key` on the first row of the Styles section.
fn press_on_first_row(root: &web_sys::Element, key: &str) {
    let row = root
        .query_selector(".ambre-prose-style-row")
        .unwrap()
        .unwrap();
    let init = web_sys::KeyboardEventInit::new();
    init.set_key(key);
    init.set_bubbles(true);
    let event =
        web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap();
    row.dispatch_event(&event).unwrap();
}

/// `PROSE-STYLE-062`: F2 on a row opens the name of its style in a field.
#[wasm_bindgen_test]
async fn f2_on_a_row_opens_its_name_in_a_field() {
    let signals = signals_over(TextSelected::Empty);
    let root = mount_panel(signals);
    leptos::task::tick().await;
    press_on_first_row(&root, "F2");
    leptos::task::tick().await;
    assert_eq!(
        signals.style_panel.get_untracked(),
        StylePanel::Rename(StyleId::new("u:1".to_owned()))
    );
    assert!(
        root.query_selector(".ambre-prose-style-name")
            .unwrap()
            .is_some(),
        "the name field shows"
    );
    root.remove();
}

/// `PROSE-STYLE-069`: the Delete key on a row deletes its style.
#[wasm_bindgen_test]
async fn the_delete_key_on_a_row_deletes_its_style() {
    let signals = signals_over(TextSelected::Empty);
    let root = mount_panel(signals);
    leptos::task::tick().await;
    press_on_first_row(&root, "Delete");
    let write = signals.text_write.get_untracked().map(|w| w.value);
    assert_eq!(
        write,
        Some(TextValue::DeleteStyle(StyleId::new("u:1".to_owned())))
    );
    root.remove();
}

/// The palette's New style opens the name field of the panel, with the kind
/// the selection infers.
#[wasm_bindgen_test]
async fn the_palette_opens_the_name_field_of_a_new_style() {
    let signals = signals_over(TextSelected::Held);
    let root = mount_panel(signals);
    leptos::task::tick().await;
    signals.style_ask.set(Some(NEW_STYLE));
    leptos::task::tick().await;
    assert_eq!(
        signals.style_panel.get_untracked(),
        StylePanel::New(StyleKind::Paragraph)
    );
    assert_eq!(signals.style_ask.get_untracked(), None, "the ask is taken");
    root.remove();
}
