//! Toile chrome tests whose assertion waits for a Leptos effect.
//!
//! An effect runs on the next tick, so each test here is async and awaits
//! `leptos::task::tick()`. They live apart from `chrome_ui`: there a tick
//! would also run the effects of earlier tests, whose owners are gone.
//! They run under `wasm-bindgen-test-runner` in headless Chrome
//! (`just test-wasm`). On the host target the whole file is empty.
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_core::id::{Frame, Id, User};
use ambre_core::index::{Len, Pos};
use ambre_toile::chrome::{
    DeckIntent, DeckPanel, FollowAgain, FollowChip, PresentSplit, PresenterIntent, PresenterPanel,
};
use ambre_toile::message::{Broadcast, DeckFrame, DeckView, PresentMode, Slide, SlidePosition};
use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

fn mount_in_container<F, N>(f: F) -> web_sys::Element
where
    F: FnOnce() -> N + 'static,
    N: IntoView + 'static,
{
    let container = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&container).unwrap();
    let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
    // The mount lives as long as the owner of the test, and leaves with the
    // signals it reads. A forgotten mount kept effects that could run in the
    // next test and read disposed signals.
    StoredValue::new_local(mount_to(target, f));
    container
}

/// `TOILE-UI-316`: a peer's write reaches the notes area, and the caret keeps
/// its place in the text rather than jumping to the end.
#[wasm_bindgen_test]
async fn a_peer_note_write_keeps_the_caret() {
    let notes = RwSignal::new("Hello world".to_owned());
    let root = mount_in_container(move || {
        view! {
            <PresenterPanel
                open=RwSignal::new(PresentMode::Presenting)
                slide=RwSignal::new(SlidePosition::new(Pos::<Slide>::ZERO, Len::<Slide>::ONE))
                notes=notes
                broadcasting=RwSignal::new(Broadcast::Private)
                show_bar=RwSignal::new(Default::default())
                show_intent=RwSignal::new(None)
                motion=RwSignal::new(Default::default())
                on_intent=Callback::new(|_: PresenterIntent| {})
            />
        }
    });
    // The effect that seeds the area runs on the next tick.
    leptos::task::tick().await;
    let area: web_sys::HtmlTextAreaElement = root
        .query_selector("[aria-label=\"Speaker notes\"]")
        .unwrap()
        .expect("the notes area")
        .dyn_into()
        .unwrap();
    assert_eq!(area.value(), "Hello world");
    area.focus().unwrap();
    area.set_selection_range(5, 5).unwrap();

    notes.set("Dear Hello world".to_owned());
    leptos::task::tick().await;
    assert_eq!(area.value(), "Dear Hello world");
    assert_eq!(area.selection_start().unwrap(), Some(10), "after \"Hello\"");
    assert_eq!(area.selection_end().unwrap(), Some(10));
    root.remove();
}

/// Resolve after `ms` milliseconds, on a later task.
async fn sleep(ms: i32) {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        let window = web_sys::window().unwrap();
        window
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms)
            .unwrap();
    });
    wasm_bindgen_futures::JsFuture::from(promise).await.unwrap();
}

/// A mouse move at the height `y` of the window.
fn move_pointer_to(y: i32) {
    let init = web_sys::PointerEventInit::new();
    init.set_client_y(y);
    init.set_pointer_type("mouse");
    let ev = web_sys::PointerEvent::new_with_event_init_dict("pointermove", &init).unwrap();
    window().dispatch_event(&ev).unwrap();
}

/// `TOILE-UI-471`, `TOILE-UI-472`: the bar is up as the show starts, then
/// hides with the pointer once the pointer rests 2 s. A move near the top
/// leaves it hidden; a move in the lower third brings both back.
#[wasm_bindgen_test]
async fn the_bar_hides_at_rest_and_wakes_in_the_lower_third() {
    let root = mount_in_container(move || {
        view! {
            <PresenterPanel
                open=RwSignal::new(PresentMode::Presenting)
                slide=RwSignal::new(SlidePosition::new(Pos::<Slide>::ZERO, Len::<Slide>::ONE))
                notes=RwSignal::new(String::new())
                broadcasting=RwSignal::new(Broadcast::Private)
                show_bar=RwSignal::new(Default::default())
                show_intent=RwSignal::new(None)
                motion=RwSignal::new(Default::default())
                on_intent=Callback::new(|_: PresenterIntent| {})
            />
        }
    });
    leptos::task::tick().await;
    let bar = root
        .query_selector(".ambre-presenter-panel")
        .unwrap()
        .expect("the bar");
    let body = document().body().unwrap();
    let idle = || body.class_list().contains("ambre-show-idle");
    assert!(bar.class_list().contains("show"), "up as the show starts");
    assert!(!idle());

    sleep(2300).await;
    assert!(!bar.class_list().contains("show"), "hidden at rest");
    assert!(idle(), "the pointer hides with the bar");

    move_pointer_to(5);
    leptos::task::tick().await;
    assert!(
        !bar.class_list().contains("show"),
        "a move near the top wakes nothing"
    );

    let height = window().inner_height().unwrap().as_f64().unwrap() as i32;
    move_pointer_to(height - 5);
    leptos::task::tick().await;
    assert!(
        bar.class_list().contains("show"),
        "a move in the lower third wakes it"
    );
    assert!(!idle());
    root.remove();
}

/// The notes stay hidden until the presenter asks for them, so the audience
/// never reads them unasked.
#[wasm_bindgen_test]
async fn the_notes_hide_behind_their_toggle() {
    let root = mount_in_container(move || {
        view! {
            <PresenterPanel
                open=RwSignal::new(PresentMode::Presenting)
                slide=RwSignal::new(SlidePosition::new(Pos::<Slide>::ZERO, Len::<Slide>::ONE))
                notes=RwSignal::new("secret".to_owned())
                broadcasting=RwSignal::new(Broadcast::Private)
                show_bar=RwSignal::new(Default::default())
                show_intent=RwSignal::new(None)
                motion=RwSignal::new(Default::default())
                on_intent=Callback::new(|_: PresenterIntent| {})
            />
        }
    });
    leptos::task::tick().await;
    let notes_box = || {
        root.query_selector(".ambre-presenter-notes-box")
            .unwrap()
            .expect("the notes box")
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
    };
    assert!(notes_box().hidden());
    let toggle: web_sys::HtmlElement = root
        .query_selector("[aria-label=\"Show speaker notes\"]")
        .unwrap()
        .expect("the toggle")
        .dyn_into()
        .unwrap();
    toggle.click();
    leptos::task::tick().await;
    assert!(!notes_box().hidden());
    assert_eq!(
        toggle.get_attribute("aria-pressed").as_deref(),
        Some("true")
    );
    root.remove();
}

/// `TOILE-UI-089`: the header names a co-editor who presents live, with
/// Follow, while this user is outside the show; Follow hands the presenter
/// on. The chip leaves in the show and with the broadcast.
#[wasm_bindgen_test]
async fn the_header_offers_to_follow_a_live_presenter() {
    let alice = Id::<User>::mint();
    let presenter = RwSignal::new(None::<Id<User>>);
    let present = RwSignal::new(PresentMode::Editing);
    let fired = RwSignal::new(None::<Id<User>>);
    let root = mount_in_container(move || {
        view! {
            <FollowChip
                presenter=presenter
                following=RwSignal::new(None)
                present=present
                name=Signal::derive(|| Some("Alice".to_owned()))
                on_follow=Callback::new(move |peer| fired.set(Some(peer)))
            />
        }
    });
    let chip = || root.query_selector(".ambre-follow-chip").unwrap();
    leptos::task::tick().await;
    assert!(chip().is_none(), "no one presents");

    presenter.set(Some(alice));
    leptos::task::tick().await;
    let shown = chip().expect("the chip");
    let label = shown
        .query_selector(".ambre-follow-label")
        .unwrap()
        .unwrap();
    assert_eq!(label.text_content().as_deref(), Some("Alice is presenting"));
    let go: web_sys::HtmlElement = shown
        .query_selector("[aria-label=\"Follow presenter\"]")
        .unwrap()
        .expect("Follow")
        .dyn_into()
        .unwrap();
    go.click();
    assert_eq!(fired.get_untracked(), Some(alice));

    present.set(PresentMode::Presenting);
    leptos::task::tick().await;
    assert!(chip().is_none(), "the show covers the header");
    present.set(PresentMode::Editing);
    presenter.set(None);
    leptos::task::tick().await;
    assert!(chip().is_none(), "the broadcast ended");
    root.remove();
}

/// `TOILE-UI-486`: a follower who moved by hand is offered to follow the
/// presenter again over the show. A follower who follows, and a presenter
/// who presents live, are offered nothing.
#[wasm_bindgen_test]
async fn a_follower_who_moved_is_offered_to_follow_again() {
    use ambre_toile::message::Broadcast;
    let alice = Id::<User>::mint();
    let following = RwSignal::new(Some(alice));
    let broadcasting = RwSignal::new(Broadcast::Private);
    let fired = RwSignal::new(None::<Id<User>>);
    let root = mount_in_container(move || {
        view! {
            <FollowAgain
                presenter=RwSignal::new(Some(alice))
                following=following
                present=RwSignal::new(PresentMode::Presenting)
                broadcasting=broadcasting
                name=Signal::derive(|| Some("Alice".to_owned()))
                on_follow=Callback::new(move |peer| fired.set(Some(peer)))
            />
        }
    });
    let offer = || root.query_selector(".ambre-follow-again").unwrap();
    leptos::task::tick().await;
    assert!(offer().is_none(), "following");

    following.set(None);
    leptos::task::tick().await;
    let go: web_sys::HtmlElement = offer()
        .expect("the offer")
        .query_selector("[aria-label=\"Follow presenter\"]")
        .unwrap()
        .expect("Follow")
        .dyn_into()
        .unwrap();
    go.click();
    assert_eq!(fired.get_untracked(), Some(alice));

    broadcasting.set(Broadcast::Broadcasting);
    leptos::task::tick().await;
    assert!(offer().is_none(), "a live presenter");
    root.remove();
}

/// `TOILE-UI-493`: Present in the header starts the show as Start
/// presentation does. Its menu starts from the selected frame
/// (`TOILE-UI-468`) and opens the slide order.
#[wasm_bindgen_test]
async fn present_in_the_header_starts_the_show() {
    use ambre_toile::ui::menu_bar::{DECK, PRESENT, PRESENT_FROM};
    let fired = RwSignal::new(Vec::new());
    let root = mount_in_container(move || {
        view! { <PresentSplit on_command=Callback::new(move |id| fired.update(|f| f.push(id))) /> }
    });
    leptos::task::tick().await;
    let press = |selector: &str| {
        let el: web_sys::HtmlElement = root
            .query_selector(selector)
            .unwrap()
            .expect("the element")
            .dyn_into()
            .unwrap();
        el.click();
    };
    press(".ambre-present-go");
    assert_eq!(fired.get_untracked(), [PRESENT]);
    press(".ambre-present-menu .ambre-header-menu-button");
    leptos::task::tick().await;
    let items = root.query_selector_all("[role=\"menuitem\"]").unwrap();
    assert_eq!(items.length(), 2);
    press("[role=\"menuitem\"]");
    assert_eq!(fired.get_untracked(), [PRESENT, PRESENT_FROM]);
    press(".ambre-present-menu .ambre-header-menu-button");
    leptos::task::tick().await;
    let items = root.query_selector_all("[role=\"menuitem\"]").unwrap();
    let order: web_sys::HtmlElement = items.item(1).unwrap().dyn_into().unwrap();
    order.click();
    assert_eq!(fired.get_untracked(), [PRESENT, PRESENT_FROM, DECK]);
    root.remove();
}

/// The deck reads in playback order, an unnamed frame by its rank.
#[wasm_bindgen_test]
async fn deck_panel_lists_the_slides_in_order() {
    let frame = |id: &str, name: &str| DeckFrame {
        id: Id::<Frame>::from_text(id.to_owned()),
        name: name.to_owned(),
        items: ambre_core::Count::<ambre_core::Elements>::new(0),
    };
    let view = RwSignal::new(DeckView {
        slides: vec![frame("a", "Agenda"), frame("b", "")],
        off_deck: Vec::new(),
    });
    let root = mount_in_container(move || {
        view! {
            <DeckPanel
                state=RwSignal::new(ambre_toile::ui::PanelState::Open)
                view=view
                on_intent=Callback::new(|_: DeckIntent| {})
            />
        }
    });
    // A `prop:value` is written by an effect, on the next tick.
    leptos::task::tick().await;
    let names = root
        .query_selector_all(".ambre-deck-list .ambre-deck-name")
        .unwrap();
    assert_eq!(names.length(), 2);
    let field =
        |i: u32| -> web_sys::HtmlInputElement { names.item(i).unwrap().dyn_into().unwrap() };
    assert_eq!(field(0).value(), "Agenda");
    // An unnamed frame reads by its rank, and the field stays empty so typing
    // starts on a blank title rather than on the placeholder.
    assert_eq!(field(1).value(), "");
    assert_eq!(field(1).placeholder(), "Frame 2");
    root.remove();
}
