use super::*;
use wasm_bindgen_test::wasm_bindgen_test;

/// A parsed container naming `document_id`, of a Prose document.
fn header_naming(document_id: Id<Document>) -> ambre_client_core::docfile::AmbreHeader {
    let payload = ambre_core::Payload::<ambre_core::SnapshotBytes>::new(vec![1, 2, 3]);
    let file = ambre_client_core::docfile::write_ambre_plaintext(
        ambre_bus::DocType::Prose,
        document_id,
        &payload,
    );
    ambre_client_core::docfile::read_ambre_plaintext(&file).expect("the file reads")
}

/// `SETTINGS-029`, `SETTINGS-037`, `SETTINGS-039`: the boot hint the page
/// keeps reads back whole from the storage, and a sign-out deletes it.
#[wasm_bindgen_test]
fn the_boot_hint_reads_back_from_the_storage_and_a_sign_out_deletes_it() {
    let hint = ambre_client_core::BootHint {
        theme: ambre_client_core::ThemeChoice::Light,
        interface_language: ambre_client_core::DocumentLocale::parse("fr").expect("a tag"),
    };
    keep_boot_hint(&hint);
    assert_eq!(boot_hint(), Some(hint.clone()));
    let dark = ambre_client_core::BootHint {
        theme: ambre_client_core::ThemeChoice::Dark,
        ..hint
    };
    keep_boot_hint(&dark);
    assert_eq!(boot_hint(), Some(dark), "a later change rewrites it");
    forget_boot_hint();
    assert_eq!(boot_hint(), None);
}

/// `SETTINGS-032`: a page boots in the theme of the hint the storage
/// holds, whatever the system asks for.
#[wasm_bindgen_test]
fn a_page_boots_in_the_theme_of_the_stored_boot_hint() {
    keep_boot_hint(&ambre_client_core::BootHint {
        theme: ambre_client_core::ThemeChoice::Light,
        interface_language: ambre_client_core::DocumentLocale::NONE,
    });
    for system in [ambre_canvas::Theme::Light, ambre_canvas::Theme::Dark] {
        assert_eq!(
            crate::settings_view::boot_theme(boot_hint().as_ref(), system),
            ambre_canvas::Theme::Light
        );
    }
    forget_boot_hint();
    assert_eq!(
        crate::settings_view::boot_theme(boot_hint().as_ref(), ambre_canvas::Theme::Dark),
        ambre_canvas::Theme::Dark,
        "with no hint the system decides"
    );
}

/// `SETTINGS-033`: a page boots in the interface language of the hint
/// the storage holds, whatever the browser asks for.
#[wasm_bindgen_test]
fn a_page_boots_in_the_language_of_the_stored_boot_hint() {
    use ambre_chrome::commands::Locale;
    let english = ambre_client_core::DocumentLocale::parse("en").expect("a tag");
    keep_boot_hint(&ambre_client_core::BootHint {
        theme: ambre_client_core::ThemeChoice::System,
        interface_language: ambre_client_core::DocumentLocale::parse("fr").expect("a tag"),
    });
    assert_eq!(
        crate::settings_view::boot_language(boot_hint().as_ref(), &english),
        Locale::Fr
    );
    forget_boot_hint();
    assert_eq!(
        crate::settings_view::boot_language(boot_hint().as_ref(), &english),
        Locale::En,
        "with no hint the browser decides"
    );
}

/// An opened file never lands on the document its header names, so it
/// replaces no local copy and drops no local delta (`DOCFILE-021`,
/// audit `P50`). The type and the payload stay the file's.
#[wasm_bindgen_test]
fn an_opened_file_never_lands_on_the_document_its_header_names() {
    let held = Id::<Document>::mint();
    let landing = landing_of(header_naming(held));
    assert_ne!(
        landing.document_id, held,
        "the header names a held document"
    );
    assert_eq!(landing.doc_type, ambre_bus::DocType::Prose);
    assert_eq!(landing.payload.as_bytes(), &[1, 2, 3]);
}

/// Two opens of one file land as two documents, so the second open
/// cannot replace what the first one landed either (`DOCFILE-021`).
#[wasm_bindgen_test]
fn two_opens_of_one_file_land_as_two_documents() {
    let named = Id::<Document>::mint();
    let first = landing_of(header_naming(named));
    let second = landing_of(header_naming(named));
    assert_ne!(first.document_id, second.document_id);
}

/// The page point at `(x, y)`, in CSS px.
fn css_point(x: f32, y: f32) -> ambre_core::Point<ambre_core::Px<ambre_core::Css>> {
    ambre_core::Point::new(
        ambre_core::Px::<ambre_core::Css>::new(x),
        ambre_core::Px::<ambre_core::Css>::new(y),
    )
}

/// The document's `data-theme`, as the stylesheet reads it.
fn document_theme() -> Option<String> {
    web_sys::window()?
        .document()?
        .document_element()?
        .get_attribute("data-theme")
}

/// One switch reaches the canvas control and the document attribute
/// together (`UI-THREAD-032`).
///
/// A switch that set one half alone would leave the chrome and the
/// canvas in different themes.
#[wasm_bindgen_test]
fn a_theme_switch_reaches_both_halves() {
    let control = ambre_canvas::ThemeControl::new(ambre_canvas::Theme::Dark);
    apply_theme_attr(control.get());
    assert_eq!(document_theme().as_deref(), Some("dark"));

    let next = switch_theme(&control);
    assert_eq!(next, ambre_canvas::Theme::Light);
    assert_eq!(control.get(), ambre_canvas::Theme::Light, "the canvas half");
    assert_eq!(
        document_theme().as_deref(),
        Some("light"),
        "the browser half"
    );

    switch_theme(&control);
    assert_eq!(control.get(), ambre_canvas::Theme::Dark);
    assert_eq!(document_theme().as_deref(), Some("dark"));
}

/// A page boots in the theme the system asks for, light or dark, and in
/// the one the browser reports here (`UI-THREAD-065`).
#[wasm_bindgen_test]
fn a_page_boots_in_the_theme_the_system_asks_for() {
    assert_eq!(boot_theme(SystemScheme::Light), ambre_canvas::Theme::Light);
    assert_eq!(boot_theme(SystemScheme::Dark), ambre_canvas::Theme::Dark);
    let asked = web_sys::window()
        .and_then(|w| w.match_media("(prefers-color-scheme: dark)").ok().flatten())
        .expect("a media query");
    let expected = if asked.matches() {
        SystemScheme::Dark
    } else {
        SystemScheme::Light
    };
    assert_eq!(system_scheme(), expected);
}

/// What `target_is_editable` reads off a real `keydown` dispatched on an
/// element of this tag, with this `contenteditable` value.
fn keydown_reads_editable(tag: &str, content_editable: Option<&str>) -> bool {
    use std::cell::Cell;
    use std::rc::Rc;
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;

    let document = web_sys::window()
        .and_then(|w| w.document())
        .expect("a document");
    let el = document.create_element(tag).expect("an element");
    if let Some(value) = content_editable {
        el.set_attribute("contenteditable", value)
            .expect("an attribute");
    }
    document
        .body()
        .expect("a body")
        .append_child(&el)
        .expect("attached");
    let read = Rc::new(Cell::new(None));
    let sink = read.clone();
    let listener = Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(move |ev| {
        sink.set(Some(target_is_editable(&ev)));
    });
    el.add_event_listener_with_callback("keydown", listener.as_ref().unchecked_ref())
        .expect("a listener");
    let init = web_sys::KeyboardEventInit::new();
    init.set_key("v");
    let ev = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init)
        .expect("an event");
    el.dispatch_event(&ev).expect("dispatched");
    el.remove();
    read.get().expect("the listener ran")
}

/// A key typed into a text field or a contenteditable host reads as typing,
/// so a bare tool chord leaves it alone. A key on any other element does
/// not. The decision is read off the event target, not passed in.
#[wasm_bindgen_test]
fn a_key_typed_into_a_field_reads_as_typing() {
    assert!(keydown_reads_editable("input", None));
    assert!(keydown_reads_editable("textarea", None));
    assert!(keydown_reads_editable("div", Some("true")));
    assert!(!keydown_reads_editable("div", None));
    assert!(!keydown_reads_editable("button", None));
}

/// A right-click on `id` at (12, 34): whether the browser menu stayed
/// shut. The element lives in the body for the click alone.
fn right_click(id: &str) -> bool {
    let el = leptos::prelude::document()
        .create_element("canvas")
        .expect("a canvas");
    el.set_id(id);
    menu_event_on(el)
}

/// The menu event a key raises on the text pipe that holds the focus:
/// whether the browser menu stayed shut.
fn menu_key_on_the_pipe() -> bool {
    let el = leptos::prelude::document()
        .create_element("textarea")
        .expect("a textarea");
    el.set_class_name("ambre-input");
    menu_event_on(el)
}

/// A `contextmenu` at (12, 34) on `el`, in the body for the event alone.
fn menu_event_on(el: web_sys::Element) -> bool {
    let document = leptos::prelude::document();
    document
        .body()
        .expect("a body")
        .append_child(&el)
        .expect("in the body");
    let init = web_sys::PointerEventInit::new();
    init.set_bubbles(true);
    init.set_cancelable(true);
    init.set_client_x(12);
    init.set_client_y(34);
    let ev =
        web_sys::PointerEvent::new_with_event_init_dict("contextmenu", &init).expect("an event");
    el.dispatch_event(&ev).expect("dispatched");
    el.remove();
    ev.default_prevented()
}

/// A right-click on the content's canvas or on the thread's, mounted
/// after the listener, opens the menu at its point. While `silent`
/// holds it opens nothing, and a right-click elsewhere keeps the
/// browser menu (the Murmure message list spec).
#[wasm_bindgen_test]
fn a_right_click_on_either_canvas_opens_the_menu_at_its_point() {
    // A scoped owner: one left current would dispose the signals of the
    // tests that follow.
    Owner::new().with(right_clicks_open_the_menu);
}

fn right_clicks_open_the_menu() {
    let ctx_menu = RwSignal::new(None);
    let silent = RwSignal::new(false);
    install_canvas_context_menu(ctx_menu, silent.into(), Signal::stored(false));
    for id in MENU_CANVASES {
        ctx_menu.set(None);
        assert!(
            right_click(id.as_str()),
            "{id}: the browser menu stays shut"
        );
        assert_eq!(
            ctx_menu.get_untracked(),
            Some(css_point(12.0, 34.0)),
            "{id}"
        );
    }
    ctx_menu.set(None);
    silent.set(true);
    assert!(right_click(crate::host::THREAD_CANVAS.as_str()));
    assert_eq!(ctx_menu.get_untracked(), None, "silent opens nothing");
    silent.set(false);
    assert!(!right_click("elsewhere"), "the browser menu of the page");
    assert_eq!(ctx_menu.get_untracked(), None);
}

/// A menu the page placed from a key keeps its point. The event the key
/// raises on a canvas or on the text pipe only keeps the browser menu
/// shut. With nothing placed, the pipe keeps its browser menu (the
/// Murmure message list spec).
///
/// The pipe stands for any element outside the canvases.
#[wasm_bindgen_test]
fn a_menu_the_page_placed_keeps_its_point_and_the_browsers_stays_shut() {
    Owner::new().with(a_placed_menu_keeps_its_point);
}

fn a_placed_menu_keeps_its_point() {
    let ctx_menu = RwSignal::new(None);
    let placed = RwSignal::new(false);
    install_canvas_context_menu(ctx_menu, Signal::stored(false), placed.into());
    assert!(!menu_key_on_the_pipe(), "nothing placed: the browser's");
    assert_eq!(ctx_menu.get_untracked(), None);

    placed.set(true);
    ctx_menu.set(Some(css_point(1.0, 2.0)));
    assert!(menu_key_on_the_pipe(), "the pipe's browser menu stays shut");
    assert!(
        right_click(crate::host::THREAD_CANVAS.as_str()),
        "and the canvas's"
    );
    assert_eq!(
        ctx_menu.get_untracked(),
        Some(css_point(1.0, 2.0)),
        "the point stays"
    );
}

/// A key pressed on the body, which bubbles to the document. Answers
/// whether a listener took the key from the browser.
fn press_on_body(key: &str, code: &str, ctrl: bool) -> bool {
    let body = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.body())
        .expect("a body");
    let init = web_sys::KeyboardEventInit::new();
    init.set_key(key);
    init.set_code(code);
    init.set_ctrl_key(ctrl);
    init.set_bubbles(true);
    init.set_cancelable(true);
    let ev = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init)
        .expect("a key event");
    body.dispatch_event(&ev).expect("dispatched");
    ev.default_prevented()
}

/// `CHROME-734`: reload, full screen and the tools of the browser stay with it in
/// every application, but F5 on a board, which presents it.
#[wasm_bindgen_test]
fn the_function_keys_of_the_browser_stay_with_it() {
    type Bind = fn(&mut Keymap);
    const RELOAD: &[(&str, bool)] = &[("F5", false), ("F5", true)];
    let binds: [(Bind, &'static [(&'static str, bool)]); 4] = [
        (ambre_prose::ui::commands::bind_keys, RELOAD),
        (crate::trame_chrome::bind_keys, RELOAD),
        (crate::toile_chrome::bind_keys, &[]),
        (ambre_murmure::ui::commands::bind_keys, RELOAD),
    ];
    let pipe = leptos::prelude::document().body().expect("a body");
    for (bind, reload) in binds {
        for (key, shift) in [("F11", false), ("F12", false)].iter().chain(reload) {
            Owner::new().with(|| {
                let mut keymap = Keymap::new();
                bind(&mut keymap);
                let palette = RwSignal::new(ambre_chrome::Openness::Closed);
                let _listeners = listen_chords(keymap, palette, move |id, _, event| {
                    event.prevent_default();
                    panic!("{key} runs {id:?}");
                })
                .expect("the listeners");
                let init = web_sys::KeyboardEventInit::new();
                init.set_key(key);
                init.set_code(key);
                init.set_shift_key(*shift);
                init.set_bubbles(true);
                init.set_cancelable(true);
                let ev =
                    web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init)
                        .expect("a key event");
                pipe.dispatch_event(&ev).expect("dispatched");
                assert!(!ev.default_prevented(), "{key}");
            });
        }
    }
}

/// Press `Ctrl+Alt` and a key on the body, with Prose's keymap listening.
/// Answers the commands that ran, and whether the browser lost the key.
fn press_with_ctrl_alt(
    key: &str,
    code: &str,
    more: impl Fn(&web_sys::KeyboardEventInit),
) -> (Vec<StaticKey<Commands>>, bool) {
    Owner::new().with(|| {
        let mut keymap = Keymap::new();
        ambre_prose::ui::commands::bind_keys(&mut keymap);
        let ran = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let sink = ran.clone();
        let palette = RwSignal::new(ambre_chrome::Openness::Closed);
        let _listeners = listen_chords(keymap, palette, move |id, _, event| {
            sink.borrow_mut().push(id);
            event.prevent_default();
        })
        .expect("the listeners");
        let init = web_sys::KeyboardEventInit::new();
        init.set_key(key);
        init.set_code(code);
        init.set_ctrl_key(true);
        init.set_alt_key(true);
        init.set_bubbles(true);
        init.set_cancelable(true);
        more(&init);
        let ev = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init)
            .expect("a key event");
        leptos::prelude::document()
            .body()
            .expect("a body")
            .dispatch_event(&ev)
            .expect("dispatched");
        let ran = ran.borrow().clone();
        (ran, ev.default_prevented())
    })
}

/// Windows reports `AltGr` as `Ctrl` with `Alt`. A letter it types on the key
/// of a format chord runs no command, and the browser keeps the key, so the
/// letter is typed. The same keys under a true `Ctrl+Alt` run the command.
#[wasm_bindgen_test]
fn a_letter_typed_with_altgr_runs_no_format_chord() {
    use ambre_prose::ui::commands::{COPY_FORMAT, PASTE_FORMAT};
    for (typed, code) in [
        ("\u{107}", "KeyC"),
        ("\u{106}", "KeyC"),
        ("\u{a9}", "KeyC"),
        ("\u{201c}", "KeyV"),
        ("@", "KeyV"),
    ] {
        let pressed = press_with_ctrl_alt(typed, code, |init| init.set_modifier_alt_graph(true));
        assert_eq!(pressed, (Vec::new(), false), "AltGr types {typed}");
    }
    for (key, code, id) in [("c", "KeyC", COPY_FORMAT), ("v", "KeyV", PASTE_FORMAT)] {
        let pressed = press_with_ctrl_alt(key, code, |_| ());
        assert_eq!(pressed, (vec![id], true), "Ctrl+Alt+{key}");
    }
}

/// `Ctrl+Alt` with the key of a digit runs the command of its
/// heading level. The key decides and not its character, so a French keyboard
/// answers, where that key types a sign with no Shift. The browser keeps the
/// key when `AltGr` types a sign there, and no command runs.
#[wasm_bindgen_test]
fn ctrl_alt_and_a_digit_set_a_heading_and_altgr_types_its_sign() {
    use ambre_prose::ui::commands::HEADING_LEVELS;
    let keys = [
        ("1", "&", "\u{b9}", "Digit1"),
        ("2", "\u{e9}", "~", "Digit2"),
        ("3", "\"", "#", "Digit3"),
        ("4", "'", "{", "Digit4"),
        ("5", "(", "[", "Digit5"),
        ("6", "-", "|", "Digit6"),
    ];
    for ((us, french, signed, code), (id, _)) in keys.into_iter().zip(HEADING_LEVELS) {
        for typed in [us, french] {
            let pressed = press_with_ctrl_alt(typed, code, |_| ());
            assert_eq!(pressed, (vec![id], true), "Ctrl+Alt+{typed} on {code}");
        }
        let altgr = press_with_ctrl_alt(signed, code, |init| init.set_modifier_alt_graph(true));
        assert_eq!(altgr, (Vec::new(), false), "AltGr types {signed}");
        let held = press_with_ctrl_alt(us, code, |init| init.set_repeat(true));
        assert_eq!(held, (Vec::new(), true), "{code} held down");
    }
}

/// A held key sends its press again, and the format commands ignore each one.
/// The browser gets none of them. Another chord repeats.
#[wasm_bindgen_test]
fn a_held_format_chord_runs_once() {
    use ambre_prose::ui::commands::BOLD;
    let held = |init: &web_sys::KeyboardEventInit| init.set_repeat(true);
    for (key, code) in [("c", "KeyC"), ("v", "KeyV")] {
        let pressed = press_with_ctrl_alt(key, code, held);
        assert_eq!(pressed, (Vec::new(), true), "{key} held down");
    }
    let bold = press_with_ctrl_alt("b", "KeyB", |init| {
        held(init);
        init.set_alt_key(false);
    });
    assert_eq!(bold, (vec![BOLD], true), "Ctrl+B held down");
}

/// `UI-THREAD-077`, `CHROME-575`: on the keymap of Prose, `Ctrl+K` runs
/// the palette, and `K` next closes the palette and runs Link. A pointer
/// press between the two disarms the first step, as `Escape` does, and
/// `K` then runs nothing and stays the browser's.
#[wasm_bindgen_test]
fn a_two_step_chord_runs_on_its_second_key_and_a_pointer_press_disarms_it() {
    Owner::new().with(two_steps_on_the_document);
}

fn two_steps_on_the_document() {
    use ambre_prose::ui::commands::{LINK, PALETTE};
    let mut keymap = Keymap::new();
    ambre_prose::ui::commands::bind_keys(&mut keymap);
    let palette = RwSignal::new(ambre_chrome::Openness::Closed);
    let ran = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let sink = ran.clone();
    let listeners = listen_chords(keymap, palette, move |id, _, event| {
        sink.borrow_mut().push(id);
        if id == PALETTE {
            palette.set(ambre_chrome::Openness::Open);
        }
        event.prevent_default();
    })
    .expect("listeners");
    let take = || std::mem::take(&mut *ran.borrow_mut());

    assert!(press_on_body("k", "KeyK", true), "the first step");
    assert_eq!(take(), [PALETTE]);
    assert_eq!(palette.get_untracked(), ambre_chrome::Openness::Open);
    assert!(press_on_body("k", "KeyK", false), "the second step");
    assert_eq!(take(), [LINK]);
    assert_eq!(
        palette.get_untracked(),
        ambre_chrome::Openness::Closed,
        "the second step closes the palette"
    );
    assert!(!press_on_body("k", "KeyK", false), "K alone is typed");
    assert!(take().is_empty());

    assert!(press_on_body("k", "KeyK", true));
    let body = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.body())
        .expect("a body");
    let down = web_sys::PointerEvent::new("pointerdown").expect("a pointer event");
    body.dispatch_event(&down).expect("dispatched");
    assert!(
        !press_on_body("k", "KeyK", false),
        "a press disarmed the step"
    );
    assert_eq!(take(), [PALETTE]);

    assert!(press_on_body("k", "KeyK", true));
    assert!(!press_on_body("Escape", "Escape", false));
    assert!(
        !press_on_body("k", "KeyK", false),
        "Escape disarmed the step"
    );
    assert_eq!(take(), [PALETTE]);
    drop(listeners);
}

/// `CHROME-103`: a pipe that is not typed text gives a bare key to the
/// keymap. Once it is typed text again, the key stays on the pipe.
#[wasm_bindgen_test]
fn a_pipe_that_is_not_typing_gives_its_keys_to_the_keymap() {
    let document = web_sys::window()
        .and_then(|w| w.document())
        .expect("a document");
    let body = document.body().expect("a body");
    let pipe = ambre_canvas::TextInput::create(&document, &body);
    let reads = || {
        use std::cell::Cell;
        use std::rc::Rc;
        use wasm_bindgen::JsCast;
        use wasm_bindgen::closure::Closure;

        let read = Rc::new(Cell::new(None));
        let sink = read.clone();
        let listener = Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(move |ev| {
            sink.set(Some(target_is_editable(&ev)));
        });
        let el = pipe.element();
        el.add_event_listener_with_callback("keydown", listener.as_ref().unchecked_ref())
            .expect("a listener");
        let init = web_sys::KeyboardEventInit::new();
        init.set_key("v");
        let ev = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init)
            .expect("an event");
        el.dispatch_event(&ev).expect("dispatched");
        el.remove_event_listener_with_callback("keydown", listener.as_ref().unchecked_ref())
            .expect("removed");
        read.get().expect("the listener ran")
    };
    assert!(reads(), "a pipe is typed text by default");
    pipe.set_typing(ambre_canvas::Typing::Commands);
    assert!(!reads(), "a board with no editor open");
    pipe.set_typing(ambre_canvas::Typing::Text);
    assert!(reads(), "a board with an editor open");
    pipe.element().remove();
}

/// `CHROME-702`: after a press of a control, the pipe of the page still says
/// whether a character is text. A chord is a command from there.
#[wasm_bindgen_test]
fn a_character_off_the_pipe_is_text_when_the_pipe_takes_text() {
    let document = web_sys::window()
        .and_then(|w| w.document())
        .expect("a document");
    let body = document.body().expect("a body");
    let button = document.create_element("button").expect("a button");
    body.append_child(&button).expect("attached");
    assert!(!reads_editable(&button, "n", false), "a page with no pipe");

    let pipe = ambre_canvas::TextInput::create(&document, &body);
    assert!(reads_editable(&button, "n", false));
    assert!(!reads_editable(&button, "n", true), "a chord");
    assert!(!reads_editable(&button, "Delete", false), "no character");
    pipe.set_typing(ambre_canvas::Typing::Commands);
    assert!(!reads_editable(&button, "n", false), "a tool key");
    pipe.element().remove();
    button.remove();
}

/// Whether `target_is_editable` reads `el` as a text field, for a key
/// `key` with the primary modifier held or not.
fn reads_editable(el: &web_sys::Element, key: &str, ctrl: bool) -> bool {
    let init = web_sys::KeyboardEventInit::new();
    init.set_ctrl_key(ctrl);
    reads_editable_with(el, key, &init)
}

/// The same, with the modifiers `init` holds.
fn reads_editable_with(
    el: &web_sys::Element,
    key: &str,
    init: &web_sys::KeyboardEventInit,
) -> bool {
    use std::cell::Cell;
    use std::rc::Rc;
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;

    let read = Rc::new(Cell::new(None));
    let sink = read.clone();
    let listener = Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(move |ev| {
        sink.set(Some(target_is_editable(&ev)));
    });
    el.add_event_listener_with_callback("keydown", listener.as_ref().unchecked_ref())
        .expect("a listener");
    init.set_key(key);
    let ev = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", init)
        .expect("an event");
    el.dispatch_event(&ev).expect("dispatched");
    el.remove_event_listener_with_callback("keydown", listener.as_ref().unchecked_ref())
        .expect("removed");
    read.get().expect("the listener ran")
}

/// A page is typed text, and its pipe once yielded `Ctrl+B` as a chrome
/// field does, so the bold chord never reached a Prose page. A chord with
/// the modifier on a content pipe is the page's. A chrome field keeps it,
/// and a bare key stays typed text.
#[wasm_bindgen_test]
fn a_modifier_chord_on_a_typing_pipe_is_the_pages() {
    let document = web_sys::window()
        .and_then(|w| w.document())
        .expect("a document");
    let body = document.body().expect("a body");
    // A page never sets the pipe's typing: it is typed text from the start.
    let pipe = ambre_canvas::TextInput::create(&document, &body);
    assert!(
        !reads_editable(pipe.element(), "b", true),
        "Ctrl+B on the pipe"
    );
    assert!(reads_editable(pipe.element(), "b", false), "b on the pipe");

    let field = document.create_element("input").expect("an input");
    body.append_child(&field).expect("attached");
    assert!(
        reads_editable(&field, "b", true),
        "Ctrl+B in a chrome field"
    );
    field.remove();
    pipe.element().remove();
}

/// `CHROME-712`, `CHROME-730`: an arrow held with Alt on the pipe is a key of the keymap. A
/// letter held with Alt stays typed text there, and a chrome field keeps both.
/// A function key goes the way of the arrow.
#[wasm_bindgen_test]
fn an_arrow_held_with_alt_on_the_pipe_is_a_chord() {
    let document = leptos::prelude::document();
    let body = document.body().expect("a body");
    let pipe = ambre_canvas::TextInput::create(&document, &body);
    let field = document.create_element("input").expect("an input");
    body.append_child(&field).expect("attached");
    let held = |el: &web_sys::Element, key: &str| {
        let init = web_sys::KeyboardEventInit::new();
        init.set_alt_key(true);
        init.set_shift_key(true);
        reads_editable_with(el, key, &init)
    };
    assert!(!held(pipe.element(), "ArrowUp"));
    assert!(held(pipe.element(), "s"));
    assert!(held(&field, "ArrowUp"));
    let plain = web_sys::KeyboardEventInit::new();
    assert!(!reads_editable_with(pipe.element(), "F3", &plain));
    assert!(reads_editable_with(pipe.element(), "F", &plain));
    assert!(reads_editable_with(&field, "F3", &plain));
    field.remove();
    pipe.element().remove();
}
