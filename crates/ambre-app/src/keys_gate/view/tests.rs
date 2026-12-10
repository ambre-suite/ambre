use super::*;
use leptos::mount::mount_to;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

async fn tick() {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        let _ = web_sys::window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 0);
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

/// The gate mounted in a fresh container, the gate's state, and what
/// it sent to the Logic thread.
fn mounted() -> (
    web_sys::Element,
    KeysGate,
    crate::account::KeysSignals,
    ambre_bus::conduit::Receiver<LogicCommand>,
) {
    let document = web_sys::window().unwrap().document().unwrap();
    let container = document.create_element("div").unwrap();
    document.body().unwrap().append_child(&container).unwrap();
    let (tx, rx) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<8>());
    let outbox = crate::outbox::ShellOutbox::new(tx);
    let gate = KeysGate::new();
    let keys = crate::account::KeysSignals::new();
    let html: web_sys::HtmlElement = container.clone().unchecked_into();
    std::mem::forget(mount_to(html, move || {
        keys_gate_view(gate, keys, outbox.clone())
    }));
    (container, gate, keys, rx)
}

fn field(container: &web_sys::Element, class: &str) -> web_sys::HtmlInputElement {
    container
        .query_selector(&format!(".{class}"))
        .unwrap()
        .unwrap_or_else(|| panic!("no .{class}"))
        .unchecked_into()
}

fn click_action(container: &web_sys::Element) {
    let button: web_sys::HtmlElement = container
        .query_selector(".ambre-signin-btn")
        .unwrap()
        .unwrap()
        .unchecked_into();
    button.click();
}

fn alert(container: &web_sys::Element) -> web_sys::Element {
    container
        .query_selector("[role=alert]")
        .unwrap()
        .expect("the gate has an alert line")
}

/// The passphrase each command sent carries, by kind.
fn sent(rx: &ambre_bus::conduit::Receiver<LogicCommand>) -> Vec<(&'static str, bool)> {
    rx.try_iter()
        .filter_map(|cmd| match cmd {
            LogicCommand::Rest {
                cmd: RestCommand::Unlock { passphrase },
                ..
            } => Some(("unlock", passphrase.matches(&typed("anchovy glider")))),
            LogicCommand::Rest {
                cmd: RestCommand::SetUpKeys { passphrase },
                ..
            } => Some(("setup", passphrase.matches(&typed("anchovy glider")))),
            _ => None,
        })
        .collect()
}

fn typed(text: &str) -> Confidential<Passphrase> {
    Confidential::<Passphrase>::new(text.to_owned())
}

/// `CHROME-097`, `CHROME-100`: an account that holds its keys sees one
/// passphrase field. A submission sends its text once to unlock, and
/// the field is empty from then on.
#[wasm_bindgen_test]
async fn an_unlock_sends_the_passphrase_once_and_empties_the_field() {
    let (container, gate, _keys, rx) = mounted();
    assert!(
        container.query_selector("input").unwrap().is_none(),
        "no face before a sign-in"
    );
    gate.face.set(Some(KeysFace::Unlock));
    tick().await;
    assert!(
        container
            .query_selector(".ambre-keys-confirm")
            .unwrap()
            .is_none(),
        "an unlock asks once"
    );
    let passphrase = field(&container, "ambre-keys-passphrase");
    assert_eq!(passphrase.type_(), "password");
    passphrase.set_value("anchovy glider");
    click_action(&container);
    tick().await;
    assert_eq!(sent(&rx), [("unlock", true)]);
    assert_eq!(passphrase.value(), "", "the field outlived the submission");

    // A second click while the worker has not answered sends nothing.
    click_action(&container);
    tick().await;
    assert!(sent(&rx).is_empty());
}

/// `CHROME-097`: a wrong passphrase reads its refusal in the alert
/// line, and the face stays for another try.
#[wasm_bindgen_test]
async fn a_wrong_passphrase_is_said_and_the_face_stays() {
    let (container, gate, _keys, rx) = mounted();
    gate.face.set(Some(KeysFace::Unlock));
    tick().await;
    field(&container, "ambre-keys-passphrase").set_value("anchovy glider");
    click_action(&container);
    tick().await;
    gate.refusal
        .set(Some(GateRefusal::Worker(AuthFailure::BadPassphrase)));
    tick().await;
    assert_eq!(
        alert(&container).text_content().unwrap_or_default(),
        ambre_chrome::commands::failure::auth(&AuthFailure::BadPassphrase)
    );
    field(&container, "ambre-keys-passphrase").set_value("anchovy glider");
    click_action(&container);
    tick().await;
    assert_eq!(sent(&rx), [("unlock", true), ("unlock", true)]);
}

/// `CHROME-098`, `CHROME-100`: an account that owes its keys sees the
/// setup. Two differing fields send nothing and say so; two that agree
/// send the setup once, and both fields are empty from then on.
#[wasm_bindgen_test]
async fn a_setup_sends_only_a_confirmed_passphrase() {
    let (container, gate, _keys, rx) = mounted();
    gate.face.set(Some(KeysFace::SetUp));
    tick().await;
    let passphrase = field(&container, "ambre-keys-passphrase");
    let confirm = field(&container, "ambre-keys-confirm");
    passphrase.set_value("anchovy glider");
    confirm.set_value("anchovy glide");
    click_action(&container);
    tick().await;
    assert!(sent(&rx).is_empty(), "a mismatch was sent");
    assert_eq!(
        alert(&container).text_content().unwrap_or_default(),
        ambre_chrome::PassphraseRefusal::Mismatch.message()
    );
    assert_eq!(
        (passphrase.value(), confirm.value()),
        (String::new(), String::new())
    );

    passphrase.set_value("anchovy glider");
    confirm.set_value("anchovy glider");
    click_action(&container);
    tick().await;
    assert_eq!(sent(&rx), [("setup", true)]);
    assert_eq!(
        (passphrase.value(), confirm.value()),
        (String::new(), String::new())
    );
    assert_eq!(alert(&container).text_content().unwrap_or_default(), "");
}

/// `CHROME-131`: the words the worker gives a weak setup passphrase sit
/// in the alert line, which each field names as its description. A
/// screen reader announces the line when it changes, and reads it again
/// from the field.
#[wasm_bindgen_test]
async fn a_weak_setup_passphrase_is_announced_with_its_reason() {
    let (container, gate, _keys, _rx) = mounted();
    gate.face.set(Some(KeysFace::SetUp));
    tick().await;
    let refusal =
        AuthFailure::WeakPassphrase(ambre_core::PassphraseWeakness::CommonPassword);
    gate.refusal.set(Some(GateRefusal::Worker(refusal)));
    tick().await;
    let line = alert(&container);
    assert_eq!(
        line.text_content().unwrap_or_default(),
        ambre_chrome::commands::failure::auth(&refusal)
    );
    assert!(
        ambre_chrome::commands::failure::auth(&refusal).contains("common password"),
        "the words name the reason"
    );
    let id = line.id();
    assert!(!id.is_empty());
    for class in ["ambre-keys-passphrase", "ambre-keys-confirm"] {
        assert_eq!(
            field(&container, class).get_attribute("aria-describedby"),
            Some(id.clone()),
            "{class}"
        );
    }
    assert_eq!(
        field(&container, "ambre-keys-passphrase").get_attribute("aria-invalid"),
        Some("true".to_owned())
    );
}

/// `CHROME-133`: the unlock face links to the recovery form, and the
/// setup face does not. The link opens the form and sends nothing.
#[wasm_bindgen_test]
async fn the_unlock_face_links_to_the_recovery_form() {
    let (container, gate, keys, rx) = mounted();
    gate.face.set(Some(KeysFace::SetUp));
    tick().await;
    assert!(
        container
            .query_selector(".ambre-keys-recover")
            .unwrap()
            .is_none(),
        "the setup offers the recovery"
    );
    gate.face.set(Some(KeysFace::Unlock));
    tick().await;
    let link: web_sys::HtmlElement = container
        .query_selector(".ambre-keys-recover")
        .unwrap()
        .expect("the unlock face links to the recovery")
        .unchecked_into();
    link.click();
    tick().await;
    assert!(
        keys.face
            .with_untracked(|face| matches!(face, crate::account::KeysFace::Recover)),
        "the link opened no recovery form"
    );
    assert!(sent(&rx).is_empty());
}

/// `CHROME-144`: each face names the account the provider signed in,
/// by the name and the address it gave. The setup holds no field for
/// either, and its command carries the passphrase alone.
#[wasm_bindgen_test]
async fn each_face_names_the_provider_account_and_asks_for_no_identity() {
    let (container, gate, _keys, rx) = mounted();
    gate.identify(
        Validated::<DisplayName>::parse("Ada").unwrap(),
        Email::from("ada@test.local"),
    );
    for face in [KeysFace::Unlock, KeysFace::SetUp] {
        gate.face.set(Some(face));
        tick().await;
        let named = container
            .query_selector(".ambre-keys-identity")
            .unwrap()
            .unwrap_or_else(|| panic!("{face:?} names no account"))
            .text_content()
            .unwrap_or_default();
        assert!(named.contains("Ada"), "{face:?}: {named}");
        assert!(named.contains("ada@test.local"), "{face:?}: {named}");
        assert!(
            container
                .query_selector("input[type=email]")
                .unwrap()
                .is_none()
                && container
                    .query_selector("input:not([type=password])")
                    .unwrap()
                    .is_none(),
            "{face:?} asks for the identity again"
        );
    }
    field(&container, "ambre-keys-passphrase").set_value("anchovy glider");
    field(&container, "ambre-keys-confirm").set_value("anchovy glider");
    click_action(&container);
    tick().await;
    assert_eq!(sent(&rx), [("setup", true)]);

    // The session opens: the gate forgets the account it named.
    gate.open();
    assert_eq!(gate.identity.get_untracked(), None);
}

/// `CHROME-142`: the unlock and the setup faces each offer a sign-out.
/// A click sends one sign-out to the live threads, and no passphrase.
#[wasm_bindgen_test]
async fn each_face_offers_a_sign_out() {
    for face in [KeysFace::Unlock, KeysFace::SetUp] {
        let (container, gate, _keys, rx) = mounted();
        gate.face.set(Some(face));
        tick().await;
        let button: web_sys::HtmlElement = container
            .query_selector(".ambre-keys .ambre-sign-out")
            .unwrap()
            .unwrap_or_else(|| panic!("{face:?} offers no sign-out"))
            .unchecked_into();
        button.click();
        button.click();
        tick().await;
        let sent: Vec<LogicCommand> = rx.try_iter().collect();
        assert!(
            matches!(
                sent.as_slice(),
                [LogicCommand::Rest {
                    cmd: RestCommand::Logout,
                    ..
                }]
            ),
            "{face:?}: not one sign-out alone"
        );
        container.remove();
    }
}

/// The gate opened by a ready session shows no face and no refusal.
#[wasm_bindgen_test]
async fn an_open_gate_shows_nothing() {
    let (container, gate, _keys, _rx) = mounted();
    gate.face.set(Some(KeysFace::Unlock));
    gate.refusal
        .set(Some(GateRefusal::Worker(AuthFailure::BadPassphrase)));
    tick().await;
    gate.open();
    tick().await;
    assert!(container.query_selector(".ambre-keys").unwrap().is_none());
}

