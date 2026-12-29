//! Wasm tier: a toast that offers an action
//! (`ambre-spec-accessibility.md` section 2, the toasts).
//!
//! Each test mounts the toast host in a real `document` and reads the
//! button, the focus and the timers a person meets.
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use std::time::Duration;

use ambre_chrome::{ToastAction, ToastHost, ToastKind, Toasts};
use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

/// Mount `view` in a fresh container of the page, and return it.
fn mount_in_container<V: IntoView + 'static>(
    view: impl FnOnce() -> V + 'static,
) -> web_sys::Element {
    let container = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&container).unwrap();
    let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
    StoredValue::new_local(mount_to(target, view));
    container
}

/// A toast that offers Undo, which counts its presses in `pressed`.
fn undo_toast(toasts: Toasts, pressed: RwSignal<u32>) {
    toasts.raise_with_action(
        ToastKind::Info,
        "Lead deleted",
        ToastAction {
            label: "Undo".to_owned(),
            run: Callback::new(move |()| pressed.update(|n| *n += 1)),
        },
    );
}

/// The dwell of an action toast in these tests.
const DWELL: Duration = Duration::from_millis(300);

/// Wait `time` on the page's clock.
async fn wait(time: Duration) {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        let _ = web_sys::window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(
                &resolve,
                i32::try_from(time.as_millis()).unwrap_or(i32::MAX),
            );
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

/// `CHROME-652`: a toast that offers an action shows it as a button of the
/// tab order, after its words. A press runs the action once and dismisses
/// the toast.
#[wasm_bindgen_test]
async fn a_toast_action_is_a_button_that_runs_once_and_dismisses() {
    let owner = Owner::new();
    owner.set();
    let toasts = Toasts::new();
    let pressed = RwSignal::new(0);
    undo_toast(toasts, pressed);
    let root = mount_in_container(move || view! { <ToastHost toasts=toasts/> });
    let toast = root.query_selector(".ambre-toast").unwrap().unwrap();
    assert_eq!(toast.text_content().as_deref(), Some("Lead deletedUndo"));
    let button: web_sys::HtmlElement = toast
        .query_selector("button.ambre-toast-action")
        .unwrap()
        .expect("the action is a button")
        .dyn_into()
        .unwrap();
    assert!(button.tab_index() >= 0, "a keyboard reaches it");
    button.click();
    leptos::task::tick().await;
    assert_eq!(pressed.get_untracked(), 1);
    assert!(root.query_selector(".ambre-toast").unwrap().is_none());
    root.remove();
}

/// `CHROME-653`: a toast that offers an action stays while the focus is in
/// it, past its own dwell. It leaves once the focus lets go.
#[wasm_bindgen_test]
async fn a_toast_action_stays_while_it_holds_the_focus() {
    let owner = Owner::new();
    owner.set();
    let toasts = Toasts::new().with_action_dwell(DWELL);
    let pressed = RwSignal::new(0);
    let root = mount_in_container(move || view! { <ToastHost toasts=toasts/> });
    undo_toast(toasts, pressed);
    leptos::task::tick().await;
    let button: web_sys::HtmlElement = root
        .query_selector("button.ambre-toast-action")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    button.focus().unwrap();
    // Past two dwells, with the focus held.
    wait(DWELL * 2 + Duration::from_millis(100)).await;
    assert!(
        root.query_selector(".ambre-toast").unwrap().is_some(),
        "the focus holds it"
    );
    button.blur().unwrap();
    wait(DWELL * 2 + Duration::from_millis(100)).await;
    assert!(
        root.query_selector(".ambre-toast").unwrap().is_none(),
        "it leaves once let go"
    );
    assert_eq!(pressed.get_untracked(), 0);
    root.remove();
}

/// `BUS-050`: a notice raised again while the same words stand adds no second
/// toast. Other words do.
#[wasm_bindgen_test]
async fn a_notice_that_stands_is_not_raised_twice() {
    let owner = Owner::new();
    owner.set();
    let toasts = Toasts::new();
    let root = mount_in_container(move || view! { <ToastHost toasts=toasts/> });
    for _ in 0..3 {
        toasts.raise_once(
            ToastKind::Info,
            "You can read this document, not change it.",
        );
    }
    leptos::task::tick().await;
    let shown = || root.query_selector_all(".ambre-toast").unwrap().length();
    assert_eq!(shown(), 1);
    toasts.raise_once(ToastKind::Info, "Another notice");
    leptos::task::tick().await;
    assert_eq!(shown(), 2);
}

/// `CHROME-758`: a toast raised to stay outlives the dwell of an action, and a
/// press on its words leaves it. The same words raise no second one. Its Close
/// button takes it off the page.
#[wasm_bindgen_test]
async fn a_toast_raised_to_stay_leaves_by_its_close_button_alone() {
    let owner = Owner::new();
    owner.set();
    let toasts = Toasts::new().with_action_dwell(DWELL);
    let root = mount_in_container(move || view! { <ToastHost toasts=toasts/> });
    for _ in 0..2 {
        let _ = toasts.raise_to_stay(ToastKind::Warning, "Not sent", None);
    }
    wait(DWELL * 2 + Duration::from_millis(100)).await;
    let press = |selector: &str| {
        let target: web_sys::HtmlElement = root
            .query_selector(selector)
            .unwrap()
            .unwrap()
            .dyn_into()
            .unwrap();
        target.click();
    };
    let count = || root.query_selector_all(".ambre-toast").unwrap().length();
    assert_eq!(count(), 1);
    press(".ambre-toast-message");
    leptos::task::tick().await;
    assert_eq!(count(), 1, "a press to select the words closes nothing");
    press(".ambre-toast-close");
    leptos::task::tick().await;
    assert_eq!(count(), 0);
    root.remove();
}
