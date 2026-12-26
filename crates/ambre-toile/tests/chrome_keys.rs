//! The chords the Toile handler routes, mounted in headless Chrome.
//!
//! The handler is wasm-only, so these tests run under
//! `wasm-bindgen-test-runner` in headless Chrome (`just test-wasm`).
//! On the host target the whole file is empty.
#![cfg(target_arch = "wasm32")]

use ambre_chrome::commands::ClipboardWrite;
use ambre_chrome::{CommandHandler, KeyRoute, KeyTarget, Toasts};
use ambre_core::PasteForm;
use ambre_toile::chrome::{BoardFind, ToileDialogs, ToileHandler};
use ambre_toile::ui::Tool;
use ambre_toile::ui::menu_bar::{NEW_SLIDE, ZOOM_FIT, ZOOM_TO_SELECTION};
use leptos::prelude::*;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

/// A handler over fresh signals.
fn handler() -> ToileHandler {
    ToileHandler {
        find: BoardFind::new(),
        tool: RwSignal::new(Tool::Select),
        menu_cmd: RwSignal::new(None),
        dropped: RwSignal::new(None),
        toasts: Toasts::new(),
        dialogs: ToileDialogs::new(),
        scope: RwSignal::new(Default::default()),
        live_start: RwSignal::new(ambre_toile::message::Broadcast::Broadcasting),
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

/// `TOILE-UI-551`, `UI-THREAD-093`: `Ctrl+M` runs New slide, on the board and
/// from a text field. The command key and M stay the system's, and a bare M
/// arms the comment tool.
#[wasm_bindgen_test]
fn ctrl_and_m_add_a_slide_and_the_command_key_does_not() {
    let press = |ctrl: bool, meta: bool| {
        let init = web_sys::KeyboardEventInit::new();
        init.set_key("m");
        init.set_code("KeyM");
        init.set_ctrl_key(ctrl);
        init.set_meta_key(meta);
        let ev = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).ok();
        let chord = ev.and_then(|ev| ambre_chrome::keybinding_from_event(&ev));
        let mut keymap = ambre_chrome::commands::Keymap::new();
        ambre_toile::chrome::bind_keys(&mut keymap);
        chord.and_then(|chord| keymap.resolve(chord))
    };
    assert_eq!(press(false, true), None, "the system minimises the window");
    assert_eq!(
        press(false, false),
        Some(ambre_toile::ui::palette::TOOL_COMMENT)
    );
    assert_eq!(press(true, false), Some(NEW_SLIDE));
    for target in [KeyTarget::Canvas, KeyTarget::TextField] {
        let h = handler();
        assert!(matches!(h.on_key(NEW_SLIDE, target), KeyRoute::Run(_)));
        assert_eq!(h.menu_cmd.get_untracked(), Some(NEW_SLIDE));
    }
}

/// `CHROME-303`: each row of Export whose label ends on an ellipsis asks its
/// options in the shell's dialog first, and no other row does. With no lone
/// frame selected, the PNG export offers the board alone (`TOILE-IO-201`).
/// Over one lone frame, its frame choice takes the path of the frame's own
/// entry (`TOILE-IO-200`).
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
    // A row that asks nothing, as the showcase does, sends its command.
    h.menu_cmd.set(None);
    // With no lone frame selected, the dialog offers the board alone, and
    // Export sends the board export (`TOILE-IO-201`).
    let actions = h.on_command(ambre_toile::ui::menu_bar::EXPORT_PNG);
    assert!(matches!(actions.as_slice(), [ShellAction::AskOptions(_)]));
    let Some(ShellAction::AskOptions(png)) = actions.first() else {
        return;
    };
    let labels: Vec<&str> = png
        .questions
        .iter()
        .flat_map(|q| q.choices.iter().map(|w| w.en))
        .collect();
    assert_eq!(labels, ["The whole board"]);
    assert!(png.default_command().is_some(), "Export sends the board");
    assert_eq!(h.menu_cmd.get_untracked(), None);
    // Over one lone frame, the frame choice sends nothing and hands the view
    // the id of the frame's own entry (`TOILE-IO-200`).
    h.scope.set(ambre_toile::ui::menu::CtxScope {
        frame: Some(ambre_core::Id::from_text("f".to_owned())),
        ..Default::default()
    });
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

/// `TOILE-UI-543`: the row of each tool in the command palette arms that
/// tool.
#[wasm_bindgen_test]
fn each_tool_row_of_the_palette_arms_its_tool() {
    use ambre_toile::ui::commands::COMMANDS;
    use ambre_toile::ui::palette::{command_for_tool, tool_for_command};
    let mut tools = 0;
    for command in COMMANDS {
        let Some(tool) = tool_for_command(command.id) else {
            continue;
        };
        tools += 1;
        // Another tool first, so the row of Select has something to change.
        let h = handler();
        h.tool.set(if tool == Tool::Select {
            Tool::Hand
        } else {
            Tool::Select
        });
        assert!(h.on_command(command.id).is_empty());
        assert_eq!(command_for_tool(h.tool.get_untracked()), Some(command.id));
        assert_eq!(h.menu_cmd.get_untracked(), None, "the view runs no tool");
    }
    assert_eq!(tools, 22, "the tools the registry declares");
}

/// `TOILE-UI-544`: Copy, Cut and Paste of a menu or of the palette take the
/// path of their keys, through the browser. Paste then lands what the
/// clipboard holds, whichever application wrote it.
#[wasm_bindgen_test]
fn the_clipboard_rows_go_through_the_browser() {
    use ambre_chrome::ShellAction;
    use ambre_toile::ui::menu::{COPY, CUT, PASTE};
    let h = handler();
    assert!(matches!(
        h.on_command(COPY)[..],
        [ShellAction::Copy(ClipboardWrite::Copy)]
    ));
    assert!(matches!(
        h.on_command(CUT)[..],
        [ShellAction::Copy(ClipboardWrite::Cut)]
    ));
    assert!(matches!(
        h.on_command(PASTE)[..],
        [ShellAction::Paste(PasteForm::Rich)]
    ));
    assert_eq!(h.menu_cmd.get_untracked(), None);
}
