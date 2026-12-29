//! The creation bar, its menu and the switch of a panel on a real page.
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_chrome::{CreationBar, CreationMenu, Switch};
use ambre_commands::{Command, Home};
use ambre_core::{Categories, Commands, StaticKey};
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

const TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Entry",
    fr: "Entry",
};

const NO_TABLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "No table here",
    fr: "No table here",
};

const fn entry(id: &'static str, home: Home) -> Command {
    Command {
        id: StaticKey::<Commands>::new(id),
        title: TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: StaticKey::<Categories>::new("t"),
        home,
        description: None,
    }
}

static TABLE: [Command; 4] = [
    entry("t.picture", Home::CreationBar),
    entry("t.bold", Home::ContextPanel),
    entry("t.save", Home::AmbreMenu),
    entry("t.table", Home::CreationBar),
];

fn picture(_: &Command) -> Option<icondata::Icon> {
    Some(icondata::LuImage)
}

/// The root of one test. The runner writes its result into the page, so a
/// test clears its own element alone.
fn body() -> web_sys::HtmlElement {
    let page = document();
    if let Some(root) = page.get_element_by_id("root") {
        return root.dyn_into().unwrap();
    }
    let root = page.create_element("div").unwrap();
    root.set_id("root");
    page.body().unwrap().append_child(&root).unwrap();
    root.dyn_into().unwrap()
}

fn el(selector: &str) -> web_sys::HtmlElement {
    body()
        .query_selector(selector)
        .unwrap()
        .unwrap_or_else(|| panic!("no {selector}"))
        .dyn_into()
        .unwrap()
}

/// `CHROME-709`: a command with no place where the caret is stays in the
/// bar, off, under a name that says why. It runs again with its own name.
#[wasm_bindgen_test]
async fn a_command_that_is_off_says_why_and_runs_nothing() {
    body().set_inner_html("");
    let away = RwSignal::new(true);
    let ran = RwSignal::new(Vec::new());
    let _mount = leptos::mount::mount_to(body(), move || {
        let off = move |id: StaticKey<Commands>| {
            (away.get() && id.as_str() == "t.table").then_some(NO_TABLE)
        };
        provide_context(ambre_chrome::PageAccess::new(&[]).with_off(Callback::new(off)));
        view! {
            <CreationBar
                table=&TABLE
                resolve=picture
                on_command=Callback::new(move |id| ran.update(|r| r.push(id)))
                cover=RwSignal::new(Default::default())
            />
        }
    });
    let off = el("[aria-label='No table here']");
    off.click();
    assert!(off.has_attribute("disabled"));
    assert!(ran.get_untracked().is_empty());
    away.set(false);
    leptos::task::tick().await;
    let names = body().query_selector_all("[aria-label='Entry']").unwrap();
    assert_eq!(names.length(), 2);
    let table: web_sys::HtmlElement = names.item(1).unwrap().dyn_into().unwrap();
    table.click();
    assert_eq!(ran.get_untracked(), [TABLE[3].id]);
}

/// `CHROME-752`: a selection that changes no answer leaves the icon under a
/// press in the page. A browser sends no click for an icon that left.
#[wasm_bindgen_test]
async fn the_bar_stays_while_its_answers_stand() {
    body().set_inner_html("");
    let selection = RwSignal::new(0);
    let _mount = leptos::mount::mount_to(body(), move || {
        let off = move |id: StaticKey<Commands>| {
            (selection.get() > 1 && id.as_str() == "t.table").then_some(NO_TABLE)
        };
        provide_context(ambre_chrome::PageAccess::new(&[]).with_off(Callback::new(off)));
        view! {
            <CreationBar
                table=&TABLE
                resolve=picture
                on_command=Callback::new(|_| ())
                cover=RwSignal::new(Default::default())
            />
        }
    });
    let icon = body()
        .query_selector("[aria-label='Entry'] svg")
        .unwrap()
        .unwrap();
    selection.set(1);
    leptos::task::tick().await;
    assert!(icon.is_connected(), "the bar was drawn again");
    selection.set(2);
    leptos::task::tick().await;
    assert!(el("[aria-label='No table here']").has_attribute("disabled"));
}

/// `CHROME-707`: a menu of the bar opens on a press with its focus on the
/// first row. A row closes it and runs its command, and Escape closes it
/// alone.
#[wasm_bindgen_test]
async fn a_menu_of_the_bar_runs_a_row_and_closes() {
    body().set_inner_html("");
    let ran = RwSignal::new(Vec::new());
    let _mount = leptos::mount::mount_to(body(), move || {
        view! {
            <CreationMenu
                icon=icondata::LuImage
                label="Family"
                commands=vec![&TABLE[0], &TABLE[3]]
                resolve=picture
                run=Callback::new(move |id| ran.update(|r| r.push(id)))
            />
        }
    });
    let shown = || {
        body()
            .query_selector(".ambre-creation-menu-list")
            .unwrap()
            .is_some()
    };
    assert!(!shown());
    el("button[aria-label='Family']").click();
    leptos::task::tick().await;
    assert!(shown());
    let focused = document().active_element().unwrap();
    assert_eq!(focused.get_attribute("role").as_deref(), Some("menuitem"));
    let init = web_sys::KeyboardEventInit::new();
    init.set_key("Escape");
    init.set_bubbles(true);
    let escape =
        web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap();
    focused.dispatch_event(&escape).unwrap();
    leptos::task::tick().await;
    assert!(!shown() && ran.get_untracked().is_empty());
    el("button[aria-label='Family']").click();
    leptos::task::tick().await;
    el(".ambre-menu-item:last-child").click();
    leptos::task::tick().await;
    assert!(!shown());
    assert_eq!(ran.get_untracked(), [TABLE[3].id]);
}

/// `CHROME-708`: a switch says its state, and a press on its line asks
/// for the other one.
#[wasm_bindgen_test]
async fn a_switch_says_its_state_and_asks_for_the_other() {
    static SHOWN: ambre_commands::Property = ambre_commands::Property {
        id: StaticKey::new("t.shown"),
        title: TITLE,
        icon: None,
    };
    body().set_inner_html("");
    let on = RwSignal::new(false);
    let _mount = leptos::mount::mount_to(body(), move || {
        view! { <Switch property=&SHOWN on=on on_turn=Callback::new(move |to| on.set(to)) /> }
    });
    let state = || el("[role=switch]").get_attribute("aria-checked");
    assert_eq!(state().as_deref(), Some("false"));
    el("[role=switch] > span").click();
    leptos::task::tick().await;
    assert_eq!(state().as_deref(), Some("true"));
    el("[role=switch]").click();
    leptos::task::tick().await;
    assert_eq!(state().as_deref(), Some("false"));
}
