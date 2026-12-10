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
    assert_eq!(options.length(), 2, "English and French");
    options
        .item(1)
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

/// Settings holds the devices of a call, out of a call too. The choice of microphone is a
/// select its label names (the Murmure calls spec, the devices).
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
            />
        }
    }));
    leptos::task::tick().await;
    let select = container
        .query_selector(".ambre-settings-devices select.murmure-call-microphone")
        .expect("a selector")
        .expect("the choice of microphone");
    let label = select
        .closest("label")
        .expect("a selector")
        .and_then(|l| l.text_content())
        .unwrap_or_default();
    assert!(label.starts_with("Microphone"), "{label}");
    assert!(
        select
            .dyn_ref::<web_sys::HtmlSelectElement>()
            .expect("a select")
            .length()
            >= 1,
        "the default microphone at least"
    );
    container.remove();
}
