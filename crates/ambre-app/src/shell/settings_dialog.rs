// ambre-app/src/shell/settings_dialog.rs
// ============================================================================
// The settings dialog, which the Settings entry of the avatar menu opens
// (`CHROME-313`). The avatar menu of the shared chrome mockup holds the name,
// Settings, the theme and Sign out alone. So the interface language sits here
// (`SETTINGS-042`), and so does the side of the context panel
// (`SETTINGS-057`). The devices of a call sit here too, so a person
// chooses them out of a call (the Murmure calls spec, the devices).
// `Ctrl+,` opens the dialog on every page of the shell (`CHROME-314`).
// ============================================================================

use super::super::*;

/// The sides of the context panel, in the order the control shows them.
const PANEL_SIDES: [ambre_chrome::DockSide; 2] =
    [ambre_chrome::DockSide::Left, ambre_chrome::DockSide::Right];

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
) -> impl IntoView {
    let to_logic = StoredValue::new_local(to_logic);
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
                ambre_chrome::commands::tr!("Left", "\u{c0} gauche"),
                icondata::LuPanelLeft,
            ),
            ambre_chrome::ChoiceView::icon(
                ambre_chrome::commands::tr!("Right", "\u{c0} droite"),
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
        let title = ambre_chrome::commands::tr!("Context panel", "Panneau contextuel");
        view! {
            <section class="ambre-settings-panel-side" aria-label=title>
                <h3>{title}</h3>
                <ambre_chrome::SegmentBar
                    label=ambre_chrome::commands::tr!("Side of the context panel", "C\u{f4}t\u{e9} du panneau contextuel")
                    choices=choices
                    selected=shown
                    on_pick=pick
                />
            </section>
        }
        })
    };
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
                {side_control}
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
                    panel_side=None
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
                    panel_side=None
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
        let (to_logic, from_shell) =
            ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
                ambre_bus::conduit::ChannelSlots,
            >::of::<8>());
        let to_logic = crate::outbox::ShellOutbox::new(to_logic);
        let open = RwSignal::new(ambre_chrome::Openness::Open);
        let side = std::rc::Rc::new(std::cell::Cell::new(None));
        let put = side.clone();
        StoredValue::new_local(leptos::mount::mount_to(target, move || {
            let account = RwSignal::new(Some(ambre_client_core::UserSettings::default()));
            let prefs = super::super::panel::panel_prefs(
                ambre_bus::DocType::Prose,
                account,
                to_logic.clone(),
            );
            put.set(Some(prefs.side));
            view! {
                <SettingsDialog
                    open=open
                    theme_sig=RwSignal::new(ambre_canvas::Theme::Light)
                    to_logic=to_logic.clone()
                    panel_side=Some(prefs.side)
                />
            }
        }));
        leptos::task::tick().await;
        (container, side.get().expect("the panel side"), from_shell)
    }

    /// The dialog of a page with a context panel holds the side of the
    /// panel. A pick docks the panel to that side and writes the side to the
    /// account (`SETTINGS-057`).
    #[wasm_bindgen_test]
    async fn the_settings_dialog_sets_the_side_of_the_panel() {
        use wasm_bindgen::JsCast as _;
        let (container, side, from_shell) = mounted_with_a_panel().await;
        // The effects of the panel applied the account: nothing left yet.
        let _ = std::iter::from_fn(|| from_shell.try_recv().ok()).count();
        assert_eq!(side.get_untracked(), ambre_chrome::DockSide::Right);
        let segments = container
            .query_selector_all(".ambre-settings-panel-side .ambre-segments > [role=radio]")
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
        let (to_logic, _from_shell) =
            ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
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
                />
            }
        }));
        leptos::task::tick().await;
        assert!(
            container
                .query_selector(".ambre-settings-panel-side")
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
        let (to_logic, _from_shell) =
            ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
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
}
