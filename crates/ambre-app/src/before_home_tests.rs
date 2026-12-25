use super::*;
use leptos::mount::mount_to;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

fn document() -> web_sys::Document {
    web_sys::window().unwrap().document().unwrap()
}

pub(crate) fn mount_in_container<F, N>(f: F) -> web_sys::Element
where
    F: FnOnce() -> N + 'static,
    N: IntoView + 'static,
{
    let container = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&container).unwrap();
    let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
    // The mount lives as long as the owner of the test, and leaves with the
    // signals it reads.
    StoredValue::new_local(mount_to(target, f));
    container
}

fn click(el: &web_sys::Element) {
    el.dyn_ref::<web_sys::HtmlElement>().unwrap().click();
}

pub(crate) async fn tick() {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        web_sys::window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 0)
            .unwrap();
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

fn outbox() -> (ShellOutbox, ambre_bus::conduit::Receiver<LogicCommand>) {
    let (tx, rx) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<8>());
    (ShellOutbox::new(tx), rx)
}

fn text(container: &web_sys::Element) -> String {
    container.text_content().unwrap_or_default()
}

fn has(container: &web_sys::Element, selector: &str) -> bool {
    container.query_selector(selector).unwrap().is_some()
}

/// A key pressed on `target`, with the state of Caps Lock.
pub(crate) fn key(target: &web_sys::Element, kind: &str, key: &str, caps: bool) {
    let init = web_sys::KeyboardEventInit::new();
    init.set_key(key);
    init.set_bubbles(true);
    init.set_cancelable(true);
    init.set_modifier_caps_lock(caps);
    let ev = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict(kind, &init).unwrap();
    target.dispatch_event(&ev).unwrap();
}

/// Counts each read of the text of `field`, by a getter on the element
/// itself. A write goes through, and counts nothing.
pub(crate) fn spy_reads(field: &web_sys::Element) {
    let install = js_sys::Function::new_with_args(
        "el",
        "let p = Object.getPrototypeOf(el), d;\n\
         while (p && !(d = Object.getOwnPropertyDescriptor(p, 'value'))) p = Object.getPrototypeOf(p);\n\
         el.__reads = 0;\n\
         Object.defineProperty(el, 'value', { configurable: true,\n\
           get() { this.__reads++; return d.get.call(this); },\n\
           set(v) { d.set.call(this, v); } });",
    );
    install.call1(&wasm_bindgen::JsValue::NULL, field).unwrap();
}

/// The reads `spy_reads` counted on `field`.
pub(crate) fn reads(field: &web_sys::Element) -> f64 {
    js_sys::Reflect::get(field, &"__reads".into())
        .unwrap()
        .as_f64()
        .unwrap()
}

/// The provider control asks for the provider's address, and goes nowhere
/// on its own: the page stays put until the address arrives (`CHROME-095`).
#[wasm_bindgen_test]
async fn the_provider_control_asks_for_the_address() {
    let owner = Owner::new();
    owner.set();
    let (tx, rx) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<8>());
    let dev_mode = RwSignal::new(Some(SignInMode::Oidc));
    let before = web_sys::window().unwrap().location().href().unwrap();

    let container = mount_in_container(move || {
        sign_in_panel(
            dev_mode,
            RwSignal::new(None),
            crate::account::KeysSignals::new(),
            RwSignal::new(Arrival::SignedOut),
            crate::outbox::ShellOutbox::new(tx),
        )
    });
    let button = container
        .query_selector(".ambre-signin-btn")
        .unwrap()
        .unwrap();
    click(&button);
    tick().await;

    let sent: Vec<LogicCommand> = rx.try_iter().collect();
    assert_eq!(sent.len(), 1);
    assert!(matches!(
        &sent[0],
        LogicCommand::Rest { cmd: RestCommand::ProviderSignIn { provider }, .. }
            if *provider == ambre_core::OidcProvider::Google
    ));
    assert_eq!(
        web_sys::window().unwrap().location().href().unwrap(),
        before
    );
    container.remove();
}

/// The sign-in panel shows neither route until the server has answered
/// which one applies (`CHROME-045`).
#[wasm_bindgen_test]
async fn the_sign_in_waits_for_the_answer() {
    let owner = Owner::new();
    owner.set();
    let (tx, _rx) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<8>());
    let dev_mode = RwSignal::new(None);
    let container = mount_in_container(move || {
        sign_in_panel(
            dev_mode,
            RwSignal::new(None),
            crate::account::KeysSignals::new(),
            RwSignal::new(Arrival::SignedOut),
            crate::outbox::ShellOutbox::new(tx),
        )
    });
    let routes = |c: &web_sys::Element| {
        (
            c.query_selector(".ambre-signin-input").unwrap().is_some(),
            c.query_selector(".ambre-signin-btn").unwrap().is_some(),
        )
    };
    assert_eq!(
        routes(&container),
        (false, false),
        "no route before the answer"
    );
    assert!(
        container
            .query_selector(".ambre-signin-loading")
            .unwrap()
            .is_some()
    );

    dev_mode.set(Some(SignInMode::Dev));
    tick().await;
    // A build without the development sign-in shows no name field,
    // whatever the relay answers (`ZK-045`).
    let dev = cfg!(feature = "dev-login");
    assert_eq!(
        routes(&container),
        (dev, dev),
        "the dev route once answered"
    );
    container.remove();
}

/// A recovery re-seals the seed of a session, so the dev panel links to
/// it only while a session holds. Signed out, the form fails as not
/// signed in, so the panel offers no recovery (`CHROME-135`). In a
/// session the panel keeps the link alone, with no sign-in field.
#[wasm_bindgen_test]
async fn the_recovery_link_shows_only_in_a_session() {
    let owner = Owner::new();
    owner.set();
    let (tx, _rx) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<8>());
    let username = RwSignal::new(None);
    let container = mount_in_container(move || {
        sign_in_panel(
            RwSignal::new(Some(SignInMode::Dev)),
            username,
            crate::account::KeysSignals::new(),
            RwSignal::new(Arrival::SignedOut),
            crate::outbox::ShellOutbox::new(tx),
        )
    });
    let link = |c: &web_sys::Element| c.query_selector(".ambre-signin-recover").unwrap().is_some();
    // The name field exists only in a build with the development
    // sign-in (`ZK-045`).
    assert_eq!(
        container
            .query_selector(".ambre-signin-input")
            .unwrap()
            .is_some(),
        cfg!(feature = "dev-login"),
        "the sign-in field follows the development sign-in signed out"
    );
    assert!(
        container
            .query_selector(".ambre-signin-setup")
            .unwrap()
            .is_none(),
        "a link to an anonymous account setup"
    );
    assert!(!link(&container), "a recovery link signed out");

    username.set(Some(
        ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada".to_owned()).unwrap(),
    ));
    tick().await;
    assert!(link(&container), "no recovery link in a session");
    assert!(
        container
            .query_selector(".ambre-signin-input")
            .unwrap()
            .is_none(),
        "the sign-in field shows in a session"
    );
    container.remove();
}

/// `CHROME-546`, `CHROME-547`: the provider panel says that a first
/// sign-in creates the account, and what the relay reads, under the mark.
#[wasm_bindgen_test]
async fn the_provider_panel_says_a_first_sign_in_creates_the_account() {
    let owner = Owner::new();
    owner.set();
    let (to_logic, _rx) = outbox();
    let container = mount_in_container(move || {
        sign_in_panel(
            RwSignal::new(Some(SignInMode::Oidc)),
            RwSignal::new(None),
            crate::account::KeysSignals::new(),
            RwSignal::new(Arrival::SignedOut),
            to_logic,
        )
    });
    tick().await;
    assert!(has(&container, ".ambre-brand .ambre-mark"));
    let creates = container
        .query_selector(".ambre-signin-creates")
        .unwrap()
        .expect("no line on the account creation")
        .text_content()
        .unwrap_or_default();
    assert!(
        creates.contains("first sign-in creates your account"),
        "{creates}"
    );
    let guarantee = container
        .query_selector(".ambre-zk")
        .unwrap()
        .expect("no line on what the relay reads")
        .text_content()
        .unwrap_or_default();
    assert!(guarantee.contains("can read none of them"), "{guarantee}");
    assert!(
        guarantee.contains("never receives your passphrase"),
        "{guarantee}"
    );
    assert!(!has(&container, ".ambre-dev-band"));
    container.remove();
}

/// `CHROME-548`: the development panel carries the band that says a name
/// alone signs in, with no secret.
#[wasm_bindgen_test]
async fn the_development_panel_says_a_name_alone_signs_in() {
    let owner = Owner::new();
    owner.set();
    let (to_logic, _rx) = outbox();
    let container = mount_in_container(move || {
        sign_in_panel(
            RwSignal::new(Some(SignInMode::Dev)),
            RwSignal::new(None),
            crate::account::KeysSignals::new(),
            RwSignal::new(Arrival::SignedOut),
            to_logic,
        )
    });
    tick().await;
    let band = container
        .query_selector(".ambre-dev-band")
        .unwrap()
        .expect("the development panel carries no band")
        .text_content()
        .unwrap_or_default();
    assert!(
        band.contains("A name alone signs in, with no secret"),
        "{band}"
    );
    container.remove();
}

/// `CHROME-563`: with a kept session still renewing, the panel shows the
/// placeholder and neither route. The answer of the resume shows the
/// panel.
#[wasm_bindgen_test]
async fn a_kept_session_shows_the_placeholder_until_the_renewal_answers() {
    let owner = Owner::new();
    owner.set();
    let (to_logic, _rx) = outbox();
    let arrival = RwSignal::new(Arrival::Waiting);
    let container = mount_in_container(move || {
        sign_in_panel(
            RwSignal::new(Some(SignInMode::Oidc)),
            RwSignal::new(None),
            crate::account::KeysSignals::new(),
            arrival,
            to_logic,
        )
    });
    tick().await;
    assert!(has(&container, ".ambre-signin-loading"));
    assert!(
        !has(&container, ".ambre-signin-btn"),
        "a provider control while renewing"
    );
    arrival.set(Arrival::SignedOut);
    tick().await;
    assert!(has(&container, ".ambre-signin-btn"));
    assert!(!has(&container, ".ambre-signin-loading"));
    container.remove();
}

/// `CHROME-560`, `CHROME-561`: a dropped return and an ended session each
/// say so on the panel, over the provider control; a plain sign-out says
/// nothing.
#[wasm_bindgen_test]
async fn the_panel_says_why_a_sign_in_did_not_finish_or_ended() {
    let owner = Owner::new();
    owner.set();
    let (to_logic, _rx) = outbox();
    let arrival = RwSignal::new(Arrival::Unfinished);
    let container = mount_in_container(move || {
        sign_in_panel(
            RwSignal::new(Some(SignInMode::Oidc)),
            RwSignal::new(None),
            crate::account::KeysSignals::new(),
            arrival,
            to_logic,
        )
    });
    tick().await;
    let alert = container
        .query_selector(".ambre-signin-unfinished[role=alert]")
        .unwrap()
        .expect("a dropped return says nothing");
    assert!(
        alert
            .text_content()
            .unwrap_or_default()
            .contains("The sign-in did not finish.")
    );
    assert!(has(&container, ".ambre-signin-btn"));

    arrival.set(Arrival::Ended);
    tick().await;
    assert!(!has(&container, ".ambre-signin-unfinished"));
    let ended = container
        .query_selector(".ambre-signin-ended")
        .unwrap()
        .expect("an ended session says nothing");
    assert!(
        ended
            .text_content()
            .unwrap_or_default()
            .contains("Your session on this device ended.")
    );

    arrival.set(Arrival::EndedElsewhere);
    tick().await;
    let elsewhere = container
        .query_selector(".ambre-signin-ended")
        .unwrap()
        .and_then(|notice| notice.text_content())
        .unwrap_or_default();
    assert!(
        elsewhere.contains("ended from another of your devices"),
        "{elsewhere}"
    );
    assert!(elsewhere.contains("stay sealed on this device"));

    // `CHROME-661`.
    arrival.set(Arrival::AccountDeleted);
    tick().await;
    let deleted = container
        .query_selector(".ambre-signin-ended")
        .unwrap()
        .and_then(|notice| notice.text_content())
        .unwrap_or_default();
    assert!(deleted.contains("Your account is deleted."), "{deleted}");

    arrival.set(Arrival::SignedOut);
    tick().await;
    assert!(!has(&container, ".ambre-notice"));
    container.remove();
}

/// `CHROME-562`: a relay out of reach at boot says so, shows no provider
/// control, and Try now asks for the kept session again.
#[wasm_bindgen_test]
async fn an_unreachable_relay_offers_try_now_and_no_provider_control() {
    let owner = Owner::new();
    owner.set();
    let (to_logic, rx) = outbox();
    let arrival = RwSignal::new(Arrival::Unreachable);
    let container = mount_in_container(move || {
        sign_in_panel(
            RwSignal::new(Some(SignInMode::Oidc)),
            RwSignal::new(None),
            crate::account::KeysSignals::new(),
            arrival,
            to_logic,
        )
    });
    tick().await;
    assert!(text(&container).contains("Cannot reach the server"));
    assert!(text(&container).contains("tries again"));
    assert!(
        !has(&container, ".ambre-signin-btn"),
        "a provider control offline"
    );
    click(&container.query_selector(".ambre-try-now").unwrap().unwrap());
    tick().await;
    let sent: Vec<LogicCommand> = rx.try_iter().collect();
    assert!(matches!(
        sent.as_slice(),
        [LogicCommand::Rest {
            cmd: RestCommand::ResumeSession,
            ..
        }]
    ));
    assert_eq!(arrival.get_untracked(), Arrival::Waiting);
    container.remove();
}

/// `CHROME-570`: the foot of each panel before the home offers a labelled
/// language picker: the sign-in, the unlock and the recovery form.
#[wasm_bindgen_test]
async fn the_foot_of_each_panel_offers_a_language_picker() {
    let owner = Owner::new();
    owner.set();
    let (to_logic, _rx) = outbox();
    let keys = crate::account::KeysSignals::new();
    let gate = crate::keys_gate::KeysGate::new();
    let signin = to_logic.clone();
    let gated = to_logic.clone();
    let container = mount_in_container(move || {
        view! {
            <div class="signin">{sign_in_panel(
                RwSignal::new(Some(SignInMode::Oidc)),
                RwSignal::new(None),
                keys,
                RwSignal::new(Arrival::SignedOut),
                signin,
            )}</div>
            <div class="gate">{crate::keys_gate::keys_gate_view(gate, keys, gated)}</div>
            <div class="form">{crate::account::keys_view(keys, to_logic)}</div>
        }
    });
    gate.face.set(Some(crate::keys_gate::KeysFace::Unlock));
    keys.open(crate::account::KeysFace::Recover);
    tick().await;
    for part in [".signin", ".gate", ".form"] {
        let foot = container
            .query_selector(&format!("{part} .ambre-before-foot .ambre-lang"))
            .unwrap()
            .unwrap_or_else(|| panic!("{part}: no language picker"));
        assert!(
            foot.text_content().unwrap_or_default().contains("Language"),
            "{part}"
        );
        // A native select inside its label, on the language shown.
        let select: web_sys::HtmlSelectElement = foot
            .query_selector("select")
            .unwrap()
            .unwrap_or_else(|| panic!("{part}: no select"))
            .unchecked_into();
        assert_eq!(select.length(), 2, "{part}");
        assert_eq!(select.value(), "en", "{part}");
    }
    container.remove();
}

/// `CHROME-571`, `SETTINGS-064`, `SETTINGS-065`: a language picked before
/// the session writes the boot hint, and joins the settings once, as one
/// change, when the session holds. A boot hint the client wrote back joins
/// nothing, and a sign-out drops a pick.
#[wasm_bindgen_test]
async fn a_pick_before_the_session_joins_the_settings_and_a_written_hint_does_not() {
    forget_pick();
    crate::platform::forget_boot_hint();
    pick_language(Locale::Fr);
    assert_eq!(
        crate::platform::boot_hint().map(|hint| hint.interface_language),
        Some(ambre_chrome::stored_tag(Locale::Fr)),
        "the pick outlives the round trip in the boot hint"
    );
    let (to_logic, rx) = outbox();
    join_pick(&to_logic);
    join_pick(&to_logic);
    let sent: Vec<LogicCommand> = rx.try_iter().collect();
    match sent.as_slice() {
        [
            LogicCommand::ChangeSetting {
                change: ambre_client_core::SettingChange::InterfaceLanguage(picked),
            },
        ] => assert_eq!(*picked, ambre_chrome::stored_tag(Locale::Fr)),
        _ => panic!("the pick did not join the settings once"),
    }

    // The client writes the hint back from the settings: no pick.
    crate::platform::keep_boot_hint(&ambre_client_core::BootHint {
        theme: ambre_client_core::ThemeChoice::Dark,
        interface_language: ambre_chrome::stored_tag(Locale::En),
    });
    join_pick(&to_logic);
    assert!(
        rx.try_iter().next().is_none(),
        "a written hint joined the settings"
    );

    // A sign-out drops a pick still held.
    pick_language(Locale::En);
    forget_pick();
    join_pick(&to_logic);
    assert!(
        rx.try_iter().next().is_none(),
        "a pick outlived the sign-out"
    );
    crate::platform::forget_boot_hint();
    ambre_chrome::set_language(Locale::En);
}

/// `CHROME-589`: a provider sign-in that gets no answer shows the
/// provider control idle again, under a notice that names the failure.
/// The development panel names its failure the same way.
#[wasm_bindgen_test]
async fn a_failed_sign_in_names_its_failure_and_shows_the_control_idle() {
    let owner = Owner::new();
    owner.set();
    let (to_logic, rx) = outbox();
    let arrival = RwSignal::new(Arrival::SignedOut);
    let mode = RwSignal::new(Some(SignInMode::Oidc));
    let container = mount_in_container(move || {
        sign_in_panel(
            mode,
            RwSignal::new(None),
            crate::account::KeysSignals::new(),
            arrival,
            to_logic,
        )
    });
    tick().await;
    let button = |c: &web_sys::Element| c.query_selector(".ambre-signin-btn").unwrap().unwrap();
    click(&button(&container));
    tick().await;
    assert_eq!(rx.try_iter().count(), 1, "one request for the address");
    assert!(
        button(&container).has_attribute("disabled"),
        "the control waits"
    );
    assert!(text(&button(&container)).contains("Opening"));

    let cause = ambre_bus::AuthFailure::Api(ambre_core::ApiFailure::NoAnswer);
    arrival.update(|arrived| *arrived = arrived.refused(cause));
    tick().await;
    let alert = container
        .query_selector(".ambre-signin-failed[role=alert]")
        .unwrap()
        .expect("the failure is named");
    let words = ambre_chrome::commands::failure::auth(&cause);
    assert!(text(&alert).contains(&words), "{}", text(&alert));
    assert!(
        !button(&container).has_attribute("disabled"),
        "the control is idle"
    );
    assert!(text(&button(&container)).contains("Sign in with"));
    click(&button(&container));
    tick().await;
    assert_eq!(rx.try_iter().count(), 1, "the idle control asks again");

    mode.set(Some(SignInMode::Dev));
    arrival.update(|arrived| *arrived = arrived.refused(cause));
    tick().await;
    assert!(
        container
            .query_selector(".ambre-signin-failed[role=alert]")
            .unwrap()
            .is_some_and(|alert| text(&alert).contains(&words)),
        "the development panel names the failure"
    );
    container.remove();
}

/// The sign-in panel of an ended session, in a frame `width` pixels wide
/// under the stylesheet. The answer is the height of its button and the
/// weight of the title of its notice.
async fn button_and_notice_title(width: u32) -> (f64, String) {
    let frame: web_sys::HtmlIFrameElement = document()
        .create_element("iframe")
        .unwrap()
        .dyn_into()
        .unwrap();
    frame
        .set_attribute("style", &format!("width:{width}px;height:700px;border:0"))
        .unwrap();
    document().body().unwrap().append_child(&frame).unwrap();
    let inner = frame.content_document().unwrap();
    for css in [
        ambre_canvas::theme::THEME_CSS,
        include_str!("../styles.css"),
    ] {
        let sheet = inner.create_element("style").unwrap();
        sheet.set_text_content(Some(css));
        inner.head().unwrap().append_child(&sheet).unwrap();
    }
    let (to_logic, _rx) = outbox();
    let handle = mount_to(inner.body().unwrap(), move || {
        sign_in_panel(
            RwSignal::new(Some(SignInMode::Oidc)),
            RwSignal::new(None),
            crate::account::KeysSignals::new(),
            RwSignal::new(Arrival::Ended),
            to_logic,
        )
    });
    tick().await;
    let view = inner.default_view().unwrap();
    let button = inner.query_selector(".ambre-signin-btn").unwrap().unwrap();
    let title = inner
        .query_selector(".ambre-signin-ended b")
        .unwrap()
        .unwrap();
    let read = (
        button.get_bounding_client_rect().height(),
        view.get_computed_style(&title)
            .unwrap()
            .unwrap()
            .get_property_value("font-weight")
            .unwrap(),
    );
    drop(handle);
    frame.remove();
    read
}

/// `CHROME-621`, `CHROME-622`: a button of a face before the home is 40 px
/// tall on a desktop and 48 px on a phone. The title of a notice reads at
/// weight 600 at both widths.
#[wasm_bindgen_test]
async fn a_desktop_button_is_40_px_and_a_notice_title_weighs_600() {
    let owner = Owner::new();
    owner.set();
    for (width, height) in [(1300, 40.0), (390, 48.0)] {
        let (button, weight) = button_and_notice_title(width).await;
        assert!(
            (button - height).abs() < 0.5,
            "a button {button} px tall at {width} px"
        );
        assert_eq!(weight, "600", "the notice title at {width} px");
    }
}
