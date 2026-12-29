use super::super::test_mount::mount_owned;
use super::*;
use ambre_chrome::ToastHost;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::wasm_bindgen_test;

/// The state of an open document whose edits are `saves`.
fn at(saves: Saves) -> ChromeStatus {
    ChromeStatus {
        hydrating: crate::Hydration::Idle,
        connected: ambre_core::LinkState::Connected,
        held: crate::CapHold::Clear,
        gone: None,
        refused: None,
        saves,
    }
}

/// The words of each notice on screen.
fn shown(root: &web_sys::Element) -> Vec<String> {
    let found = root.query_selector_all(".ambre-toast").unwrap();
    (0..found.length())
        .filter_map(|at| found.item(at)?.text_content())
        .collect()
}

fn press(root: &web_sys::Element, selector: &str) {
    let button: web_sys::HtmlElement = root
        .query_selector(selector)
        .unwrap()
        .unwrap_or_else(|| panic!("no `{selector}` on screen"))
        .dyn_into()
        .unwrap();
    button.click();
}

/// `CHROME-757`: one notice stands per state of the edits, and leaves with it.
/// Reload shows only where a reload sends the edits. A key refused after the
/// user closed the notice raises it again, and the return of the edits takes
/// that one off too.
#[wasm_bindgen_test]
async fn the_notice_follows_the_edits_and_offers_what_helps() {
    let container = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&container).unwrap();
    let toasts_out = std::rc::Rc::new(std::cell::Cell::new(None));
    let handed = std::rc::Rc::clone(&toasts_out);
    let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
    let _mounted = mount_owned(target, move || {
        let (status, toasts) = (RwSignal::new(at(Saves::Kept)), Toasts::new());
        handed.set(Some((status, toasts)));
        let access = PageAccess::new(&[]);
        access.set(ambre_chrome::Writing::ReadOnly);
        follow(status, toasts, access);
        let written = ambre_chrome::PanelContent::empty();
        let panel = access.panel(written, Signal::stored(Vec::new()));
        view! {
            <ToastHost toasts=toasts />
            {move || panel.sections.get().into_iter().map(|s| s.body.run()).collect_view()}
        }
    });
    let (status, toasts) = toasts_out.get().unwrap();
    leptos::task::tick().await;
    assert!(shown(&container).is_empty());

    let reload = |root: &web_sys::Element| {
        root.query_selector(".ambre-toast-action")
            .unwrap()
            .is_some()
    };
    for (saves, words, offers) in [
        (Saves::Retries, "as soon as the server takes them", false),
        (Saves::Stopped, "Reload the page to send them", true),
        (Saves::Barred, "Copy them if you need them", false),
    ] {
        status.set(at(saves));
        leptos::task::tick().await;
        let now = shown(&container);
        assert!(now.len() == 1 && now[0].contains(words), "{now:?}");
        assert_eq!(reload(&container), offers, "{words}");
        // The panel of a writer names no owner to ask.
        let panel = container.query_selector(".ambre-read-only").unwrap();
        let panel = panel.unwrap().text_content().unwrap();
        assert_eq!(panel.contains("Reload the page"), offers, "{panel}");
    }

    press(&container, ".ambre-toast-close");
    leptos::task::tick().await;
    assert!(shown(&container).is_empty());
    for _ in 0..2 {
        say_read_only(status.get_untracked(), toasts);
    }
    leptos::task::tick().await;
    assert_eq!(shown(&container).len(), 1);

    status.set(at(Saves::Kept));
    leptos::task::tick().await;
    assert!(shown(&container).is_empty());
    say_read_only(status.get_untracked(), toasts);
    leptos::task::tick().await;
    assert!(shown(&container)[0].contains("not change it"));
    container.remove();
}
