// ambre-app/src/shell/sync_badge.rs
// ============================================================================
// The sync state in the header: a dot and a label, both read from one signal.
// The stylesheet hides the label below the tablet width (`CHROME-058`), so a
// phone shows the dot alone.
// ============================================================================

use super::super::ChromeStatus;
use ambre_chrome::Show;
use leptos::prelude::*;

/// When the header shows the sync state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SyncShown {
    /// At every state: a document page, where a person checks that the work is saved.
    Always,
    /// While the link is down or the page syncs again alone: Murmure, where a message
    /// that sent already says so (`CHROME-397`).
    OnTrouble,
}

/// The header's sync state: a coloured dot and its label, at the states `shown` keeps.
#[component]
pub(super) fn SyncBadge(status: Signal<ChromeStatus>, shown: SyncShown) -> impl IntoView {
    view! {
        // A quiet header still shows the states of trouble: no link, or a sync again.
        <Show when=move || {
            let now = status.get();
            match shown {
                SyncShown::Always => true,
                SyncShown::OnTrouble => now.hydrating || !now.connected.is_connected(),
            }
        }>
            <span class="ambre-sync">
                <span class=move || status.get().dot_class()></span>
                <span class="label">{move || status.get().label()}</span>
            </span>
        </Show>
    }
}

#[cfg(test)]
mod tests {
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
            hydrating: false,
            connected: ambre_core::LinkState::Connected,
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
            hydrating: false,
            connected: ambre_core::LinkState::Disconnected,
        });
        leptos::task::tick().await;
        assert_eq!(text(&container, ".label"), "Offline");
        let dot = container.query_selector(".dot").unwrap().unwrap();
        assert_eq!(dot.class_name(), "dot offline");
        container.remove();
    }

    /// On Murmure the badge shows only while the link is down or the page syncs again: a
    /// synced page shows none (`CHROME-397`).
    #[wasm_bindgen_test]
    async fn a_murmure_badge_shows_offline_and_syncing_alone() {
        let status = RwSignal::new(ChromeStatus {
            hydrating: false,
            connected: ambre_core::LinkState::Connected,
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
            hydrating: false,
            connected: ambre_core::LinkState::Disconnected,
        });
        leptos::task::tick().await;
        assert_eq!(text(&container, ".label"), "Offline");
        status.set(ChromeStatus {
            hydrating: true,
            connected: ambre_core::LinkState::Connected,
        });
        leptos::task::tick().await;
        assert_eq!(text(&container, ".label"), "Syncing");
        status.set(ChromeStatus {
            hydrating: false,
            connected: ambre_core::LinkState::Connected,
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
}
