//! What a board leaves out or turns off: for a user who cannot write, and over
//! a selection a lock holds (`toile-menus`, `toile-styles`).
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_chrome::{MenuEntry, Openness, PageAccess, Writing};
use ambre_commands::{Reach, Reading};
use ambre_core::cell::CellVAlign;
use ambre_core::{Availability, Commands, Count, Px, Scale, StaticKey, TextAlign};
use ambre_toile::chrome::{
    PresentSplit, Reads, SelectionToolbar, Toggles, ToilePanelSignals, context_entries_for,
    page_access, toile_panel,
};
use ambre_toile::message::{Broadcast, ElementKind};
use ambre_toile::ui::PanelState;
use ambre_toile::ui::Tool;
use ambre_toile::ui::arrow::WireLook;
use ambre_toile::ui::floatbar::FloatBar;
use ambre_toile::ui::grid::BoardLook;
use ambre_toile::ui::menu::{self, ClickSite, CtxScope, GroupHeld, LockMix};
use ambre_toile::ui::menu_bar::{COMMENTS, DECK, POINTER_MOUSE, PRESENT_FROM, ZOOM_FIT};
use ambre_toile::ui::panel::{self, Lone};
use ambre_toile::ui::style::{StyleModel, Styled};
use ambre_toile::ui::text_shown::TextShown;
use ambre_toile::ui::view::PointerMode;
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

/// The elements under `root` that `selector` names.
fn all(root: &web_sys::Element, selector: &str) -> Vec<web_sys::HtmlElement> {
    let found = root.query_selector_all(selector).unwrap();
    (0..found.length())
        .filter_map(|i| found.item(i))
        .map(|node| node.dyn_into().unwrap())
        .collect()
}

/// The one element under `root` that `selector` names and that reads `words`.
fn reading(root: &web_sys::Element, selector: &str, words: &str) -> Option<web_sys::HtmlElement> {
    all(root, selector)
        .into_iter()
        .find(|el| el.text_content().is_some_and(|text| text.contains(words)))
}

/// The access of a page that shows `board`, with nothing selected.
fn access_over(board: RwSignal<BoardLook>) -> PageAccess {
    page_access(Reads {
        scope: RwSignal::new(CtxScope::default()),
        history: Toggles {
            undo_enabled: RwSignal::new(Availability::Disabled),
            redo_enabled: RwSignal::new(Availability::Disabled),
        },
        tool: RwSignal::new(Tool::Select),
        zoom: RwSignal::new(Scale::ONE),
        board,
    })
}

/// `TOILE-UI-587`: the Present menu lists the slide order to a user who can
/// write, and not to a reader. The other entries stay, and start the show.
#[wasm_bindgen_test]
async fn a_reader_is_offered_no_slide_order() {
    let owner = Owner::new();
    owner.set();
    let access = access_over(RwSignal::new(BoardLook::default()));
    provide_context(access);
    let fired = RwSignal::new(None::<StaticKey<Commands>>);
    let root = mounted(move || {
        view! {
            <PresentSplit
                on_command=Callback::new(move |id| fired.set(Some(id)))
                live_start=RwSignal::new(Broadcast::Broadcasting)
                on_intent=Callback::new(|_| {})
            />
        }
    });
    let open = || {
        all(&root, ".ambre-header-menu-button")
            .iter()
            .for_each(|b| b.click())
    };
    let order = || reading(&root, "[role=menuitem]", "Slide order");
    open();
    leptos::task::tick().await;
    order().expect("a writer orders the slides").click();
    assert_eq!(fired.get_untracked(), Some(DECK));
    access.set(Writing::ReadOnly);
    open();
    leptos::task::tick().await;
    assert!(order().is_none(), "a reader cannot order them");
    all(&root, "[role=menuitem]")
        .first()
        .expect("a way to start")
        .click();
    assert_eq!(fired.get_untracked(), Some(PRESENT_FROM));
    root.remove();
}

/// `TOILE-UI-588`: the palette marks the way the wheel moves the
/// board, and that way alone. A press on another runs its command, and the
/// mark follows the board. A command that sets nothing carries no mark.
#[wasm_bindgen_test]
async fn the_palette_marks_the_pointer_that_holds() {
    let owner = Owner::new();
    owner.set();
    let board = RwSignal::new(BoardLook::default());
    provide_context(access_over(board));
    let open = RwSignal::new(Openness::Open);
    let root = mounted(move || {
        view! {
            <ambre_chrome::CommandPalette
                open=open
                table=ambre_toile::ui::commands::COMMANDS
                on_command=Callback::new(move |id| {
                    if id == POINTER_MOUSE {
                        board.update(|b| b.pointer = PointerMode::Mouse);
                    }
                })
            />
        }
    });
    leptos::task::tick().await;
    let state = |words: &str| {
        let row = reading(&root, ".ambre-palette-row", words).expect("a row");
        let mark = row.query_selector(".ambre-palette-icon svg").unwrap();
        (row.get_attribute("aria-checked"), mark.is_some())
    };
    let on = |words: &str| state(words).0.as_deref() == Some("true");
    assert!(on("Pointer: automatic") && state("Pointer: automatic").1);
    assert!(!on("Pointer: mouse") && !on("Pointer: trackpad"));
    assert_eq!(state("Select all").0, None);
    reading(&root, ".ambre-palette-row", "Pointer: mouse")
        .unwrap()
        .click();
    open.set(Openness::Open);
    leptos::task::tick().await;
    assert!(on("Pointer: mouse"));
    assert!(!on("Pointer: automatic"));
    root.remove();
}

/// One rectangle in lock state `locks`.
fn shape(locks: LockMix) -> StyleModel {
    use ambre_toile::message::ShapeKind;
    let kind = ElementKind::Shape(ShapeKind::Rect);
    StyleModel {
        chart: None,
        text: Some(TextShown {
            align: Reading::Uniform(TextAlign::Center),
            place: Reading::Uniform(CellVAlign::Middle),
            list: Reading::Uniform(None),
            paragraphs: ambre_toile::ui::text_shown::Paragraphs::Some,
            letters: None,
        }),
        base: ambre_toile::message::ElementStyle::default(),
        mixed: Default::default(),
        on: Styled::Elements(Vec::new()),
        placement: None,
        lone: Some(Lone {
            kind,
            text: String::new(),
        }),
        kinds: vec![kind],
        drawn_size: None,
        wire: None,
        marks: Default::default(),
        locks,
        layout: None,
        combines: Default::default(),
    }
}

/// `TOILE-UI-591`: over a locked shape each control of the fill, of the text
/// and of the order is off. Unlock alone acts, and gives the others back.
#[wasm_bindgen_test]
async fn the_panel_of_a_locked_shape_is_off() {
    use ambre_chrome::{ContextPanel, DockSide, Fold, PanelPrefs, PanelWidth};
    let owner = Owner::new();
    owner.set();
    let model = RwSignal::new(Some(shape(LockMix::Locked)));
    let of = |locks| CtxScope {
        site: ClickSite::Selection,
        count: Count::new(1),
        locks,
        ..CtxScope::default()
    };
    let scope = RwSignal::new(of(LockMix::Locked));
    let root = mounted(move || {
        let content = toile_panel(ToilePanelSignals {
            theme: RwSignal::new(ambre_canvas::Theme::Light),
            model,
            scope,
            on_command: Callback::new(|_| {}),
            edits: RwSignal::new(Vec::new()),
            board: RwSignal::default(),
            deck: ambre_toile::chrome::DeckSignals {
                panel: RwSignal::new(PanelState::Closed),
                view: RwSignal::default(),
                intent: RwSignal::new(None),
                show_bar: RwSignal::default(),
                show_intent: RwSignal::new(None),
                motion: RwSignal::default(),
                presenter_view: RwSignal::new(PanelState::Closed),
                notes: RwSignal::new(None),
                pictures: RwSignal::default(),
            },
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
    });
    leptos::task::tick().await;
    let unlock = Reach::Command(menu::UNLOCK).marker();
    // Every control that can act, the unlock aside.
    let live = || {
        let mut live = Vec::new();
        for key in [panel::SHAPE, panel::TEXT, panel::ARRANGE] {
            let of = format!(
                "[data-section=\"{}\"] .ambre-ctx-section-body",
                key.as_str()
            );
            for control in all(&root, &format!("{of} button, {of} input, {of} select")) {
                let is_unlock = control
                    .closest("[data-reach]")
                    .unwrap()
                    .is_some_and(|held| {
                        held.get_attribute("data-reach") == Some(unlock.to_string())
                    });
                if !is_unlock && !control.matches(":disabled").unwrap() {
                    live.push(control.outer_html());
                }
            }
        }
        live
    };
    assert_eq!(live(), Vec::<String>::new());
    let button = all(&root, &format!("[data-reach=\"{unlock}\"]"));
    assert_eq!(button.len(), 1);
    let button = button.first().unwrap();
    assert!(!button.matches(":disabled").unwrap());
    model.set(Some(shape(LockMix::Unlocked)));
    scope.set(of(LockMix::Unlocked));
    leptos::task::tick().await;
    assert!(live().len() > 10, "{}", live().len());
    root.remove();
}

/// `TOILE-UI-591`: the bar over a locked shape draws no control that writes it.
#[wasm_bindgen_test]
async fn the_bar_of_a_locked_shape_offers_no_write() {
    let owner = Owner::new();
    owner.set();
    let locks = RwSignal::new(LockMix::Locked);
    let bar = RwSignal::new(None);
    let model = RwSignal::new(None);
    let show = move || {
        let locks = locks.get_untracked();
        model.set(Some(shape(locks)));
        bar.set(Some(FloatBar {
            at: ambre_core::Point::new(Px::new(40.0), Px::new(20.0)),
            count: Count::new(1),
            groups: GroupHeld::NoGroup,
            locks,
            fill: None,
            mixed: Default::default(),
            lead: None,
        }));
    };
    show();
    let root = mounted(move || {
        view! {
            <SelectionToolbar
                bar=bar
                model=model
                on_command=Callback::new(|_| {})
                edits=RwSignal::new(Vec::new())
                cover=RwSignal::default()
            />
        }
    });
    let shown =
        |reach: Reach| !all(&root, &format!("[data-reach=\"{}\"]", reach.marker())).is_empty();
    let writes = [
        Reach::Property(panel::FILL),
        Reach::Property(panel::STROKE),
        Reach::Command(menu::DUPLICATE),
        Reach::Command(menu::BRING_FRONT),
        Reach::Command(menu::DELETE),
    ];
    leptos::task::tick().await;
    for write in writes {
        assert!(!shown(write), "{write:?}");
    }
    assert!(shown(Reach::Command(menu::UNLOCK)));
    locks.set(LockMix::Unlocked);
    show();
    leptos::task::tick().await;
    for write in writes {
        assert!(shown(write), "{write:?}");
    }
    root.remove();
}

/// `TOILE-UI-592`: the menu of a reader shows the view of the board, over an
/// arrow and over nothing. A press runs the entry.
#[wasm_bindgen_test]
async fn the_menu_of_a_reader_shows_the_view() {
    let owner = Owner::new();
    owner.set();
    let access = access_over(RwSignal::new(BoardLook::default()));
    provide_context(access);
    access.set(Writing::ReadOnly);
    let arrow = CtxScope {
        site: ClickSite::Selection,
        wire: Some(WireLook {
            route: None,
            start: ambre_toile::message::Cap::Plain,
            end: ambre_toile::message::Cap::Arrow,
        }),
        ..CtxScope::default()
    };
    let nothing = CtxScope {
        site: ClickSite::Canvas,
        ..CtxScope::default()
    };
    for scope in [arrow, nothing] {
        let fired = RwSignal::new(None::<StaticKey<Commands>>);
        let pos = RwSignal::new(Some(ambre_core::Point::new(Px::new(10.0), Px::new(10.0))));
        let entries: Vec<MenuEntry> = context_entries_for(&scope, access.writing());
        let root = mounted(move || {
            view! {
                <ambre_chrome::ContextMenu
                    pos=pos
                    entries=RwSignal::new(entries)
                    on_command=Callback::new(move |id| fired.set(Some(id)))
                />
            }
        });
        leptos::task::tick().await;
        let rows = all(&root, "[role=menuitem]");
        assert_eq!(rows.len(), 3, "{:?}", root.text_content());
        for (row, id) in rows.iter().zip([menu::SELECT_ALL, ZOOM_FIT, COMMENTS]) {
            pos.set(Some(ambre_core::Point::new(Px::new(10.0), Px::new(10.0))));
            row.click();
            assert_eq!(fired.get_untracked(), Some(id));
        }
        root.remove();
    }
}

/// The page of a reader keeps each command its menu names (`TOILE-UI-592`).
#[wasm_bindgen_test]
fn a_reader_keeps_each_command_of_their_menu() {
    let owner = Owner::new();
    owner.set();
    let access = access_over(RwSignal::new(BoardLook::default()));
    access.set(Writing::ReadOnly);
    assert!(menu::READER.into_iter().all(|id| access.offers(id)));
}
