//! The chords the Toile handler routes, mounted in headless Chrome.
//!
//! The handler is wasm-only, so these tests run under
//! `wasm-bindgen-test-runner` in headless Chrome (`just test-wasm`).
//! On the host target the whole file is empty.
#![cfg(target_arch = "wasm32")]

use ambre_chrome::{CommandHandler, KeyRoute, KeyTarget, Toasts};
use ambre_toile::chrome::{FindPanelState, ToileDialogs, ToileHandler};
use ambre_toile::ui::Tool;
use ambre_toile::ui::menu_bar::ZOOM_FIT;
use leptos::prelude::*;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

/// A handler over fresh signals.
fn handler() -> ToileHandler {
    ToileHandler {
        find: RwSignal::new(FindPanelState::Closed),
        tool: RwSignal::new(Tool::Select),
        menu_cmd: RwSignal::new(None),
        dropped: RwSignal::new(None),
        toasts: Toasts::new(),
        dialogs: ToileDialogs::new(),
    }
}

/// `CHROME-387`: on the board, a chord of Fit to window takes the path of
/// the zoom row, which the view resolves next frame. Typed into a text
/// field, `Shift+1` is a character, so the handler yields the key.
#[wasm_bindgen_test]
fn the_fit_chord_runs_on_the_board_and_yields_to_a_text_field() {
    let h = handler();
    let route = h.on_key(ZOOM_FIT, KeyTarget::Canvas);
    assert!(matches!(route, KeyRoute::Run(ref a) if a.is_empty()));
    assert_eq!(h.menu_cmd.get_untracked(), Some(ZOOM_FIT));
    let h = handler();
    assert!(matches!(
        h.on_key(ZOOM_FIT, KeyTarget::TextField),
        KeyRoute::Yield
    ));
    assert_eq!(h.menu_cmd.get_untracked(), None);
}
