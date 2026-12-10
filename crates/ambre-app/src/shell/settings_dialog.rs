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

/// The unit tests of this module.
#[cfg(test)]
#[path = "settings_dialog_tests.rs"]
mod tests;
