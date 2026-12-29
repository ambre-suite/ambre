//! The controls of an arrow in the chrome: the split button of the bar, the
//! context bar, the menu and the context panel (`toile-connectors`).
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_commands::Reach;
use ambre_core::{Commands, Count, Px, StaticKey};
use ambre_toile::chrome::{SelectionToolbar, ToolPalette, context_entries_for, quick_entries};
use ambre_toile::message::{Cap, PathType};
use ambre_toile::ui::Tool;
use ambre_toile::ui::arrow::{HEAD_END, HEAD_START, LINE_CURVED, LINE_ELBOW, LINES, WireLook};
use ambre_toile::ui::floatbar::FloatBar;
use ambre_toile::ui::menu::{self, ClickSite, CtxScope, GroupHeld, LockMix};
use ambre_toile::ui::palette::{TOOL_ARROW_CURVED, TOOL_ARROW_ELBOW};
use ambre_toile::ui::panel::PanelKind;
use ambre_toile::ui::style::{StyleModel, Styled};
use ambre_toile::ui::tool::ArrowPick;
use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

/// An elbow with a head at its end alone.
const LOOK: WireLook = WireLook {
    route: Some(PathType::Elbow),
    start: Cap::Plain,
    end: Cap::Arrow,
};

fn mounted<V: IntoView + 'static>(view: impl FnOnce() -> V + 'static) -> web_sys::Element {
    let document = web_sys::window().unwrap().document().unwrap();
    let root = document.create_element("div").unwrap();
    document.body().unwrap().append_child(&root).unwrap();
    let target: web_sys::HtmlElement = root.clone().dyn_into().unwrap();
    StoredValue::new_local(mount_to(target, view));
    root
}

fn reached(root: &web_sys::Element, id: StaticKey<Commands>) -> Option<web_sys::HtmlElement> {
    let marker = Reach::Command(id).marker();
    let found = root
        .query_selector(&format!("[data-reach=\"{marker}\"]"))
        .unwrap()?;
    let button = found.query_selector("button").unwrap().unwrap_or(found);
    Some(button.dyn_into().unwrap())
}

fn model() -> StyleModel {
    StyleModel {
        chart: None,
        base: ambre_toile::message::ElementStyle::default(),
        mixed: Default::default(),
        on: Styled::Arrows(Vec::new()),
        placement: None,
        lone: None,
        kinds: Vec::new(),
        drawn_size: None,
        text: None,
        wire: Some(LOOK),
        marks: Default::default(),
        layout: None,
        combines: Default::default(),
        locks: Default::default(),
    }
}

fn bar() -> FloatBar {
    FloatBar {
        at: ambre_core::Point::new(Px::new(40.0), Px::new(20.0)),
        count: Count::ZERO,
        groups: GroupHeld::NoGroup,
        locks: LockMix::Empty,
        fill: None,
        mixed: Default::default(),
        lead: None,
    }
}

/// `TOILE-UI-558`: the arrow beside the button opens the three kinds, and a
/// choice arms one. The button then arms the kind last used, under the name
/// of its tool.
#[wasm_bindgen_test]
async fn the_arrow_button_opens_the_three_kinds_and_keeps_the_last() {
    Owner::new().set();
    let active = RwSignal::new(Tool::Select);
    let root = mounted(move || view! { <ToolPalette active=active cover=RwSignal::default() /> });
    leptos::task::tick().await;
    let opener: web_sys::HtmlElement = root
        .query_selector("[aria-label=\"Kinds of arrow\"]")
        .unwrap()
        .expect("the arrow of the split button")
        .dyn_into()
        .unwrap();
    opener.click();
    leptos::task::tick().await;
    reached(&root, TOOL_ARROW_CURVED).expect("a kind").click();
    leptos::task::tick().await;
    assert_eq!(
        active.get_untracked(),
        Tool::Connector(ArrowPick::Kind(PathType::Curved))
    );
    assert!(reached(&root, TOOL_ARROW_ELBOW).is_some());
    active.set(Tool::Select);
    leptos::task::tick().await;
    let button: web_sys::HtmlElement = root
        .query_selector("[aria-label=\"Arrow\"]")
        .unwrap()
        .expect("the button keeps its name")
        .dyn_into()
        .unwrap();
    button.click();
    leptos::task::tick().await;
    assert_eq!(active.get_untracked(), Tool::Connector(ArrowPick::LastUsed));
    root.remove();
}

/// `TOILE-UI-559`: the bar over an arrow offers what the panel declares, in
/// its order. The kind and the heads it holds read pressed, and a press runs
/// the command.
#[wasm_bindgen_test]
async fn the_bar_of_an_arrow_marks_its_line_and_runs_its_entries() {
    Owner::new().set();
    let fired = RwSignal::new(None::<StaticKey<Commands>>);
    let root = mounted(move || {
        view! {
            <SelectionToolbar
                bar=RwSignal::new(Some(bar()))
                model=RwSignal::new(Some(model()))
                on_command=Callback::new(move |id| fired.set(Some(id)))
                edits=RwSignal::new(Vec::new())
                cover=RwSignal::default()
            />
        }
    });
    leptos::task::tick().await;
    let shown = root.query_selector_all("[data-reach]").unwrap();
    let shown: Vec<_> = (0..shown.length())
        .filter_map(|i| shown.item(i)?.dyn_into::<web_sys::Element>().ok())
        .filter_map(|el| el.get_attribute("data-reach"))
        .collect();
    let declared: Vec<_> = PanelKind::Connector
        .bar()
        .iter()
        .map(|reach| reach.marker().to_string())
        .collect();
    assert_eq!(shown, declared);
    let pressed = |id| {
        let button = reached(&root, id).expect("an entry");
        button.get_attribute("aria-pressed")
    };
    assert_eq!(pressed(LINE_ELBOW).as_deref(), Some("true"));
    assert_eq!(pressed(LINE_CURVED).as_deref(), Some("false"));
    assert_eq!(pressed(HEAD_START).as_deref(), Some("false"));
    assert_eq!(pressed(HEAD_END).as_deref(), Some("true"));
    for id in [LINE_CURVED, HEAD_START, menu::EDIT_TEXT, menu::DELETE] {
        reached(&root, id).expect("an entry").click();
        assert_eq!(fired.get_untracked(), Some(id));
    }
    root.remove();
}

/// `TOILE-UI-559`: the quick sheet of a phone opens on the kinds of line.
#[wasm_bindgen_test]
fn the_quick_sheet_of_an_arrow_opens_on_its_kinds() {
    Owner::new().set();
    let entries = quick_entries(RwSignal::new(Some(bar())), RwSignal::new(Some(model())));
    let reaches: Vec<_> = entries.with_untracked(|all| all.iter().map(|e| e.reach).collect());
    assert_eq!(reaches, PanelKind::Connector.bar());
    assert!(reaches.starts_with(&LINES.map(Reach::Command)));
}

/// `TOILE-UI-560`: a row of the menu of an arrow shows whether the arrow holds
/// it, and runs its command.
#[wasm_bindgen_test]
async fn the_menu_of_an_arrow_marks_its_line() {
    Owner::new().set();
    let fired = RwSignal::new(None::<StaticKey<Commands>>);
    let scope = CtxScope {
        site: ClickSite::Selection,
        wire: Some(LOOK),
        ..CtxScope::default()
    };
    let root = mounted(move || {
        view! {
            <ambre_chrome::ContextMenu
                pos=RwSignal::new(Some(ambre_core::Point::new(Px::new(10.0), Px::new(10.0))))
                entries=RwSignal::new(context_entries_for(&scope, ambre_chrome::Writing::Allowed))
                on_command=Callback::new(move |id| fired.set(Some(id)))
            />
        }
    });
    leptos::task::tick().await;
    let rows = root.query_selector_all("[aria-checked]").unwrap();
    let rows: Vec<web_sys::HtmlElement> = (0..rows.length())
        .map(|i| rows.item(i).unwrap().dyn_into().unwrap())
        .collect();
    let states: Vec<_> = rows
        .iter()
        .map(|row| row.get_attribute("aria-checked").unwrap())
        .collect();
    assert_eq!(states, ["false", "true", "false", "false", "true"]);
    rows.get(2).unwrap().click();
    assert_eq!(fired.get_untracked(), Some(LINE_CURVED));
    root.remove();
}
