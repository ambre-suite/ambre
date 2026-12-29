use super::*;
use wasm_bindgen_test::wasm_bindgen_test;

/// The dialog holds the language list. A pick redraws the labels at once
/// and writes the setting of the account. The page that reloads boots in
/// the language picked (`CHROME-313`, `SETTINGS-042`).
#[wasm_bindgen_test]
async fn the_settings_dialog_picks_the_interface_language() {
    use wasm_bindgen::JsCast as _;
    let page = web_sys::window()
        .and_then(|w| w.document())
        .expect("a page");
    let container = page.create_element("div").expect("a container");
    page.body()
        .expect("a body")
        .append_child(&container)
        .expect("appended");
    let target: web_sys::HtmlElement = container.clone().dyn_into().expect("an element");
    let (to_logic, from_shell) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<8>());
    let to_logic = crate::outbox::ShellOutbox::new(to_logic);
    let open = RwSignal::new(ambre_chrome::Openness::Open);
    StoredValue::new_local(leptos::mount::mount_to(target, move || {
        view! {
            <SettingsDialog
                open=open
                theme_sig=RwSignal::new(ambre_canvas::Theme::Light)
                to_logic=to_logic.clone()
                panel_side=None
                account=RwSignal::new(None)
            />
        }
    }));
    leptos::task::tick().await;
    ambre_chrome::set_language(ambre_chrome::commands::Locale::En);
    let press = |selector: &str| {
        container
            .query_selector(selector)
            .expect("a selector")
            .unwrap_or_else(|| panic!("{selector}"))
            .dyn_ref::<web_sys::HtmlElement>()
            .expect("an element")
            .click();
    };
    press(".ambre-settings-language .ambre-select-trigger");
    leptos::task::tick().await;
    let options = container
        .query_selector_all(".ambre-settings-language .ambre-select-option")
        .expect("a selector");
    assert_eq!(options.length(), 3, "the browser, English and French");
    options
        .item(2)
        .and_then(|o| o.dyn_into::<web_sys::HtmlElement>().ok())
        .expect("the French option")
        .click();
    leptos::task::tick().await;
    assert_eq!(ambre_chrome::language(), ambre_chrome::commands::Locale::Fr);
    let written = std::iter::from_fn(|| from_shell.try_recv().ok()).find_map(|cmd| match cmd {
        LogicCommand::ChangeSetting {
            change: ambre_client_core::SettingChange::InterfaceLanguage(tag),
        } => Some(tag),
        _ => None,
    });
    assert_eq!(written.as_ref().and_then(|t| t.as_str()), Some("fr"));
    assert_eq!(
        crate::platform::boot_hint()
            .and_then(|hint| hint.interface_language.as_str().map(str::to_owned)),
        Some("fr".to_owned()),
        "the page that reloads boots in French"
    );
    crate::platform::forget_boot_hint();
    ambre_chrome::set_language(ambre_chrome::commands::Locale::En);
    container.remove();
}

/// The first choice follows the browser, and names the language it shows.
/// A pick of it stores no tag, and a hint of no tag marks it
/// (`SETTINGS-077`, `SETTINGS-078`, `SETTINGS-079`).
#[wasm_bindgen_test]
async fn the_settings_dialog_offers_the_language_of_the_browser() {
    use wasm_bindgen::JsCast as _;
    let page = web_sys::window()
        .and_then(|w| w.document())
        .expect("a page");
    let container = page.create_element("div").expect("a container");
    page.body()
        .expect("a body")
        .append_child(&container)
        .expect("appended");
    let target: web_sys::HtmlElement = container.clone().dyn_into().expect("an element");
    let (to_logic, from_shell) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<8>());
    let to_logic = crate::outbox::ShellOutbox::new(to_logic);
    // A device whose account chose French.
    crate::platform::keep_boot_hint(&ambre_client_core::BootHint {
        theme: ambre_client_core::ThemeChoice::System,
        interface_language: ambre_chrome::stored_tag(ambre_chrome::commands::Locale::Fr),
    });
    ambre_chrome::set_language(ambre_chrome::commands::Locale::En);
    let open = RwSignal::new(ambre_chrome::Openness::Open);
    StoredValue::new_local(leptos::mount::mount_to(target, move || {
        view! {
            <SettingsDialog
                open=open
                theme_sig=RwSignal::new(ambre_canvas::Theme::Light)
                to_logic=to_logic.clone()
                panel_side=None
                account=RwSignal::new(None)
            />
        }
    }));
    leptos::task::tick().await;
    let trigger = || {
        container
            .query_selector(".ambre-settings-language .ambre-select-trigger")
            .expect("a selector")
            .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
            .expect("the trigger")
    };
    assert!(
        trigger()
            .text_content()
            .unwrap_or_default()
            .contains("Fran\u{e7}ais"),
        "a stored French tag marks French"
    );
    trigger().click();
    leptos::task::tick().await;
    let options = container
        .query_selector_all(".ambre-settings-language .ambre-select-option")
        .expect("a selector");
    assert_eq!(options.length(), 3, "the browser, English and French");
    let browser = options
        .item(0)
        .and_then(|o| o.dyn_into::<web_sys::HtmlElement>().ok())
        .expect("the browser option");
    assert!(
        browser
            .text_content()
            .unwrap_or_default()
            .starts_with("Language of the browser ("),
        "the first choice names the browser and the language it shows"
    );
    browser.click();
    leptos::task::tick().await;
    let written = std::iter::from_fn(|| from_shell.try_recv().ok()).find_map(|cmd| match cmd {
        LogicCommand::ChangeSetting {
            change: ambre_client_core::SettingChange::InterfaceLanguage(tag),
        } => Some(tag),
        _ => None,
    });
    assert_eq!(
        written,
        Some(ambre_client_core::DocumentLocale::NONE),
        "the account stores no tag"
    );
    assert_eq!(
        crate::platform::boot_hint().map(|hint| hint.interface_language),
        Some(ambre_client_core::DocumentLocale::NONE),
        "the page that reloads follows the browser"
    );
    assert_eq!(
        ambre_chrome::language(),
        ambre_chrome::interface_locale(
            &ambre_client_core::DocumentLocale::NONE,
            &crate::platform::browser_language()
        )
    );
    // Opened again, the dialog marks the browser, not the language it shows.
    open.set(ambre_chrome::Openness::Closed);
    leptos::task::tick().await;
    open.set(ambre_chrome::Openness::Open);
    leptos::task::tick().await;
    assert!(
        trigger().text_content().unwrap_or_default().contains("("),
        "a hint of no tag marks the browser"
    );
    crate::platform::forget_boot_hint();
    ambre_chrome::set_language(ambre_chrome::commands::Locale::En);
    container.remove();
}

/// Settings holds the devices of a call, out of a call too. The choice of microphone is
/// the shared list, which its label names (the Murmure calls spec, the devices).
#[wasm_bindgen_test]
async fn the_settings_dialog_holds_the_devices_of_a_call() {
    use wasm_bindgen::JsCast as _;
    let page = web_sys::window()
        .and_then(|w| w.document())
        .expect("a page");
    let container = page.create_element("div").expect("a container");
    page.body()
        .expect("a body")
        .append_child(&container)
        .expect("appended");
    let target: web_sys::HtmlElement = container.clone().dyn_into().expect("an element");
    let (to_logic, _from_shell) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<8>());
    let to_logic = crate::outbox::ShellOutbox::new(to_logic);
    let open = RwSignal::new(ambre_chrome::Openness::Open);
    StoredValue::new_local(leptos::mount::mount_to(target, move || {
        view! {
            <SettingsDialog
                open=open
                theme_sig=RwSignal::new(ambre_canvas::Theme::Light)
                to_logic=to_logic.clone()
                panel_side=None
                account=RwSignal::new(None)
            />
        }
    }));
    leptos::task::tick().await;
    let choice = container
        .query_selector(".ambre-settings-devices .murmure-call-microphone")
        .expect("a selector")
        .expect("the choice of microphone");
    let label = choice.text_content().unwrap_or_default();
    assert!(label.starts_with("Microphone"), "{label}");
    let find = |selector: &str| choice.query_selector(selector).expect("a selector");
    let trigger = find(".ambre-select-trigger").expect("the shared list");
    let name = trigger.get_attribute("aria-label");
    assert_eq!(name.as_deref(), Some("Microphone"));
    let trigger: web_sys::HtmlElement = trigger.unchecked_into();
    let expanded = |t: &web_sys::HtmlElement| t.get_attribute("aria-expanded");
    trigger.click();
    leptos::task::tick().await;
    assert_eq!(expanded(&trigger).as_deref(), Some("true"));
    // A press on a row picks it and closes the list: it never opens it again.
    let row = find("[role=option]").expect("the default microphone at least");
    row.unchecked_into::<web_sys::HtmlElement>().click();
    leptos::task::tick().await;
    assert_eq!(expanded(&trigger).as_deref(), Some("false"));
    container.remove();
}

/// Mount the dialog open, with the panel of a Prose page whose account
/// answered. Returns the container, the side of the panel and the
/// receiver of the commands the page sends.
async fn mounted_with_a_panel() -> (
    web_sys::Element,
    RwSignal<ambre_chrome::DockSide>,
    ambre_bus::conduit::Receiver<LogicCommand>,
) {
    use wasm_bindgen::JsCast as _;
    let page = web_sys::window()
        .and_then(|w| w.document())
        .expect("a page");
    let container = page.create_element("div").expect("a container");
    page.body()
        .expect("a body")
        .append_child(&container)
        .expect("appended");
    let target: web_sys::HtmlElement = container.clone().dyn_into().expect("an element");
    let (to_logic, from_shell) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<8>());
    let to_logic = crate::outbox::ShellOutbox::new(to_logic);
    let open = RwSignal::new(ambre_chrome::Openness::Open);
    let side = std::rc::Rc::new(std::cell::Cell::new(None));
    let put = side.clone();
    StoredValue::new_local(leptos::mount::mount_to(target, move || {
        let account = RwSignal::new(Some(ambre_client_core::UserSettings::default()));
        let prefs =
            super::super::panel::panel_prefs(ambre_bus::DocType::Prose, account, to_logic.clone());
        put.set(Some(prefs.side));
        view! {
            <SettingsDialog
                open=open
                theme_sig=RwSignal::new(ambre_canvas::Theme::Light)
                to_logic=to_logic.clone()
                panel_side=Some(prefs.side)
                account=account
            />
        }
    }));
    leptos::task::tick().await;
    (container, side.get().expect("the panel side"), from_shell)
}

/// The dialog of a page with a context panel holds the side of the
/// panel. A pick docks the panel to that side and writes the side to the
/// account (`SETTINGS-057`, `SETTINGS-041`).
#[wasm_bindgen_test]
async fn the_settings_dialog_sets_the_side_of_the_panel() {
    use wasm_bindgen::JsCast as _;
    let (container, side, from_shell) = mounted_with_a_panel().await;
    // The effects of the panel applied the account: nothing left yet.
    let _ = std::iter::from_fn(|| from_shell.try_recv().ok()).count();
    assert_eq!(side.get_untracked(), ambre_chrome::DockSide::Right);
    let segments = container
        .query_selector_all("[aria-label='Context panel'] .ambre-segments > [role=radio]")
        .expect("a selector");
    assert_eq!(segments.length(), 2, "the left, then the right");
    let left = segments
        .item(0)
        .and_then(|s| s.dyn_into::<web_sys::HtmlElement>().ok())
        .expect("the left segment");
    assert_eq!(left.get_attribute("aria-checked").as_deref(), Some("false"));
    left.click();
    leptos::task::tick().await;
    assert_eq!(side.get_untracked(), ambre_chrome::DockSide::Left);
    assert_eq!(left.get_attribute("aria-checked").as_deref(), Some("true"));
    let written: Vec<_> = std::iter::from_fn(|| from_shell.try_recv().ok())
        .filter_map(|cmd| match cmd {
            LogicCommand::ChangeSetting { change } => Some(change),
            _ => None,
        })
        .collect();
    assert_eq!(
        written,
        vec![ambre_client_core::SettingChange::PanelSide(
            ambre_client_core::PanelSide::Left
        )]
    );
    side.set(ambre_chrome::DockSide::Right);
    leptos::task::tick().await;
    container.remove();
}

/// `SETTINGS-082`: on any page the dialog holds the choice for the typed
/// punctuation, typographic at first. A pick shows at once and writes the
/// account.
#[wasm_bindgen_test]
async fn the_settings_dialog_sets_the_typed_punctuation() {
    use wasm_bindgen::JsCast as _;
    let (container, _side, from_shell) = mounted_with_a_panel().await;
    let _ = std::iter::from_fn(|| from_shell.try_recv().ok()).count();
    let segments = container
        .query_selector_all(
            "[aria-label='Punctuation typed in Prose'] .ambre-segments > [role=radio]",
        )
        .expect("a selector");
    let checked = || {
        (0..segments.length())
            .filter_map(|i| segments.item(i)?.dyn_into::<web_sys::Element>().ok())
            .map(|s| s.get_attribute("aria-checked").unwrap_or_default())
            .collect::<Vec<_>>()
    };
    assert_eq!(checked(), ["true", "false"]);
    segments
        .item(1)
        .and_then(|s| s.dyn_into::<web_sys::HtmlElement>().ok())
        .expect("the second segment")
        .click();
    leptos::task::tick().await;
    assert_eq!(checked(), ["false", "true"]);
    let written: Vec<_> = std::iter::from_fn(|| from_shell.try_recv().ok())
        .filter_map(|cmd| match cmd {
            LogicCommand::ChangeSetting { change } => Some(change),
            _ => None,
        })
        .collect();
    assert_eq!(
        written,
        vec![ambre_client_core::SettingChange::ProsePunctuation(
            TypedPunctuation::AsTyped
        )]
    );
    container.remove();
}

/// A page with no context panel shows no side control.
#[wasm_bindgen_test]
async fn a_page_with_no_panel_shows_no_side_control() {
    use wasm_bindgen::JsCast as _;
    let page = web_sys::window()
        .and_then(|w| w.document())
        .expect("a page");
    let container = page.create_element("div").expect("a container");
    page.body()
        .expect("a body")
        .append_child(&container)
        .expect("appended");
    let target: web_sys::HtmlElement = container.clone().dyn_into().expect("an element");
    let (to_logic, _from_shell) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<8>());
    let to_logic = crate::outbox::ShellOutbox::new(to_logic);
    StoredValue::new_local(leptos::mount::mount_to(target, move || {
        view! {
            <SettingsDialog
                open=RwSignal::new(ambre_chrome::Openness::Open)
                theme_sig=RwSignal::new(ambre_canvas::Theme::Light)
                to_logic=to_logic.clone()
                panel_side=None
                account=RwSignal::new(None)
            />
        }
    }));
    leptos::task::tick().await;
    assert!(
        container
            .query_selector("[aria-label='Context panel']")
            .expect("a selector")
            .is_none()
    );
    container.remove();
}

/// `Ctrl+,` opens the closed dialog, from the body and from a text field
/// (`CHROME-314`).
#[wasm_bindgen_test]
async fn the_settings_chord_opens_the_dialog() {
    use wasm_bindgen::JsCast as _;
    let page = web_sys::window()
        .and_then(|w| w.document())
        .expect("a page");
    let container = page.create_element("div").expect("a container");
    page.body()
        .expect("a body")
        .append_child(&container)
        .expect("appended");
    let field = page.create_element("input").expect("a field");
    container.append_child(&field).expect("appended");
    let target: web_sys::HtmlElement = container.clone().dyn_into().expect("an element");
    let (to_logic, _from_shell) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<8>());
    let to_logic = crate::outbox::ShellOutbox::new(to_logic);
    let open = RwSignal::new(ambre_chrome::Openness::Closed);
    StoredValue::new_local(leptos::mount::mount_to(target, move || {
        view! {
            <SettingsDialog
                open=open
                theme_sig=RwSignal::new(ambre_canvas::Theme::Light)
                to_logic=to_logic.clone()
                panel_side=None
                account=RwSignal::new(None)
            />
        }
    }));
    leptos::task::tick().await;
    let chord = |on: &web_sys::EventTarget, key: &str, code: &str| {
        let init = web_sys::KeyboardEventInit::new();
        init.set_key(key);
        init.set_code(code);
        init.set_ctrl_key(true);
        init.set_bubbles(true);
        init.set_cancelable(true);
        let ev = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init)
            .expect("a key event");
        on.dispatch_event(&ev).expect("dispatched");
        ev.default_prevented()
    };
    let body: web_sys::EventTarget = page.body().expect("a body").into();
    // The default of another chord is not read: listeners other tests
    // leave on the document may take it.
    chord(&body, "j", "KeyJ");
    assert_eq!(
        open.get_untracked(),
        ambre_chrome::Openness::Closed,
        "another chord leaves the dialog closed"
    );
    assert!(chord(&body, ",", "Comma"), "the chord is the page's");
    assert_eq!(open.get_untracked(), ambre_chrome::Openness::Open);
    open.set(ambre_chrome::Openness::Closed);
    let field: web_sys::EventTarget = field.into();
    assert!(chord(&field, ",", "Comma"));
    assert_eq!(open.get_untracked(), ambre_chrome::Openness::Open);
    container.remove();
}

/// `SETTINGS-073`: the dialog lists the words of the personal dictionary in
/// alphabetical order, the case aside, each with its remove button. A remove takes the word
/// off the list at once and asks the Logic thread to write the removal.
#[wasm_bindgen_test]
async fn the_settings_dialog_lists_the_personal_dictionary_and_removes_a_word() {
    use ambre_client_core::{PersonalDictionary, SpellWord, UserSettings};
    use ambre_core::Validated;
    use wasm_bindgen::JsCast as _;
    let page = web_sys::window()
        .and_then(|w| w.document())
        .expect("a page");
    let container = page.create_element("div").expect("a container");
    page.body()
        .expect("a body")
        .append_child(&container)
        .expect("appended");
    let target: web_sys::HtmlElement = container.clone().dyn_into().expect("an element");
    let (to_logic, from_shell) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<8>());
    let to_logic = crate::outbox::ShellOutbox::new(to_logic);
    let spell = |word: &str| Validated::<SpellWord>::parse(word).expect("a word");
    let dictionary: PersonalDictionary = [spell("zorglub"), spell("Blurp"), spell("ambre")]
        .into_iter()
        .collect();
    let account = RwSignal::new(Some(UserSettings {
        dictionary,
        ..UserSettings::default()
    }));
    let open = RwSignal::new(ambre_chrome::Openness::Open);
    StoredValue::new_local(leptos::mount::mount_to(target, move || {
        view! {
            <SettingsDialog
                open=open
                theme_sig=RwSignal::new(ambre_canvas::Theme::Light)
                to_logic=to_logic.clone()
                panel_side=None
                account=account
            />
        }
    }));
    leptos::task::tick().await;
    let listed = || {
        let words = container
            .query_selector_all(".ambre-settings-dictionary-text")
            .expect("a selector");
        (0..words.length())
            .filter_map(|at| words.item(at).and_then(|w| w.text_content()))
            .collect::<Vec<_>>()
    };
    assert_eq!(listed(), ["ambre", "Blurp", "zorglub"]);
    let remove = container
        .query_selector_all(".ambre-settings-dictionary-remove")
        .expect("a selector")
        .item(1)
        .and_then(|b| b.dyn_into::<web_sys::HtmlElement>().ok())
        .expect("the remove button of Blurp");
    assert_eq!(
        remove.get_attribute("aria-label").as_deref(),
        Some("Remove Blurp")
    );
    remove.click();
    leptos::task::tick().await;
    assert_eq!(listed(), ["ambre", "zorglub"]);
    let written = std::iter::from_fn(|| from_shell.try_recv().ok()).find_map(|cmd| match cmd {
        LogicCommand::ChangeSetting {
            change: ambre_client_core::SettingChange::DictionaryRemove(word),
        } => Some(word),
        _ => None,
    });
    assert_eq!(written, Some(spell("Blurp")));

    account.set(Some(UserSettings::default()));
    leptos::task::tick().await;
    assert!(
        container
            .query_selector(".ambre-settings-dictionary-empty")
            .expect("a selector")
            .is_some(),
        "an empty dictionary says where words come from"
    );
    container.remove();
}
