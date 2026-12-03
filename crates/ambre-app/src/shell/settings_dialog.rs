// ambre-app/src/shell/settings_dialog.rs
// ============================================================================
// The settings dialog, which the Settings entry of the avatar menu opens
// (`CHROME-313`). The avatar menu of the shared chrome mockup holds the name,
// Settings, the theme and Sign out alone. So the interface language sits here
// (`SETTINGS-042`). The devices of a call sit here too, so a person
// chooses them out of a call (the Murmure calls spec, the devices).
// ============================================================================

use super::super::*;

/// The settings of the person, in a dialog. A pick of the language redraws
/// every label at once, then follows the account (`SETTINGS-024`).
#[component]
pub(crate) fn SettingsDialog(
    open: RwSignal<ambre_chrome::Openness>,
    theme_sig: RwSignal<ambre_canvas::Theme>,
    to_logic: crate::outbox::ShellOutbox,
) -> impl IntoView {
    let to_logic = StoredValue::new_local(to_logic);
    let languages: Vec<ambre_chrome::ChoiceView> = ambre_chrome::commands::Locale::ALL
        .into_iter()
        .map(|locale| ambre_chrome::ChoiceView::text(ambre_chrome::endonym(locale).into_string()))
        .collect();
    let language_shown = Signal::derive(|| {
        let shown = ambre_chrome::language();
        ambre_chrome::commands::Locale::ALL
            .iter()
            .position(|locale| *locale == shown)
            .map(ambre_core::index::Pos::<ambre_chrome::ChoiceRow>::from_usize)
    });
    let pick_language = Callback::new(move |p: ambre_core::index::Pos<ambre_chrome::ChoiceRow>| {
        let Some(locale) = p
            .to_index()
            .and_then(|index| ambre_chrome::commands::Locale::ALL.get(index).copied())
        else {
            return;
        };
        ambre_chrome::set_language(locale);
        // The page that reloads boots in the language picked
        // (`SETTINGS-033`, `SETTINGS-048`).
        let hint = ambre_client_core::BootHint {
            theme: crate::platform::boot_hint().map_or_else(
                || crate::settings_view::chosen(theme_sig.get_untracked()),
                |hint| hint.theme,
            ),
            interface_language: ambre_chrome::stored_tag(locale),
        };
        crate::platform::keep_boot_hint(&hint);
        to_logic.with_value(|outbox| {
            outbox.send(LogicCommand::ChangeSetting {
                change: ambre_client_core::SettingChange::InterfaceLanguage(
                    ambre_chrome::stored_tag(locale),
                ),
            });
        });
    });
    // The names of the devices show once the browser lists them. So each opening reads the list
    // again, as the chevrons of a call do.
    Effect::new(move |_| {
        if open.get() == ambre_chrome::Openness::Open {
            leptos::task::spawn_local(async {
                crate::call_devices::refresh().await;
            });
        }
    });
    view! {
        <Dialog open=open class={StaticKey::<ambre_core::CssClasses>::new("ambre-settings")}>
            <div class="ambre-settings-panel">
                <h2>{ambre_chrome::commands::tr!("Settings", "Param\u{e8}tres")}</h2>
                <div class="ambre-settings-language">
                    <ambre_chrome::Select
                        label=ambre_chrome::commands::tr!("Language", "Langue")
                        choices=languages.clone()
                        selected=language_shown
                        on_pick=pick_language
                    />
                </div>
                <section
                    class="ambre-settings-devices"
                    aria-label=ambre_chrome::commands::tr!("Call devices", "P\u{e9}riph\u{e9}riques de l'appel")
                >
                    <h3>{ambre_chrome::commands::tr!("Call devices", "P\u{e9}riph\u{e9}riques de l'appel")}</h3>
                    <super::call_bar::DeviceChoices />
                </section>
                <div class="ambre-dialog-actions">
                    <button on:click=move |_| open.set(ambre_chrome::Openness::Closed)>{ambre_chrome::commands::tr!("Close", "Fermer")}</button>
                </div>
            </div>
        </Dialog>
    }
}

#[cfg(test)]
mod tests {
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
        let (to_logic, from_shell) =
            ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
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
        let (to_logic, _from_shell) =
            ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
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
}
