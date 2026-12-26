//! The find panel of a sheet and of a board, from the chord to the match.
//!
//! Each test presses the keys and the buttons of the panel. The tests of the
//! sheet run a whole page.

use super::trame_page::Page;
use ambre_chrome::CommandHandler as _;
use ambre_chrome::commands::{Keymap, ModifierKeys};
use ambre_chrome::{FindMode, FindPort, FindRules, FindToggle, SearchOn};
use ambre_core::StepDirection;
use ambre_core::id::{Element, Id};
use ambre_toile::chrome::{BoardFind, ToileDialogs, ToileHandler};
use ambre_toile::message::{FindResults, ToileCommand};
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

/// `FIND-016`, `FIND-018`, `FIND-019` and `FIND-024`: `Ctrl+F` opens the panel, Enter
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
        ("A2", "1 of 3"),
        ("A3", "2 of 3"),
        ("A2", "1 of 3"),
        ("A4", "3 of 3"),
        ("A2", "1 of 3"),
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

/// `FIND-016`, `FIND-018`, `FIND-019`, `FIND-023` and `FIND-024`, on the
/// board: `Ctrl+F` opens the
/// panel through the keymap of the page. Each step resumes from the current
/// hit, forward on Enter and back on `Shift+Enter`. Escape closes the panel,
/// and the search it sends holds no query.
#[wasm_bindgen_test]
async fn the_find_keys_of_the_board_open_step_both_ways_and_close() {
    let owner = Owner::new();
    owner.set();
    let page = web_sys::window().unwrap().document().unwrap();
    let find = BoardFind::new();
    let handler = ToileHandler {
        find,
        tool: RwSignal::new(ambre_toile::ui::Tool::Select),
        menu_cmd: RwSignal::new(None),
        dropped: RwSignal::new(None),
        toasts: ambre_chrome::Toasts::new(),
        dialogs: ToileDialogs::new(),
        scope: RwSignal::new(Default::default()),
        live_start: RwSignal::new(ambre_toile::message::Broadcast::Broadcasting),
    };
    let mut keymap = Keymap::new();
    ambre_toile::chrome::bind_keys(&mut keymap);
    let palette = RwSignal::new(ambre_chrome::Openness::Closed);
    let _chords = crate::platform::listen_chords(keymap, palette, move |id, target, _| {
        let _ = handler.on_key(id, target);
    });
    let current = Id::<Element>::from_text("hit".to_owned());
    let sent = RwSignal::new(Vec::<ToileCommand>::new());
    Effect::new(move |_| {
        for ask in find.port.take() {
            sent.update(|all| all.extend(handler.on_find(ask)));
        }
    });
    let root = page.create_element("div").unwrap();
    page.body().unwrap().append_child(&root).unwrap();
    let target: web_sys::HtmlElement = root.clone().dyn_into().unwrap();
    StoredValue::new_local(mount_to(target, move || {
        view! { <ambre_chrome::FindPanel port=find.port /> }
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
    let input: &web_sys::HtmlInputElement = field.dyn_ref().unwrap();
    input.set_value("plan");
    let typed = web_sys::EventInit::new();
    typed.set_bubbles(true);
    let typed = web_sys::Event::new_with_event_init_dict("input", &typed).unwrap();
    field.dispatch_event(&typed).unwrap();
    find.found(&FindResults {
        hits: vec![current.clone()],
        focus: Some(current.clone()),
    });
    leptos::task::tick().await;
    let count = root.query_selector(".ambre-find-count").unwrap();
    assert_eq!(
        count.and_then(|el| el.text_content()).as_deref(),
        Some("1 of 1")
    );
    press(&field, "Enter", NONE);
    press(&field, "Enter", SHIFT);
    press(&field, "Escape", NONE);
    leptos::task::tick().await;
    assert!(root.query_selector(FIELD).unwrap().is_none(), "it closes");
    let steps: Vec<_> = sent
        .get_untracked()
        .into_iter()
        .map(|command| match command {
            ToileCommand::Find {
                query,
                from,
                direction,
            } => (query.is_some(), from, direction),
            other => panic!("not a search: {other:?}"),
        })
        .collect();
    assert_eq!(
        steps,
        [
            (true, None, StepDirection::Forward),
            (true, Some(current.clone()), StepDirection::Forward),
            (true, Some(current), StepDirection::Backward),
            (false, None, StepDirection::Forward),
        ]
    );
    root.remove();
}

/// `FIND-025`: on a phone and on a desktop, the panel keeps to the page area,
/// under the shell stylesheet, and no control passes its edges. On a phone the
/// canvas starts under it, so it hides no match (`FIND-026`).
#[wasm_bindgen_test]
async fn the_panel_and_its_controls_stay_inside_the_page() {
    for width in [320.0, 390.0, 800.0] {
        let page = web_sys::window().unwrap().document().unwrap();
        let frame = page.create_element("iframe").unwrap();
        let style = format!("width:{width}px;height:400px;border:0");
        frame.set_attribute("style", &style).unwrap();
        page.body().unwrap().append_child(&frame).unwrap();
        let inner: &web_sys::HtmlIFrameElement = frame.dyn_ref().unwrap();
        let inner = inner.content_document().unwrap();
        let sheet = inner.create_element("style").unwrap();
        sheet.set_text_content(Some(include_str!("../../styles.css")));
        inner.head().unwrap().append_child(&sheet).unwrap();
        let port = FindPort::new(&FindRules {
            toggles: &[FindToggle::MatchCase, FindToggle::WholeWord],
            most: FindMode::Replace,
            search: SearchOn::Typing,
        });
        let mounted = mount_to(inner.body().unwrap(), move || {
            view! {
                <div class="ambre-body" data-focus="content" style="height:400px">
                    <main class="ambre-content">
                        <canvas class="ambre-canvas"></canvas>
                        <div class="ambre-web-embeds"></div>
                        <ambre_chrome::FindPanel port=port />
                    </main>
                </div>
            }
        });
        port.open(FindMode::Replace, Some("plan".to_owned()));
        leptos::task::tick().await;
        let panel = inner.query_selector(".ambre-find-panel").unwrap().unwrap();
        let edges = panel.get_bounding_client_rect();
        assert!(edges.left() >= 0.0 && edges.right() <= width, "{width}");
        let controls = panel.query_selector_all("button, input").unwrap();
        assert_eq!(controls.length(), 10);
        for i in 0..controls.length() {
            let control: web_sys::Element = controls.item(i).unwrap().unchecked_into();
            let right = control.get_bounding_client_rect().right();
            assert!(right <= edges.right(), "{width}: {}", control.outer_html());
        }
        let content = inner.query_selector(".ambre-content").unwrap().unwrap();
        let content = content.get_bounding_client_rect();
        let phone = width < 600.0;
        let top = if phone { edges.bottom() } else { content.top() };
        for layer in [".ambre-canvas", ".ambre-web-embeds"] {
            let layer = inner.query_selector(layer).unwrap().unwrap();
            let layer = layer.get_bounding_client_rect();
            assert_eq!(
                (layer.top(), layer.bottom()),
                (top, content.bottom()),
                "{width}"
            );
        }
        drop(mounted);
        frame.remove();
    }
}

/// `CHROME-704`: a press on the entry of the Ambre menu opens the find panel
/// of a sheet.
#[wasm_bindgen_test]
async fn the_ambre_menu_opens_the_find_panel_of_a_sheet() {
    let mut page = Page::with(FRUIT).await;
    page.press_on(".ambre-brand .ambre-header-menu-button")
        .await;
    let entry = page.texts(".ambre-menu-find");
    assert_eq!(entry, ["Find and replace...Ctrl+F"]);
    page.press_on(".ambre-menu-find").await;
    assert_eq!(page.all(FIELD).len(), 1);
}

/// `CHROME-718`, `CHROME-719`: a text typed in the palette of a sheet that
/// names no command leaves the find row alone. Enter opens the panel on that
/// text, and the cell of the first match is active.
#[wasm_bindgen_test]
async fn the_palette_finds_a_typed_text_in_the_sheet() {
    const PALETTE: &str = ".ambre-palette-query";
    let mut page = Page::with(FRUIT).await;
    page.press_key("k", PRIMARY).await;
    page.type_in(PALETTE, "apple").await;
    assert_eq!(
        page.texts(".ambre-palette-row"),
        ["Find \u{201c}apple\u{201d} in the document"]
    );
    let query = page.el(PALETTE);
    let _ = page.press_key_on(&query, "Enter", NONE).await;
    assert!(page.all(".ambre-palette-modal[open]").is_empty());
    let field: web_sys::HtmlInputElement = page.el(FIELD).unchecked_into();
    assert_eq!(field.value(), "apple");
    assert_eq!(page.range(), "A2");
    assert_eq!(page.texts(".ambre-find-count"), ["1 of 3"]);
}
