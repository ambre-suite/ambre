//! The combinations of shapes on each surface of the board
//! (`toile-vector-paths`).
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_commands::Reach;
use ambre_core::{Commands, Count, Px, StaticKey};
use ambre_toile::chrome::{
    SelectionToolbar, ToilePanelSignals, context_entries_for, quick_entries, toile_panel,
};
use ambre_toile::message::{ElementKind, ShapeKind};
use ambre_toile::ui::PanelState;
use ambre_toile::ui::combine::{ALL, Combinable, SUBTRACT, UNITE};
use ambre_toile::ui::floatbar::FloatBar;
use ambre_toile::ui::menu::{ClickSite, CtxScope, GroupHeld, LockMix};
use ambre_toile::ui::panel;
use ambre_toile::ui::style::{StyleModel, Styled};
use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

fn mounted<V: IntoView + 'static>(view: impl FnOnce() -> V + 'static) -> web_sys::Element {
    let document = web_sys::window().unwrap().document().unwrap();
    let root = document.create_element("div").unwrap();
    document.body().unwrap().append_child(&root).unwrap();
    let target: web_sys::HtmlElement = root.clone().dyn_into().unwrap();
    StoredValue::new_local(mount_to(target, view));
    root
}

/// The button that reaches `reach` under `root`.
fn reached(root: &web_sys::Element, reach: Reach) -> Option<web_sys::HtmlElement> {
    let selector = format!("[data-reach=\"{}\"]", reach.marker());
    let found = root.query_selector(&selector).unwrap()?;
    let button = found.query_selector("button").unwrap().unwrap_or(found);
    Some(button.dyn_into().unwrap())
}

fn command(root: &web_sys::Element, id: StaticKey<Commands>) -> Option<web_sys::HtmlElement> {
    reached(root, Reach::Command(id))
}

/// Whether a press on the entry of `id` is refused.
fn refused(root: &web_sys::Element, id: StaticKey<Commands>) -> bool {
    let entry = command(root, id).expect("the entry shows");
    entry.has_attribute("disabled")
        || entry.get_attribute("aria-disabled").as_deref() == Some("true")
}

/// Two shapes, which combine or not.
fn two(combines: Combinable) -> StyleModel {
    StyleModel {
        chart: None,
        base: ambre_toile::message::ElementStyle::default(),
        mixed: Default::default(),
        on: Styled::Elements(Vec::new()),
        placement: None,
        lone: None,
        kinds: vec![ElementKind::Shape(ShapeKind::Rect); 2],
        drawn_size: None,
        text: None,
        wire: None,
        marks: Default::default(),
        locks: LockMix::Unlocked,
        layout: None,
        combines,
    }
}

fn bar() -> RwSignal<Option<FloatBar>> {
    RwSignal::new(Some(FloatBar {
        at: ambre_core::Point::new(Px::new(40.0), Px::new(20.0)),
        count: Count::new(2),
        groups: GroupHeld::NoGroup,
        locks: LockMix::Unlocked,
        fill: None,
        mixed: Default::default(),
        lead: None,
    }))
}

/// `TOILE-FEAT-018`, `TOILE-UI-573`: the bar over two shapes opens the three
/// combinations under one button. A press runs its command and closes them.
/// They take no press over two elements that do not combine.
#[wasm_bindgen_test]
async fn the_bar_opens_the_combinations() {
    Owner::new().set();
    let fired = RwSignal::new(None::<StaticKey<Commands>>);
    let model = RwSignal::new(Some(two(Combinable::Yes)));
    let root = mounted(move || {
        view! {
            <SelectionToolbar
                bar=bar()
                model=model
                on_command=Callback::new(move |id| fired.set(Some(id)))
                edits=RwSignal::new(Vec::new())
                cover=RwSignal::default()
            />
        }
    });
    leptos::task::tick().await;
    assert!(command(&root, UNITE).is_none(), "the list starts closed");
    let open = Reach::Property(panel::COMBINE);
    for id in ALL {
        reached(&root, open).unwrap().click();
        leptos::task::tick().await;
        command(&root, id).expect("the entry shows").click();
        leptos::task::tick().await;
        assert_eq!(fired.get_untracked(), Some(id));
        assert!(command(&root, id).is_none(), "a press closes the list");
    }
    fired.set(None);
    model.set(Some(two(Combinable::No)));
    leptos::task::tick().await;
    reached(&root, open).unwrap().click();
    leptos::task::tick().await;
    assert!(ALL.iter().all(|&id| refused(&root, id)));
    let shown = root.text_content().unwrap();
    assert!(shown.contains("Combine needs two closed shapes."));
    command(&root, UNITE).unwrap().click();
    assert_eq!(fired.get_untracked(), None);
    root.remove();
}

/// `TOILE-FEAT-018`, `TOILE-UI-573`: the panel of two shapes holds the four
/// combinations, and says what they need when they are out of reach.
#[wasm_bindgen_test]
async fn the_panel_combines_the_shapes() {
    Owner::new().set();
    let fired = RwSignal::new(None);
    let model = RwSignal::new(Some(two(Combinable::Yes)));
    let root = panel_of(model, fired);
    leptos::task::tick().await;
    for id in ALL {
        command(&root, id).expect("the entry shows").click();
        assert_eq!(fired.get_untracked(), Some(id));
    }
    let hint = "Combine needs two closed shapes.";
    assert!(!root.text_content().unwrap().contains(hint));
    model.set(Some(two(Combinable::No)));
    leptos::task::tick().await;
    assert!(ALL.iter().all(|&id| refused(&root, id)));
    assert!(root.text_content().unwrap().contains(hint));
    root.remove();
}

/// `TOILE-FEAT-018`, `TOILE-UI-573`: the menu lists the four combinations
/// over two elements, and they take a press where the two combine.
#[wasm_bindgen_test]
async fn the_menu_combines_the_shapes() {
    for combines in [Combinable::Yes, Combinable::No] {
        Owner::new().set();
        let fired = RwSignal::new(None::<StaticKey<Commands>>);
        let pos = RwSignal::new(Some(ambre_core::Point::new(Px::new(10.0), Px::new(10.0))));
        let scope = CtxScope {
            site: ClickSite::Selection,
            count: Count::new(2),
            locks: LockMix::Unlocked,
            combines,
            ..CtxScope::default()
        };
        let root = mounted(move || {
            view! {
                <ambre_chrome::ContextMenu
                    pos=pos
                    entries=RwSignal::new(context_entries_for(&scope, ambre_chrome::Writing::Allowed))
                    on_command=Callback::new(move |id| fired.set(Some(id)))
                />
            }
        });
        leptos::task::tick().await;
        let rows = root.query_selector_all("[role=menuitem]").unwrap();
        let row = |name: &str| {
            (0..rows.length())
                .filter_map(|i| rows.item(i))
                .find(|row| row.text_content().unwrap().contains(name))
                .expect("the entry shows")
                .dyn_into::<web_sys::HtmlElement>()
                .unwrap()
        };
        let _ = (row("Unite"), row("Intersect"), row("Exclude"));
        row("Subtract the top shapes").click();
        let ran = (combines == Combinable::Yes).then_some(SUBTRACT);
        assert_eq!(fired.get_untracked(), ran);
        root.remove();
    }
}

/// `TOILE-FEAT-018`, `TOILE-UI-573`: the quick sheet of a phone lists the
/// combinations over two shapes that combine, and none over two that do not.
#[wasm_bindgen_test]
async fn the_quick_sheet_combines_the_shapes() {
    Owner::new().set();
    let fired = RwSignal::new(None::<StaticKey<Commands>>);
    let model = RwSignal::new(Some(two(Combinable::Yes)));
    let root = mounted(move || {
        view! {
            <ambre_chrome::QuickSheet
                focus=Signal::stored(ambre_chrome::Selection::Held)
                panel=RwSignal::new(ambre_chrome::PhoneSheet::Closed)
                content=ambre_chrome::PanelContent {
                    title: Signal::stored(String::new()),
                    subtitle: Signal::stored(String::new()),
                    sections: Signal::stored(Vec::new()),
                    aside: None,
                }
                entries=quick_entries(bar(), model)
                on_command=Callback::new(move |id| fired.set(Some(id)))
                head=None
            />
        }
    });
    leptos::task::tick().await;
    assert!(ALL.iter().all(|&id| command(&root, id).is_some()));
    command(&root, UNITE).unwrap().click();
    assert_eq!(fired.get_untracked(), Some(UNITE));
    model.set(Some(two(Combinable::No)));
    leptos::task::tick().await;
    assert!(ALL.iter().all(|&id| command(&root, id).is_none()));
    root.remove();
}

/// The sections of the panel over `model`, mounted one after the other.
fn panel_of(
    model: RwSignal<Option<StyleModel>>,
    fired: RwSignal<Option<StaticKey<Commands>>>,
) -> web_sys::Element {
    use ambre_chrome::{ContextPanel, DockSide, Fold, PanelPrefs, PanelWidth};
    let deck = ambre_toile::chrome::DeckSignals {
        panel: RwSignal::new(PanelState::Closed),
        view: RwSignal::default(),
        intent: RwSignal::new(None),
        show_bar: RwSignal::default(),
        show_intent: RwSignal::new(None),
        motion: RwSignal::default(),
        presenter_view: RwSignal::new(PanelState::Closed),
        notes: RwSignal::new(None),
        pictures: RwSignal::default(),
    };
    mounted(move || {
        let content = toile_panel(ToilePanelSignals {
            theme: RwSignal::new(ambre_canvas::Theme::Light),
            model,
            scope: RwSignal::default(),
            on_command: Callback::new(move |id| fired.set(Some(id))),
            edits: RwSignal::new(Vec::new()),
            board: RwSignal::default(),
            deck,
            stats: RwSignal::new(None),
        });
        view! {
            <ContextPanel
                prefs=PanelPrefs::new(DockSide::Right, PanelWidth::DEFAULT, Fold::Open)
                title=content.title
                subtitle=content.subtitle
                sections=content.sections
                cover=RwSignal::default()
            />
        }
    })
}
