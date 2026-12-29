use super::*;
use ambre_chrome::Kbd;
use ambre_chrome::commands::{KeyBinding, KeyChar};
use leptos::mount::mount_to;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::wasm_bindgen_test;

/// The shell stylesheet, as the page loads it.
const STYLES: &str = include_str!("../../styles.css");

fn text(root: &web_sys::Element, selector: &str) -> String {
    root.query_selector(selector)
        .unwrap()
        .unwrap_or_else(|| panic!("no `{selector}` on screen"))
        .text_content()
        .unwrap_or_default()
}

/// A signal change reaches the DOM after one reactive tick.
///
/// The label and the dot follow the link state. A badge that read its
/// status once would keep showing the first one.
#[wasm_bindgen_test]
async fn the_badge_follows_the_link_after_a_tick() {
    let status = RwSignal::new(ChromeStatus {
        hydrating: Hydration::Idle,
        connected: ambre_core::LinkState::Connected,
        held: crate::CapHold::Clear,
        gone: None,
        refused: None,
        saves: crate::chrome_status::Saves::Kept,
    });
    let container = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&container).unwrap();
    let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
    StoredValue::new_local(mount_to(
        target,
        move || view! { <SyncBadge status=status.into() shown=SyncShown::Always /> },
    ));
    assert_eq!(text(&container, ".label"), "Synced");

    status.set(ChromeStatus {
        hydrating: Hydration::Idle,
        connected: ambre_core::LinkState::Disconnected,
        held: crate::CapHold::Clear,
        gone: None,
        refused: None,
        saves: crate::chrome_status::Saves::Kept,
    });
    leptos::task::tick().await;
    assert_eq!(text(&container, ".label"), "Offline");
    let dot = container.query_selector(".dot").unwrap().unwrap();
    assert_eq!(dot.class_name(), "dot offline");
    container.remove();
}

/// `CHROME-482`: a change the cap refused reads Not saved, with the cap
/// named, in the danger colour, until the hold clears. The tooltip names
/// whose space is full.
#[wasm_bindgen_test]
async fn a_change_the_cap_refused_reads_not_saved_until_the_hold_clears() {
    let calm = ChromeStatus {
        hydrating: Hydration::Idle,
        connected: ambre_core::LinkState::Connected,
        held: crate::CapHold::Clear,
        gone: None,
        refused: None,
        saves: crate::chrome_status::Saves::Kept,
    };
    let status = RwSignal::new(ChromeStatus {
        held: crate::CapHold::Mine,
        ..calm
    });
    let container = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&container).unwrap();
    let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
    StoredValue::new_local(mount_to(
        target,
        move || view! { <SyncBadge status=status.into() shown=SyncShown::Always /> },
    ));
    let badge = container
        .query_selector(".ambre-sync-held")
        .unwrap()
        .unwrap();
    assert_eq!(badge.text_content().unwrap(), "Not saved: storage full");
    assert!(
        badge
            .get_attribute("title")
            .unwrap()
            .contains("your account")
    );
    assert!(container.query_selector(".dot.held").unwrap().is_some());

    status.set(ChromeStatus {
        held: crate::CapHold::Owner,
        ..calm
    });
    leptos::task::tick().await;
    let badge = container
        .query_selector(".ambre-sync-held")
        .unwrap()
        .unwrap();
    assert!(
        badge
            .get_attribute("title")
            .unwrap()
            .contains("the owner of this document")
    );

    status.set(calm);
    leptos::task::tick().await;
    assert!(
        container
            .query_selector(".ambre-sync-held")
            .unwrap()
            .is_none()
    );
    assert_eq!(text(&container, ".label"), "Synced");
    container.remove();
}

/// On Murmure the badge shows only while the link is down or the page syncs again: a
/// synced page shows none (`CHROME-397`).
#[wasm_bindgen_test]
async fn a_murmure_badge_shows_offline_and_syncing_alone() {
    let status = RwSignal::new(ChromeStatus {
        hydrating: Hydration::Idle,
        connected: ambre_core::LinkState::Connected,
        held: crate::CapHold::Clear,
        gone: None,
        refused: None,
        saves: crate::chrome_status::Saves::Kept,
    });
    let container = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&container).unwrap();
    let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
    StoredValue::new_local(mount_to(
        target,
        move || view! { <SyncBadge status=status.into() shown=SyncShown::OnTrouble /> },
    ));
    leptos::task::tick().await;
    assert!(
        container.query_selector(".ambre-sync").unwrap().is_none(),
        "a synced page shows no badge"
    );
    status.set(ChromeStatus {
        hydrating: Hydration::Idle,
        connected: ambre_core::LinkState::Disconnected,
        held: crate::CapHold::Clear,
        gone: None,
        refused: None,
        saves: crate::chrome_status::Saves::Kept,
    });
    leptos::task::tick().await;
    assert_eq!(text(&container, ".label"), "Offline");
    status.set(ChromeStatus {
        hydrating: Hydration::Hydrating,
        connected: ambre_core::LinkState::Connected,
        held: crate::CapHold::Clear,
        gone: None,
        refused: None,
        saves: crate::chrome_status::Saves::Kept,
    });
    leptos::task::tick().await;
    assert_eq!(text(&container, ".label"), "Syncing");
    status.set(ChromeStatus {
        hydrating: Hydration::Idle,
        connected: ambre_core::LinkState::Connected,
        held: crate::CapHold::Clear,
        gone: None,
        refused: None,
        saves: crate::chrome_status::Saves::Kept,
    });
    leptos::task::tick().await;
    assert!(container.query_selector(".ambre-sync").unwrap().is_none());
    container.remove();
}

/// Mount the badge and a chord chip in a frame of `width` pixels, with the
/// shell stylesheet. Return whether the label and the chip are displayed.
///
/// A width query reads the frame's viewport, not the test page's, so the
/// frame is how a test sets the width. Visibility is read rather than a
/// display value, which a flex parent changes.
fn shown_at(width: u32) -> (bool, bool) {
    let frame: web_sys::HtmlIFrameElement = document()
        .create_element("iframe")
        .unwrap()
        .dyn_into()
        .unwrap();
    let style = format!("width:{width}px;height:200px;border:0");
    frame.set_attribute("style", &style).unwrap();
    document().body().unwrap().append_child(&frame).unwrap();
    let inner = frame.content_document().unwrap();
    let sheet = inner.create_element("style").unwrap();
    sheet.set_text_content(Some(STYLES));
    inner.head().unwrap().append_child(&sheet).unwrap();

    let status = Signal::stored(ChromeStatus::default());
    StoredValue::new_local(mount_to(inner.body().unwrap(), move || {
        view! {
            <SyncBadge status=status shown=SyncShown::Always />
            <Kbd binding=KeyBinding::primary(KeyChar::K) />
        }
    }));
    // Settle the outer layout, so the frame has its width when read.
    let _ = frame.offset_width();

    let view = frame.content_window().unwrap();
    let shown = |selector: &str| {
        let el = inner.query_selector(selector).unwrap().unwrap();
        view.get_computed_style(&el)
            .unwrap()
            .unwrap()
            .get_property_value("display")
            .unwrap()
            != "none"
    };
    let out = (shown(".ambre-sync .label"), shown(".ambre-kbd"));
    frame.remove();
    out
}

/// A phone shows the sync dot without its label and no chord
/// (`CHROME-057`, `CHROME-058`).
///
/// A tablet restores the label, and only a desktop restores the chord.
/// Each side of both thresholds is read.
#[wasm_bindgen_test]
fn the_sync_label_and_the_chord_appear_with_the_width() {
    assert_eq!(shown_at(400), (false, false), "a phone");
    assert_eq!(shown_at(599), (false, false), "the widest phone");
    assert_eq!(shown_at(600), (true, false), "the narrowest tablet");
    assert_eq!(shown_at(1024), (true, false), "the widest tablet");
    assert_eq!(shown_at(1025), (true, true), "the narrowest desktop");
}

/// `CHROME-757`: while the edits do not reach the relay, the header reads Not
/// saved, and its tooltip says where they are and what sends them.
#[wasm_bindgen_test]
async fn edits_that_do_not_leave_read_not_saved() {
    use crate::chrome_status::Saves;
    let at = |saves| ChromeStatus {
        hydrating: Hydration::Idle,
        connected: ambre_core::LinkState::Connected,
        held: crate::CapHold::Clear,
        gone: None,
        refused: None,
        saves,
    };
    let status = RwSignal::new(at(Saves::Kept));
    let container = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&container).unwrap();
    let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
    StoredValue::new_local(mount_to(
        target,
        move || view! { <SyncBadge status=status.into() shown=SyncShown::OnTrouble /> },
    ));
    for (saves, title) in [
        (Saves::Retries, "by itself"),
        (Saves::Stopped, "a reload of the page sends them"),
        (Saves::Barred, "on this device alone"),
    ] {
        status.set(at(saves));
        leptos::task::tick().await;
        let badge = container
            .query_selector(".ambre-sync-held")
            .unwrap()
            .unwrap();
        assert_eq!(badge.text_content().unwrap(), "Not saved");
        assert!(badge.get_attribute("title").unwrap().contains(title));
    }
    status.set(at(Saves::Kept));
    leptos::task::tick().await;
    assert!(
        container
            .query_selector(".ambre-sync-held")
            .unwrap()
            .is_none()
    );
    container.remove();
}

/// `CHROME-759`: the header of a document drops its sync state on a phone, but
/// not the one that reads Not saved.
#[wasm_bindgen_test]
async fn a_phone_still_reads_not_saved() {
    let frame: web_sys::HtmlIFrameElement = document()
        .create_element("iframe")
        .unwrap()
        .dyn_into()
        .unwrap();
    frame
        .set_attribute("style", "width:390px;height:200px;border:0")
        .unwrap();
    document().body().unwrap().append_child(&frame).unwrap();
    let inner = frame.content_document().unwrap();
    let sheet = inner.create_element("style").unwrap();
    sheet.set_text_content(Some(STYLES));
    inner.head().unwrap().append_child(&sheet).unwrap();
    let status = RwSignal::new(ChromeStatus::default());
    StoredValue::new_local(mount_to(inner.body().unwrap(), move || {
        view! {
            <header class="ambre-header">
                <span class="ambre-doc-name">"Untitled"</span>
                <SyncBadge status=status.into() shown=SyncShown::Always />
            </header>
        }
    }));
    let width = |selector: &str| {
        let badge = inner.query_selector(selector).unwrap().unwrap();
        badge.get_bounding_client_rect().width()
    };
    assert!(width(".ambre-sync") < 1.0, "Synced takes no room");
    status.update(|status| status.saves = crate::chrome_status::Saves::Stopped);
    leptos::task::tick().await;
    assert!(width(".ambre-sync-held") > 40.0, "Not saved shows");
    frame.remove();
}
