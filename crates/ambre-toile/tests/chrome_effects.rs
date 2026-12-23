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
    PresenterRemote, PresenterScreen, PresenterView,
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
                presenter_view=RwSignal::new(ambre_toile::ui::PanelState::Closed)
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

/// `TOILE-UI-471`, `TOILE-UI-472`, `TOILE-UI-483`, `TOILE-UI-497`: the bar is up as the show
/// starts, then hides with the pointer once the pointer rests 2 s. A move
/// near the top leaves it hidden; a move in the lower third or a tap brings
/// it back.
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
                presenter_view=RwSignal::new(ambre_toile::ui::PanelState::Closed)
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

    // A tap anywhere shows the bar on a touch screen (`TOILE-UI-483`), and
    // dismisses the hint of the two gestures (`TOILE-UI-497`).
    let hint = root
        .query_selector(".ambre-show-hint")
        .unwrap()
        .expect("the hint");
    assert!(!hint.has_attribute("hidden"), "the hint waits for a touch");
    sleep(2300).await;
    assert!(!bar.class_list().contains("show"), "hidden again");
    let init = web_sys::PointerEventInit::new();
    init.set_client_y(5);
    init.set_pointer_type("touch");
    let tap = web_sys::PointerEvent::new_with_event_init_dict("pointerdown", &init).unwrap();
    window().dispatch_event(&tap).unwrap();
    leptos::task::tick().await;
    assert!(bar.class_list().contains("show"), "a tap wakes it");
    assert!(
        hint.has_attribute("hidden"),
        "the first touch dismisses the hint"
    );
    root.remove();
}

/// `TOILE-UI-482`: while the laser is on, the system cursor hides over the
/// slide, since the red dot is the pointer.
#[wasm_bindgen_test]
async fn the_laser_hides_the_system_cursor() {
    use ambre_toile::chrome::{Laser, ShowBar};
    let show_bar = RwSignal::new(ShowBar::default());
    let root = mount_in_container(move || {
        view! {
            <PresenterPanel
                open=RwSignal::new(PresentMode::Presenting)
                slide=RwSignal::new(SlidePosition::new(Pos::<Slide>::ZERO, Len::<Slide>::ONE))
                notes=RwSignal::new(String::new())
                broadcasting=RwSignal::new(Broadcast::Private)
                show_bar=show_bar
                show_intent=RwSignal::new(None)
                motion=RwSignal::new(Default::default())
                presenter_view=RwSignal::new(ambre_toile::ui::PanelState::Closed)
                on_intent=Callback::new(|_: PresenterIntent| {})
            />
        }
    });
    let body = document().body().unwrap();
    let laser = || body.class_list().contains("ambre-show-laser");
    leptos::task::tick().await;
    assert!(!laser());
    show_bar.update(|b| b.laser = Laser::On);
    leptos::task::tick().await;
    assert!(laser(), "the dot is the pointer");
    show_bar.update(|b| b.laser = Laser::Off);
    leptos::task::tick().await;
    assert!(!laser());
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
                presenter_view=RwSignal::new(ambre_toile::ui::PanelState::Closed)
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

/// `TOILE-UI-487`, `TOILE-UI-489`, `TOILE-UI-086`: the presenter view shows
/// the slide, the next one and the notes at the size their buttons set. The
/// elapsed time pauses, and the strip moves the show.
#[wasm_bindgen_test]
async fn the_presenter_view_shows_the_slide_the_next_and_the_notes() {
    let frame = |id: &str, name: &str| DeckFrame {
        id: Id::<Frame>::from_text(id.to_owned()),
        name: name.to_owned(),
        items: ambre_core::Count::new(0),
    };
    let slide = RwSignal::new(SlidePosition::new(Pos::<Slide>::new(0), Len::of(2)));
    let deck = RwSignal::new(DeckView {
        show: vec![frame("a", "Agenda"), frame("b", "Results")],
        ..Default::default()
    });
    let fired = RwSignal::new(Vec::<PresenterIntent>::new());
    let root = mount_in_container(move || {
        view! {
            <PresenterScreen
                slide=slide
                notes=RwSignal::new("Greet the room".to_owned())
                deck=deck
                pictures=RwSignal::new(Default::default())
                on_intent=Callback::new(move |i| fired.update(|f| f.push(i)))
            />
        }
    });
    leptos::task::tick().await;
    let text = |sel: &str| {
        root.query_selector(sel)
            .unwrap()
            .and_then(|e| e.text_content())
            .unwrap_or_default()
    };
    let press = |sel: &str| {
        let el: web_sys::HtmlElement = root
            .query_selector(sel)
            .unwrap()
            .expect("the element")
            .dyn_into()
            .unwrap();
        el.click();
    };
    assert_eq!(text(".ambre-pv-current .ambre-pv-card"), "Agenda");
    assert_eq!(text(".ambre-pv-next .ambre-pv-card"), "Results");
    assert_eq!(text(".ambre-pv-notes"), "Greet the room");
    assert_eq!(text(".ambre-pv-count"), "1 / 2");
    assert_eq!(text(".ambre-pv-elapsed"), "0:00");

    let notes: web_sys::HtmlElement = root
        .query_selector(".ambre-pv-notes")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    assert_eq!(
        notes.style().get_property_value("font-size").unwrap(),
        "20px"
    );
    press("[aria-label=\"Larger notes\"]");
    leptos::task::tick().await;
    assert_eq!(
        notes.style().get_property_value("font-size").unwrap(),
        "22px"
    );

    press(".ambre-pv-pause");
    leptos::task::tick().await;
    assert_eq!(text(".ambre-pv-pause"), "Resume");

    let rows = root.query_selector_all(".ambre-pv-thumb").unwrap();
    assert_eq!(rows.length(), 2);
    let second: web_sys::HtmlElement = rows.item(1).unwrap().dyn_into().unwrap();
    second.click();
    assert!(matches!(
        fired.get_untracked().as_slice(),
        [PresenterIntent::Goto(at)] if *at == Pos::new(1)
    ));

    slide.set(SlidePosition::new(Pos::<Slide>::new(1), Len::of(2)));
    leptos::task::tick().await;
    assert_eq!(text(".ambre-pv-current .ambre-pv-card"), "Results");
    assert_eq!(text(".ambre-pv-next .ambre-pv-card"), "End of the show");
    root.remove();
}

/// `TOILE-UI-495`: the current and next cards of the presenter view draw the
/// pictures of their slides over their titles. The stage picture comes
/// before the thumbnail, and the strip draws the thumbnails.
#[wasm_bindgen_test]
async fn the_presenter_view_draws_the_pictures_of_its_slides() {
    use ambre_toile::message::SlidePictureSize;
    use ambre_toile::ui::deck::{SlidePictures, SlidePng};
    let frame = |id: &str| DeckFrame {
        id: Id::<Frame>::from_text(id.to_owned()),
        name: String::new(),
        items: ambre_core::Count::new(0),
    };
    let deck = RwSignal::new(DeckView {
        show: vec![frame("a"), frame("b")],
        ..Default::default()
    });
    let pictures = RwSignal::new(SlidePictures::default());
    let root = mount_in_container(move || {
        view! {
            <PresenterScreen
                slide=RwSignal::new(SlidePosition::new(Pos::<Slide>::new(0), Len::of(2)))
                notes=RwSignal::new(String::new())
                deck=deck
                pictures=pictures
                on_intent=Callback::new(|_: PresenterIntent| {})
            />
        }
    });
    leptos::task::tick().await;
    let pictured = |sel: &str| root.query_selector(sel).unwrap().is_some();
    assert!(
        !pictured(".ambre-pv-current .ambre-pv-card img"),
        "blank first"
    );
    let png = |b: u8| SlidePng::new(ambre_core::Payload::new(vec![b]));
    let a = Id::<Frame>::from_text("a".to_owned());
    let b = Id::<Frame>::from_text("b".to_owned());
    pictures.update(|held| {
        held.insert(
            &a,
            (
                SlidePictureSize::Stage,
                ambre_toile::message::PageTheme::Dark,
            ),
            png(1),
        );
        held.insert(
            &b,
            (
                SlidePictureSize::Thumb,
                ambre_toile::message::PageTheme::Dark,
            ),
            png(2),
        );
    });
    leptos::task::tick().await;
    assert!(pictured(".ambre-pv-current .ambre-pv-card img"));
    assert!(
        pictured(".ambre-pv-next .ambre-pv-card img"),
        "the thumbnail stands in for the stage picture"
    );
    assert_eq!(
        root.query_selector_all(".ambre-pv-thumb img")
            .unwrap()
            .length(),
        1,
        "the strip draws the thumbnails it holds"
    );
    root.remove();
}

/// `TOILE-UI-488`, `TOILE-UI-498`: the presenter view mounts in the window
/// the host opens, on the signals of this page. A slide change shows in both
/// windows. Closing the view keeps the show, and ending the show closes it.
/// A frame stands in for the window.
#[wasm_bindgen_test]
async fn the_presenter_view_fills_a_window_on_the_same_show() {
    let frame: web_sys::HtmlIFrameElement = web_sys::window()
        .unwrap()
        .document()
        .unwrap()
        .create_element("iframe")
        .unwrap()
        .dyn_into()
        .unwrap();
    web_sys::window()
        .unwrap()
        .document()
        .unwrap()
        .body()
        .unwrap()
        .append_child(&frame)
        .unwrap();
    let child = frame.content_window().expect("the frame's window");
    let state = RwSignal::new(ambre_toile::ui::PanelState::Open);
    let present = RwSignal::new(PresentMode::Editing);
    let slide = RwSignal::new(SlidePosition::new(Pos::<Slide>::new(0), Len::of(3)));
    // A callback must be Send, and a window is not. The test hands the window
    // over through a thread-local.
    thread_local! {
        static GIVEN: std::cell::RefCell<Option<web_sys::Window>> =
            const { std::cell::RefCell::new(None) };
    }
    GIVEN.with(|g| *g.borrow_mut() = Some(child.clone()));
    let root = mount_in_container(move || {
        view! {
            <PresenterView
                state=state
                present=present
                slide=slide
                notes=RwSignal::new(String::new())
                deck=RwSignal::new(DeckView::default())
                pictures=RwSignal::new(Default::default())
                on_intent=Callback::new(|_: PresenterIntent| {})
                open=Callback::new(|()| GIVEN.with(|g| g.borrow().clone()))
                on_blocked=Callback::new(|()| {})
            />
        }
    });
    leptos::task::tick().await;
    present.set(PresentMode::Presenting);
    leptos::task::tick().await;
    assert!(state.get_untracked().is_open());
    let count = || {
        child
            .document()
            .unwrap()
            .query_selector(".ambre-pv-count")
            .unwrap()
            .and_then(|e| e.text_content())
    };
    assert_eq!(count().as_deref(), Some("1 / 3"));
    slide.set(SlidePosition::new(Pos::<Slide>::new(2), Len::of(3)));
    leptos::task::tick().await;
    assert_eq!(count().as_deref(), Some("3 / 3"), "one show, two windows");

    // Closing the presenter view keeps the show (`TOILE-UI-498`).
    let gone = web_sys::Event::new("pagehide").unwrap();
    child.dispatch_event(&gone).unwrap();
    leptos::task::tick().await;
    assert!(!state.get_untracked().is_open());
    assert!(present.get_untracked().is_presenting(), "the show goes on");
    assert_eq!(count(), None);
    state.set(ambre_toile::ui::PanelState::Open);
    leptos::task::tick().await;
    assert_eq!(count().as_deref(), Some("3 / 3"), "it opens again");

    // Ending the show closes it.
    present.set(PresentMode::Editing);
    leptos::task::tick().await;
    assert_eq!(count(), None, "the content leaves with the show");
    assert!(!state.get_untracked().is_open());
    root.remove();
    frame.remove();
}

/// `TOILE-UI-498`: a window the browser refuses leaves the show on this
/// screen and says so. Closing the presenter view keeps the show.
#[wasm_bindgen_test]
async fn a_blocked_presenter_view_keeps_the_show_and_says_so() {
    let state = RwSignal::new(ambre_toile::ui::PanelState::Open);
    let present = RwSignal::new(PresentMode::Presenting);
    let told = RwSignal::new(0_u8);
    let root = mount_in_container(move || {
        view! {
            <PresenterView
                state=state
                present=present
                slide=RwSignal::new(SlidePosition::new(Pos::<Slide>::new(0), Len::of(2)))
                notes=RwSignal::new(String::new())
                deck=RwSignal::new(DeckView::default())
                pictures=RwSignal::new(Default::default())
                on_intent=Callback::new(|_: PresenterIntent| {})
                open=Callback::new(|()| None)
                on_blocked=Callback::new(move |()| told.update(|n| *n += 1))
            />
        }
    });
    leptos::task::tick().await;
    assert_eq!(
        told.get_untracked(),
        1,
        "the page says the window was refused"
    );
    assert!(!state.get_untracked().is_open());
    assert!(present.get_untracked().is_presenting(), "the show goes on");
    root.remove();
}

/// `TOILE-UI-496`: during the show the page holds the presenter's remote,
/// with the notes and two large steps. The stylesheet shows it on a phone
/// held upright alone.
#[wasm_bindgen_test]
async fn the_show_holds_the_presenters_remote_for_a_phone() {
    let present = RwSignal::new(PresentMode::Editing);
    let fired = RwSignal::new(Vec::<PresenterIntent>::new());
    let root = mount_in_container(move || {
        view! {
            <PresenterRemote
                present=present
                slide=RwSignal::new(SlidePosition::new(Pos::<Slide>::new(0), Len::of(2)))
                notes=RwSignal::new("Greet the room".to_owned())
                deck=RwSignal::new(DeckView::default())
                pictures=RwSignal::new(Default::default())
                on_intent=Callback::new(move |i| fired.update(|f| f.push(i)))
            />
        }
    });
    leptos::task::tick().await;
    assert!(
        root.query_selector(".ambre-pv-remote").unwrap().is_none(),
        "no show"
    );
    present.set(PresentMode::Presenting);
    leptos::task::tick().await;
    let remote = root
        .query_selector(".ambre-pv-remote")
        .unwrap()
        .expect("the remote");
    let notes = remote.query_selector(".ambre-pv-notes").unwrap().unwrap();
    assert_eq!(notes.text_content().as_deref(), Some("Greet the room"));
    for label in ["Previous slide", "Next slide"] {
        let button: web_sys::HtmlElement = remote
            .query_selector(&format!("[aria-label=\"{label}\"]"))
            .unwrap()
            .expect("a step")
            .dyn_into()
            .unwrap();
        button.click();
    }
    assert!(matches!(
        fired.get_untracked().as_slice(),
        [PresenterIntent::Prev, PresenterIntent::Next]
    ));
    root.remove();
}

/// `TOILE-UI-493`, `TOILE-UI-494`: Present in the header starts the show
/// as Start presentation does. Its menu starts from the selected frame
/// (`TOILE-UI-468`), with the presenter view, and opens the slide order.
/// Its Live switch, checked by default, sends the choice for the next show.
#[wasm_bindgen_test]
async fn present_in_the_header_starts_the_show() {
    use ambre_toile::ui::menu_bar::{DECK, PRESENT, PRESENT_FROM, PRESENT_VIEW};
    let fired = RwSignal::new(Vec::new());
    let live_start = RwSignal::new(Broadcast::Broadcasting);
    let chosen = RwSignal::new(Vec::<PresenterIntent>::new());
    let root = mount_in_container(move || {
        view! {
            <PresentSplit
                on_command=Callback::new(move |id| fired.update(|f| f.push(id)))
                live_start=live_start
                on_intent=Callback::new(move |i| chosen.update(|c| c.push(i)))
            />
        }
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
    assert_eq!(items.length(), 3);
    let live = || {
        root.query_selector("[role=\"menuitemcheckbox\"]")
            .unwrap()
            .expect("the Live switch")
    };
    assert_eq!(
        live().get_attribute("aria-checked").as_deref(),
        Some("true"),
        "a show starts live"
    );
    press("[role=\"menuitem\"]");
    assert_eq!(fired.get_untracked(), [PRESENT, PRESENT_FROM]);
    press(".ambre-present-menu .ambre-header-menu-button");
    leptos::task::tick().await;
    let items = root.query_selector_all("[role=\"menuitem\"]").unwrap();
    let with_view: web_sys::HtmlElement = items.item(1).unwrap().dyn_into().unwrap();
    with_view.click();
    press(".ambre-present-menu .ambre-header-menu-button");
    leptos::task::tick().await;
    let items = root.query_selector_all("[role=\"menuitem\"]").unwrap();
    let order: web_sys::HtmlElement = items.item(2).unwrap().dyn_into().unwrap();
    order.click();
    assert_eq!(
        fired.get_untracked(),
        [PRESENT, PRESENT_FROM, PRESENT_VIEW, DECK]
    );
    press(".ambre-present-menu .ambre-header-menu-button");
    leptos::task::tick().await;
    press("[role=\"menuitemcheckbox\"]");
    assert_eq!(
        chosen.get_untracked(),
        [PresenterIntent::LiveStart(Broadcast::Private)]
    );
    live_start.set(Broadcast::Private);
    leptos::task::tick().await;
    press(".ambre-present-menu .ambre-header-menu-button");
    leptos::task::tick().await;
    assert_eq!(
        live().get_attribute("aria-checked").as_deref(),
        Some("false"),
        "the switch draws the board's answer"
    );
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
    // The board answers with the show it plays: the written deck here.
    let slides = vec![frame("a", "Agenda"), frame("b", "")];
    let view = RwSignal::new(DeckView {
        show: slides.clone(),
        slides,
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
