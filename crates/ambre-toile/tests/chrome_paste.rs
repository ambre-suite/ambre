//! The entry that leads the context bar right after a paste on the board.
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_commands::Reach;
use ambre_core::{Commands, Count, Px, StaticKey};
use ambre_toile::chrome::{SelectionToolbar, quick_entries};
use ambre_toile::ui::floatbar::FloatBar;
use ambre_toile::ui::menu::{self, GroupHeld, LockMix};
use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

fn bar(lead: Option<StaticKey<Commands>>) -> FloatBar {
    FloatBar {
        at: ambre_core::Point::new(Px::new(40.0), Px::new(20.0)),
        count: Count::new(1),
        groups: GroupHeld::NoGroup,
        locks: LockMix::Unlocked,
        fill: None,
        mixed: Default::default(),
        lead,
    }
}

/// The style of one selected note.
fn note() -> ambre_toile::ui::style::StyleModel {
    ambre_toile::ui::style::StyleModel {
        chart: None,
        wire: None,
        base: ambre_toile::message::ElementStyle::default(),
        mixed: Default::default(),
        on: ambre_toile::ui::style::Styled::Elements(Vec::new()),
        placement: None,
        lone: None,
        kinds: vec![ambre_toile::message::ElementKind::Sticky],
        drawn_size: None,
        text: None,
        marks: Default::default(),
        layout: None,
        combines: Default::default(),
        locks: Default::default(),
    }
}

/// `TOILE-UI-532`: right after a paste, the split leads the bar with its label,
/// and a press fires it. The bar holds no such entry at another time.
#[wasm_bindgen_test]
async fn the_split_leads_the_bar_with_its_label() {
    Owner::new().set();
    let document = web_sys::window().unwrap().document().unwrap();
    let root = document.create_element("div").unwrap();
    document.body().unwrap().append_child(&root).unwrap();
    let shown = RwSignal::new(Some(bar(Some(menu::SPLIT_LINES))));
    let fired = RwSignal::new(None::<StaticKey<Commands>>);
    let target: web_sys::HtmlElement = root.clone().dyn_into().unwrap();
    StoredValue::new_local(mount_to(target, move || {
        view! {
            <SelectionToolbar
                bar=shown
                model=RwSignal::new(Some(note()))
                on_command=Callback::new(move |id| fired.set(Some(id)))
                edits=RwSignal::new(Vec::new())
                cover=RwSignal::default()
            />
        }
    }));
    leptos::task::tick().await;
    let first = || {
        root.query_selector("[role=\"toolbar\"] > :first-child")
            .unwrap()
            .expect("an entry")
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
    };
    let lead = first();
    assert_eq!(
        lead.text_content().unwrap_or_default().trim(),
        "One note per line"
    );
    let next = lead.next_element_sibling().expect("a separator");
    assert_eq!(next.get_attribute("role").as_deref(), Some("separator"));
    lead.click();
    assert_eq!(fired.get_untracked(), Some(menu::SPLIT_LINES));

    shown.set(Some(bar(None)));
    leptos::task::tick().await;
    let marker = Reach::Command(menu::SPLIT_LINES).marker();
    let held = root
        .query_selector(&format!("[data-reach=\"{marker}\"]"))
        .unwrap();
    assert!(held.is_none(), "the entry left");
    assert_ne!(
        first().get_attribute("role").as_deref(),
        Some("separator"),
        "and its separator with it"
    );
    root.remove();
}

/// `TOILE-UI-532`: on a phone the split leads the quick sheet.
#[wasm_bindgen_test]
fn the_split_leads_the_quick_sheet() {
    Owner::new().set();
    let shown = RwSignal::new(Some(bar(Some(menu::SPLIT_LINES))));
    let entries = quick_entries(shown, RwSignal::new(Some(note())));
    let first = || entries.with_untracked(|all| all.first().map(|entry| entry.reach));
    assert_eq!(first(), Some(Reach::Command(menu::SPLIT_LINES)));
    shown.set(Some(bar(None)));
    assert_ne!(first(), Some(Reach::Command(menu::SPLIT_LINES)));
}
