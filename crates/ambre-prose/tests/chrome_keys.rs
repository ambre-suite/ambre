//! The chords the Prose handler routes, mounted in headless Chrome.
//!
//! The handler is wasm-only, so these tests run under
//! `wasm-bindgen-test-runner` in headless Chrome (`just test-wasm`).
//! On the host target the whole file is empty.
#![cfg(target_arch = "wasm32")]

use ambre_chrome::{CommandHandler, KeyRoute, KeyTarget};
use ambre_prose::chrome::ProseHandler;
use ambre_prose::commands::FIT_WINDOW;
use leptos::prelude::*;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

/// A handler over fresh signals.
fn handler() -> ProseHandler {
    ProseHandler {
        format: RwSignal::new(None),
        at_caret: RwSignal::new(None),
        intent: RwSignal::new(None),
        page_setup: RwSignal::new(ambre_prose::view::panel::PageSetup::Closed),
        now: || ambre_core::Instant::<ambre_core::Authored>::new(0),
        zone: || ambre_prose::message::TimeZone::UTC,
    }
}

/// `CHROME-387`: the chord of Fit to window lands where the zoom row leaves
/// the id, on the page and in a field. The view drains that id. The palette
/// lands there too.
#[wasm_bindgen_test]
fn the_fit_chord_reaches_the_view() {
    for target in [KeyTarget::Canvas, KeyTarget::TextField] {
        let h = handler();
        let route = h.on_key(FIT_WINDOW, target);
        assert!(
            matches!(route, KeyRoute::Run(ref a) if a.is_empty()),
            "{target:?}"
        );
        assert_eq!(h.format.get_untracked(), Some(FIT_WINDOW), "{target:?}");
    }
    let h = handler();
    assert!(h.on_command(FIT_WINDOW).is_empty());
    assert_eq!(h.format.get_untracked(), Some(FIT_WINDOW));
}
