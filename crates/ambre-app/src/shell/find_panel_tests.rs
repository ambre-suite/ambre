//! The find panel of a sheet and of a board, from the chord to the match.
//!
//! Each test presses the keys and the buttons of the panel. The tests of the
//! sheet run a whole page.

use super::trame_page::Page;
use ambre_chrome::CommandHandler as _;
use ambre_chrome::commands::{Keymap, ModifierKeys};
use ambre_core::StepDirection;
use ambre_core::id::{Element, Id};
use ambre_toile::chrome::{FindPanel, FindPanelState, FindRequest, ToileDialogs, ToileHandler};
use ambre_toile::message::FindResults;
use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast as _;
use wasm_bindgen_test::wasm_bindgen_test;

const NONE: ambre_core::Flags<ModifierKeys> = ModifierKeys::NONE;
const PRIMARY: ambre_core::Flags<ModifierKeys> = ModifierKeys::PRIMARY;
const SHIFT: ambre_core::Flags<ModifierKeys> = ModifierKeys::SHIFT;

/// Four cells of column A. The first holds no match.
const FRUIT: &[(u32, u32, &str)] = &[
    (0, 0, "fruit"),
    (1, 0, "apple"),
    (2, 0, "apple pie"),
    (3, 0, "apple"),
];
const FIELD: &str = ".ambre-find-input";

/// Press `key` in the find field.
async fn press_in_field(page: &mut Page, key: &str, mods: ambre_core::Flags<ModifierKeys>) {
    let field = page.el(FIELD);
    let _ = page.press_key_on(&field, key, mods).await;
}

/// `FIND-016`, `FIND-018` and `FIND-019`: `Ctrl+F` opens the panel, Enter
/// steps forward and `Shift+Enter` steps back. Escape and the close button
/// close the panel and clear the highlight.
#[wasm_bindgen_test]
async fn the_find_keys_open_step_both_ways_and_close() {
    let mut page = Page::with(FRUIT).await;
    page.press_key("f", PRIMARY).await;
    assert_eq!(page.all(FIELD).len(), 1, "the query field alone");
    let focused = page.el(FIELD);
    assert!(
        focused.matches(":focus").unwrap(),
        "the keys go to the field"
    );

    page.type_in(FIELD, "apple").await;
    let mut reached = Vec::new();
    for mods in [NONE, NONE, SHIFT, SHIFT, NONE] {
        press_in_field(&mut page, "Enter", mods).await;
        reached.push((page.range(), page.texts(".ambre-find-count").concat()));
    }
    let expected = [
        ("A2", "1/3"),
        ("A3", "2/3"),
        ("A2", "1/3"),
        ("A4", "3/3"),
        ("A2", "1/3"),
    ]
    .map(|(cell, count)| (cell.to_owned(), count.to_owned()));
    assert_eq!(reached, expected);

    press_in_field(&mut page, "Escape", NONE).await;
    assert!(page.all(".ambre-find-panel").is_empty(), "Escape closes it");
    page.press_key("f", PRIMARY).await;
    page.press_on(".ambre-find-close").await;
    assert!(
        page.all(".ambre-find-panel").is_empty(),
        "so does the button"
    );
}

/// `FIND-017` and `FIND-021`: `Ctrl+H` opens the panel with its replacement
/// row. Replace rewrites the match under the cursor and advances. Replace all
/// rewrites every match left.
#[wasm_bindgen_test]
async fn the_replace_chord_opens_the_row_whose_buttons_rewrite() {
    let mut page = Page::with(FRUIT).await;
    page.press_key("h", PRIMARY).await;
    assert_eq!(page.all(FIELD).len(), 2, "the query and the replacement");
    page.type_in(FIELD, "apple").await;
    page.type_in(".ambre-find-indent .ambre-find-input", "pear")
        .await;
    press_in_field(&mut page, "Enter", NONE).await;
    page.press_on(".ambre-find-replace").await;
    assert_eq!(page.column(0, 4), ["fruit", "pear", "apple pie", "apple"]);
    assert_eq!(page.range(), "A3", "the next match");
    page.press_on(".ambre-find-replace-all").await;
    assert_eq!(page.column(0, 4), ["fruit", "pear", "pear pie", "pear"]);
}

/// `FIND-016`, `FIND-018` and `FIND-019`, on the board: `Ctrl+F` opens the
/// panel through the keymap of the page. Each step resumes from the current
/// hit, forward on Enter and back on `Shift+Enter`. Escape closes the panel,
/// and the search it sends holds no query.
#[wasm_bindgen_test]
async fn the_find_keys_of_the_board_open_step_both_ways_and_close() {
    let owner = Owner::new();
    owner.set();
    let page = web_sys::window().unwrap().document().unwrap();
    let find = RwSignal::new(FindPanelState::Closed);
    let handler = ToileHandler {
        find,
        tool: RwSignal::new(ambre_toile::ui::Tool::Select),
        menu_cmd: RwSignal::new(None),
        dropped: RwSignal::new(None),
        toasts: ambre_chrome::Toasts::new(),
        dialogs: ToileDialogs::new(),
        scope: RwSignal::new(Default::default()),
    };
    let mut keymap = Keymap::new();
    ambre_toile::chrome::bind_keys(&mut keymap);
    let palette = RwSignal::new(ambre_chrome::Openness::Closed);
    let _chords = crate::platform::listen_chords(keymap, palette, move |id, target, _| {
        let _ = handler.on_key(id, target);
    });
    let current = Id::<Element>::from_text("hit".to_owned());
    let result = RwSignal::new(Some(FindResults {
        hits: vec![current.clone()],
        focus: Some(current.clone()),
    }));
    let sent = RwSignal::new(Vec::<FindRequest>::new());
    let root = page.create_element("div").unwrap();
    page.body().unwrap().append_child(&root).unwrap();
    let target: web_sys::HtmlElement = root.clone().dyn_into().unwrap();
    StoredValue::new_local(mount_to(target, move || {
        let on_find = Callback::new(move |request| sent.update(|all| all.push(request)));
        view! { <FindPanel state=find result=result on_find=on_find /> }
    }));
    let press = |on: &web_sys::EventTarget, key: &str, mods: ambre_core::Flags<ModifierKeys>| {
        let init = web_sys::KeyboardEventInit::new();
        init.set_key(key);
        init.set_bubbles(true);
        init.set_ctrl_key(mods.contains(ModifierKeys::PRIMARY));
        init.set_shift_key(mods.contains(ModifierKeys::SHIFT));
        let event =
            web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap();
        on.dispatch_event(&event).unwrap();
    };
    press(&page.body().unwrap(), "f", PRIMARY);
    leptos::task::tick().await;
    let field = root
        .query_selector(FIELD)
        .unwrap()
        .expect("the chord opens the panel");
    press(&field, "Enter", NONE);
    press(&field, "Enter", SHIFT);
    let steps: Vec<_> = sent
        .get_untracked()
        .into_iter()
        .map(|request| (request.from, request.direction))
        .collect();
    assert_eq!(
        steps,
        [
            (Some(current.clone()), StepDirection::Forward),
            (Some(current), StepDirection::Backward),
        ]
    );
    press(&field, "Escape", NONE);
    leptos::task::tick().await;
    assert!(root.query_selector(FIELD).unwrap().is_none(), "it closes");
    let last = sent.get_untracked().pop().expect("a last search");
    assert_eq!(last.query, None, "the search closes with the panel");
    root.remove();
}
