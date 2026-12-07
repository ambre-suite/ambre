//! The chords the Toile handler routes, mounted in headless Chrome.
//!
//! The handler is wasm-only, so these tests run under
//! `wasm-bindgen-test-runner` in headless Chrome (`just test-wasm`).
//! On the host target the whole file is empty.
#![cfg(target_arch = "wasm32")]

use ambre_chrome::{CommandHandler, KeyRoute, KeyTarget, Toasts};
use ambre_toile::chrome::{FindPanelState, ToileDialogs, ToileHandler};
use ambre_toile::ui::Tool;
use ambre_toile::ui::menu_bar::{ZOOM_FIT, ZOOM_TO_SELECTION};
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

/// `CHROME-279`: on the board, `Shift+2` takes the path of the row of the
/// zoom to the selection, which the view resolves next frame. Typed into a
/// text field, the chord is a character, so the handler yields the key.
#[wasm_bindgen_test]
fn the_zoom_to_selection_chord_runs_on_the_board_and_yields_to_a_text_field() {
    let h = handler();
    let route = h.on_key(ZOOM_TO_SELECTION, KeyTarget::Canvas);
    assert!(matches!(route, KeyRoute::Run(ref a) if a.is_empty()));
    assert_eq!(h.menu_cmd.get_untracked(), Some(ZOOM_TO_SELECTION));
    let h = handler();
    assert!(matches!(
        h.on_key(ZOOM_TO_SELECTION, KeyTarget::TextField),
        KeyRoute::Yield
    ));
    assert_eq!(h.menu_cmd.get_untracked(), None);
}

/// `CHROME-303`: each row of Export whose label ends on an ellipsis asks its
/// options in the shell's dialog first, and no other row does. The frame
/// choice of the PNG export takes the path of the frame's own entry
/// (`TOILE-IO-200`).
#[wasm_bindgen_test]
fn each_export_row_with_an_ellipsis_asks_its_options_first() {
    use ambre_chrome::ShellAction;
    use ambre_chrome::commands::options::Answers;
    use ambre_core::index::Pos;
    let h = handler();
    for row in ambre_toile::ui::commands::FILE_MENU.exports {
        let actions = h.on_command(row.command);
        let asks = matches!(actions.as_slice(), [ShellAction::AskOptions(_)]);
        assert_eq!(asks, row.label.en.ends_with("..."), "{}", row.label.en);
    }
    let actions = h.on_command(ambre_toile::ui::menu_bar::EXPORT_PNG);
    assert!(matches!(actions.as_slice(), [ShellAction::AskOptions(_)]));
    for action in actions {
        let ShellAction::AskOptions(png) = action else {
            continue;
        };
        h.menu_cmd.set(None);
        let mut answers = Answers::first(&png.questions);
        answers.set(Pos::ZERO, Pos::new(1));
        assert!((png.build)(&answers).is_none(), "the view sends the frame");
        assert_eq!(
            h.menu_cmd.get_untracked(),
            Some(ambre_toile::ui::menu::EXPORT_FRAME_PNG)
        );
    }
}
