// ambre-app/src/shell/settings_dialog.rs
// ============================================================================
// The settings dialog, which the Settings entry of the avatar menu opens
// (`CHROME-313`). The avatar menu of the shared chrome mockup holds the name,
// Settings, the theme and Sign out alone. So the interface language sits here
// (`SETTINGS-042`), and so does the side of the context panel
// (`SETTINGS-057`). The form of the punctuation typed in Prose follows
// (`SETTINGS-082`). The devices of a call sit here too, so a person
// chooses them out of a call (the Murmure calls spec, the devices).
//
// The personal dictionary follows: the words a person added from the
// spelling menu, each with its remove button (`SETTINGS-073`). The
// signed-in devices come next (`CHROME-673`), and the deletion of the
// account closes it (`CHROME-675`).
// `Ctrl+,` opens the dialog on every page of the shell (`CHROME-314`).
// ============================================================================

use super::super::*;
use ambre_client_core::TypedPunctuation;

/// The sides of the context panel, in the order the control shows them.
const PANEL_SIDES: [ambre_chrome::DockSide; 2] =
    [ambre_chrome::DockSide::Left, ambre_chrome::DockSide::Right];

/// The choices for the typed punctuation, in the order the control shows them.
const PUNCTUATIONS: [TypedPunctuation; 2] =
    [TypedPunctuation::Typographic, TypedPunctuation::AsTyped];

/// A titled section of the dialog that holds one segmented control.
fn segment_section(
    title: &'static str,
    label: &'static str,
    choices: Vec<ambre_chrome::ChoiceView>,
    selected: Signal<Option<ambre_core::index::Pos<ambre_chrome::ChoiceRow>>>,
    on_pick: Callback<ambre_core::index::Pos<ambre_chrome::ChoiceRow>>,
) -> AnyView {
    view! {
        <section class="ambre-settings-choice" aria-label=title>
            <h3>{title}</h3>
            <ambre_chrome::SegmentBar label=label choices=choices selected=selected on_pick=on_pick />
        </section>
    }
    .into_any()
}

/// The settings of the person, in a dialog. A pick of the language redraws
/// every label at once, then follows the account (`SETTINGS-024`).
///
/// `panel_side` is the side of the context panel of the page, `None` on a
/// page that lays out no panel. A pick sets it, and the panel keeps it on the
/// device and writes it to the account (`SETTINGS-041`, `SETTINGS-057`).
#[component]
pub(crate) fn SettingsDialog(
    open: RwSignal<ambre_chrome::Openness>,
    theme_sig: RwSignal<ambre_canvas::Theme>,
    to_logic: crate::outbox::ShellOutbox,
    panel_side: Option<RwSignal<ambre_chrome::DockSide>>,
    account: RwSignal<Option<ambre_client_core::UserSettings>>,
) -> impl IntoView {
    let to_logic = StoredValue::new_local(to_logic);
    let ending = super::devices_section::DeviceQuestion::new();
    // The chord of the Settings entry opens the dialog from anywhere on the
    // page, a text field included (`CHROME-314`).
    let keys = window_event_listener(leptos::ev::keydown, move |ev| {
        if ambre_chrome::keybinding_from_event(&ev) == Some(super::header::SETTINGS_CHORD) {
            ev.prevent_default();
            // A dialog that has left the page holds a disposed signal.
            open.try_set(ambre_chrome::Openness::Open);
        }
    });
    on_cleanup(move || keys.remove());
    // A closure, since the body of a dialog draws again on each opening.
    let side_control = move || {
        panel_side.map(|side| {
            let choices = vec![
                ambre_chrome::ChoiceView::icon(
                    ambre_chrome::commands::tr!(ctxt = "side", "Left"),
                    icondata::LuPanelLeft,
                ),
                ambre_chrome::ChoiceView::icon(
                    ambre_chrome::commands::tr!(ctxt = "side", "Right"),
                    icondata::LuPanelRight,
                ),
            ];
            let shown = Signal::derive(move || {
                let now = side.get();
                PANEL_SIDES
                    .iter()
                    .position(|s| *s == now)
                    .map(ambre_core::index::Pos::<ambre_chrome::ChoiceRow>::from_usize)
            });
            let pick = Callback::new(move |p: ambre_core::index::Pos<ambre_chrome::ChoiceRow>| {
                if let Some(picked) = p.to_index().and_then(|index| PANEL_SIDES.get(index)) {
                    side.set(*picked);
                }
            });
            segment_section(
                ambre_chrome::commands::tr!("Context panel"),
                ambre_chrome::commands::tr!("Side of the context panel"),
                choices,
                shown,
                pick,
            )
        })
    };
    // The account holds the choice, and the Logic thread hands it to each open
    // document. The pick shows at once, and its answer confirms it.
    let punctuation_shown = Signal::derive(move || {
        let now = account.with(|settings| {
            settings
                .as_ref()
                .map_or_else(TypedPunctuation::default, |s| s.prose_punctuation)
        });
        PUNCTUATIONS
            .iter()
            .position(|p| *p == now)
            .map(ambre_core::index::Pos::<ambre_chrome::ChoiceRow>::from_usize)
    });
    let pick_punctuation =
        Callback::new(move |p: ambre_core::index::Pos<ambre_chrome::ChoiceRow>| {
            let Some(picked) = p
                .to_index()
                .and_then(|index| PUNCTUATIONS.get(index).copied())
            else {
                return;
            };
            account.update(|settings| {
                if let Some(settings) = settings {
                    settings.prose_punctuation = picked;
                }
            });
            to_logic.with_value(|outbox| {
                outbox.send(LogicCommand::ChangeSetting {
                    change: ambre_client_core::SettingChange::ProsePunctuation(picked),
                });
            });
        });
    let punctuation_control = move || {
        let title = ambre_chrome::commands::tr!("Punctuation typed in Prose");
        let choices = vec![
            ambre_chrome::ChoiceView::text(ambre_chrome::commands::tr!("Typographic")),
            ambre_chrome::ChoiceView::text(ambre_chrome::commands::tr!("As typed")),
        ];
        segment_section(title, title, choices, punctuation_shown, pick_punctuation)
    };
    // The choice the picker marks: the stored tag, which the boot hint
    // mirrors, read again at each opening. A tag of none marks the browser,
    // never the language it resolves to (`SETTINGS-079`).
    let stored_choice = move || {
        ambre_chrome::LanguageChoice::of_stored(
            &crate::platform::boot_hint().map_or(ambre_client_core::DocumentLocale::NONE, |hint| {
                hint.interface_language
            }),
        )
    };
    let choice = RwSignal::new(stored_choice());
    Effect::new(move |_| {
        if open.get() == ambre_chrome::Openness::Open {
            choice.set(stored_choice());
        }
    });
    let languages = move || -> Vec<ambre_chrome::ChoiceView> {
        let browser = crate::platform::browser_language();
        ambre_chrome::LanguageChoice::ALL
            .into_iter()
            .map(|choice| ambre_chrome::ChoiceView::text(choice.label(&browser)))
            .collect()
    };
    let language_shown = Signal::derive(move || {
        let chosen = choice.get();
        ambre_chrome::LanguageChoice::ALL
            .iter()
            .position(|c| *c == chosen)
            .map(ambre_core::index::Pos::<ambre_chrome::ChoiceRow>::from_usize)
    });
    let pick_language = Callback::new(move |p: ambre_core::index::Pos<ambre_chrome::ChoiceRow>| {
        let Some(picked) = p
            .to_index()
            .and_then(|index| ambre_chrome::LanguageChoice::ALL.get(index).copied())
        else {
            return;
        };
        choice.set(picked);
        ambre_chrome::set_language(picked.shown(&crate::platform::browser_language()));
        // The page that reloads boots in the language picked, and a pick of
        // the browser stores a tag of none (`SETTINGS-033`, `SETTINGS-048`,
        // `SETTINGS-078`).
        let hint = ambre_client_core::BootHint {
            theme: crate::platform::boot_hint().map_or_else(
                || crate::settings_view::chosen(theme_sig.get_untracked()),
                |hint| hint.theme,
            ),
            interface_language: picked.stored(),
        };
        crate::platform::keep_boot_hint(&hint);
        to_logic.with_value(|outbox| {
            outbox.send(LogicCommand::ChangeSetting {
                change: ambre_client_core::SettingChange::InterfaceLanguage(picked.stored()),
            });
        });
    });
    // The words of the personal dictionary in alphabetical order, the case
    // aside, so a person finds a word where they look for it.
    let words = move || {
        let mut words = account.with(|settings| {
            settings
                .as_ref()
                .map(|settings| settings.dictionary.iter().cloned().collect::<Vec<_>>())
                .unwrap_or_default()
        });
        words.sort_by_cached_key(|word| word.as_str().to_lowercase());
        words
    };
    // A remove leaves the list at once; the Logic thread writes it into the
    // sealed settings and its answer confirms the list (`SETTINGS-073`).
    let remove = move |word: ambre_core::Validated<ambre_client_core::SpellWord>| {
        account.update(|settings| {
            if let Some(settings) = settings {
                settings.dictionary.remove(&word);
            }
        });
        to_logic.with_value(|outbox| {
            outbox.send(LogicCommand::ChangeSetting {
                change: ambre_client_core::SettingChange::DictionaryRemove(word),
            });
        });
    };
    let dictionary_title = ambre_chrome::commands::tr!("Personal dictionary");
    let dictionary = move || {
        let listed = words();
        if listed.is_empty() {
            return view! {
                <p class="ambre-settings-dictionary-empty">
                    {ambre_chrome::commands::tr!(
                        "Add a word from the spelling menu of a document."
                    )}
                </p>
            }
            .into_any();
        }
        view! {
            <ul class="ambre-settings-dictionary-list">
                {listed
                    .into_iter()
                    .map(|word| {
                        let shown = word.as_str().to_owned();
                        let label = Signal::stored(ambre_chrome::commands::trf!(
                            "Remove {shown}", shown = shown));
                        view! {
                            <li class="ambre-settings-dictionary-word">
                                <span class="ambre-settings-dictionary-text">{shown.clone()}</span>
                                <ambre_chrome::IconButton
                                    icon=icondata::LuX
                                    label=label
                                    look=ambre_chrome::IconLook::Ghost
                                    size=ambre_chrome::ControlSize::Small
                                    class="ambre-settings-dictionary-remove"
                                    on_press=Callback::new(move |()| remove(word.clone()))
                                />
                            </li>
                        }
                    })
                    .collect_view()}
            </ul>
        }
        .into_any()
    };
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
                <h2>{ambre_chrome::commands::tr!("Settings")}</h2>
                <div class="ambre-settings-language">
                    <ambre_chrome::Select
                        label=ambre_chrome::commands::tr!("Language")
                        choices=languages()
                        selected=language_shown
                        on_pick=pick_language
                    />
                </div>
                {side_control}
                {punctuation_control}
                <section
                    class="ambre-settings-devices"
                    aria-label=ambre_chrome::commands::tr!("Call devices")
                >
                    <h3>{ambre_chrome::commands::tr!("Call devices")}</h3>
                    <super::call_bar::DeviceChoices />
                </section>
                <section class="ambre-settings-dictionary" aria-label=dictionary_title>
                    <h3>{dictionary_title}</h3>
                    {dictionary}
                </section>
                <super::devices_section::DevicesSection open=open to_logic=to_logic asked=ending />
                <super::deletion_dialog::AccountSection open=open to_logic=to_logic />
                <div class="ambre-dialog-actions">
                    <button on:click=move |_| open.set(ambre_chrome::Openness::Closed)>{ambre_chrome::commands::tr!("Close")}</button>
                </div>
            </div>
        </Dialog>
        <super::devices_section::EndConfirm asked=ending to_logic=to_logic />
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "settings_dialog_tests.rs"]
mod tests;
