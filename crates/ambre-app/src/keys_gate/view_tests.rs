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
    let refusal = AuthFailure::WeakPassphrase(ambre_core::PassphraseWeakness::CommonPassword);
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

/// `CHROME-144`, `CHROME-566`: each face names the account the
/// provider signed in, by the name and the address it gave. The
/// address sits in a read-only field marked as the user name. The
/// face asks for nothing but the passphrase: every field the person
/// types in is a passphrase. The setup sends the passphrase alone.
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
            .query_selector(".ambre-keys-name")
            .unwrap()
            .unwrap_or_else(|| panic!("{face:?} names no account"))
            .text_content()
            .unwrap_or_default();
        assert_eq!(named, "Ada", "{face:?}");
        let user: web_sys::HtmlInputElement = container
            .query_selector("input[autocomplete=username]")
            .unwrap()
            .unwrap_or_else(|| panic!("{face:?} holds no user name field"))
            .unchecked_into();
        assert_eq!(user.value(), "ada@test.local", "{face:?}");
        assert!(user.read_only(), "{face:?}: the address takes input");
        let typed_in = container
            .query_selector_all("input:not([readonly])")
            .unwrap();
        assert!(typed_in.length() > 0, "{face:?}");
        for i in 0..typed_in.length() {
            let input: web_sys::HtmlInputElement = typed_in.item(i).unwrap().unchecked_into();
            assert!(
                input.class_list().contains("ambre-secret"),
                "{face:?} asks for the identity again: {}",
                input.outer_html()
            );
        }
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

/// `CHROME-567`: the passphrase is marked as the current password on
/// the unlock face, and as a new one on the setup face.
#[wasm_bindgen_test]
async fn the_passphrase_tells_a_password_manager_its_role() {
    let (container, gate, _keys, _rx) = mounted();
    gate.face.set(Some(KeysFace::Unlock));
    tick().await;
    assert_eq!(
        field(&container, "ambre-keys-passphrase").get_attribute("autocomplete"),
        Some("current-password".to_owned())
    );
    gate.face.set(Some(KeysFace::SetUp));
    tick().await;
    for class in ["ambre-keys-passphrase", "ambre-keys-confirm"] {
        assert_eq!(
            field(&container, class).get_attribute("autocomplete"),
            Some("new-password".to_owned()),
            "{class}"
        );
    }
}

/// `CHROME-549`: the setup names its step and the step that follows;
/// the unlock names no step.
#[wasm_bindgen_test]
async fn the_setup_names_its_step_and_the_next() {
    let (container, gate, _keys, _rx) = mounted();
    gate.face.set(Some(KeysFace::SetUp));
    tick().await;
    let step = container
        .query_selector(".ambre-step")
        .unwrap()
        .expect("the setup names no step")
        .text_content()
        .unwrap_or_default();
    assert!(step.contains("Step 1 of 2"), "{step}");
    assert!(step.contains("recovery words"), "{step}");
    gate.face.set(Some(KeysFace::Unlock));
    tick().await;
    assert!(container.query_selector(".ambre-step").unwrap().is_none());
}

/// `CHROME-630`: the step line sets its count in bold, then the words that
/// follow in the dim ink of the line.
#[wasm_bindgen_test]
async fn the_step_line_sets_its_count_in_bold() {
    let (container, gate, _keys, _rx) = mounted();
    gate.face.set(Some(KeysFace::SetUp));
    tick().await;
    let line = container
        .query_selector(".ambre-step-text")
        .unwrap()
        .expect("the setup names no step");
    let count = line
        .query_selector("b")
        .unwrap()
        .expect("the count is not in bold")
        .text_content()
        .unwrap_or_default();
    assert_eq!(count, "Step 1 of 2.");
    let whole = line.text_content().unwrap_or_default();
    assert_eq!(whole, "Step 1 of 2. Next: your recovery words.");
    container.remove();
}

/// `CHROME-558`: while an unlock or a setup waits on the Sync worker,
/// its action names the wait and takes no press. The unlock says why
/// it is slow.
#[wasm_bindgen_test]
async fn a_wait_on_the_worker_names_itself_on_the_action() {
    for (face, words) in [
        (KeysFace::Unlock, "Unlocking..."),
        (KeysFace::SetUp, "Sealing your keys..."),
    ] {
        let (container, gate, _keys, _rx) = mounted();
        gate.face.set(Some(face));
        tick().await;
        field(&container, "ambre-keys-passphrase").set_value("anchovy glider");
        if face == KeysFace::SetUp {
            field(&container, "ambre-keys-confirm").set_value("anchovy glider");
        }
        click_action(&container);
        tick().await;
        let action: web_sys::HtmlButtonElement = container
            .query_selector(".ambre-signin-btn")
            .unwrap()
            .unwrap()
            .unchecked_into();
        assert_eq!(action.text_content().unwrap_or_default(), words, "{face:?}");
        assert!(action.disabled(), "{face:?}");
        assert_eq!(
            container
                .query_selector(".ambre-keys-slow")
                .unwrap()
                .is_some(),
            face == KeysFace::Unlock,
            "{face:?}"
        );
        gate.refusal
            .set(Some(GateRefusal::Worker(AuthFailure::BadPassphrase)));
        tick().await;
        assert_ne!(action.text_content().unwrap_or_default(), words, "{face:?}");
        container.remove();
    }
}

/// `CHROME-559`: after a refusal, the focus moves to the field the
/// refusal names, emptied.
#[wasm_bindgen_test]
async fn a_refusal_moves_the_focus_to_its_field() {
    let (container, gate, _keys, _rx) = mounted();
    gate.face.set(Some(KeysFace::Unlock));
    tick().await;
    let passphrase = field(&container, "ambre-keys-passphrase");
    passphrase.set_value("anchovy glider");
    click_action(&container);
    tick().await;
    gate.refusal
        .set(Some(GateRefusal::Worker(AuthFailure::BadPassphrase)));
    tick().await;
    let document = web_sys::window().unwrap().document().unwrap();
    let focused = document.active_element().expect("nothing holds the focus");
    assert_eq!(focused.id(), passphrase.id());
    assert_eq!(passphrase.value(), "");
    container.remove();
}

/// `CHROME-550` to `CHROME-552`: each passphrase field of the gate
/// carries a visible label and no placeholder. A Show control shows
/// its text in place. A Caps Lock line shows while the key is on and
/// the field holds the focus.
#[wasm_bindgen_test]
async fn each_passphrase_field_has_a_label_a_show_control_and_a_caps_lock_line() {
    let (container, gate, _keys, _rx) = mounted();
    for face in [KeysFace::Unlock, KeysFace::SetUp] {
        gate.face.set(Some(face));
        tick().await;
        let fields = container.query_selector_all("input.ambre-secret").unwrap();
        assert_eq!(
            fields.length(),
            if face == KeysFace::Unlock { 1 } else { 2 },
            "{face:?}"
        );
        for i in 0..fields.length() {
            let input: web_sys::HtmlInputElement = fields.item(i).unwrap().unchecked_into();
            let label = container
                .query_selector(&format!("label[for='{}']", input.id()))
                .unwrap()
                .unwrap_or_else(|| panic!("{face:?}: a field with no label"));
            assert!(!label.text_content().unwrap_or_default().is_empty());
            assert_eq!(input.get_attribute("placeholder"), None, "{face:?}");
            assert_eq!(input.type_(), "password");

            let eye = input.next_element_sibling().unwrap();
            assert_eq!(eye.get_attribute("aria-pressed"), Some("false".to_owned()));
            eye.unchecked_ref::<web_sys::HtmlElement>().click();
            tick().await;
            assert_eq!(input.type_(), "text", "{face:?}: Show shows nothing");
            assert_eq!(eye.get_attribute("aria-pressed"), Some("true".to_owned()));
            eye.unchecked_ref::<web_sys::HtmlElement>().click();
            tick().await;
            assert_eq!(input.type_(), "password");
        }
        let first: web_sys::Element = fields.item(0).unwrap().unchecked_into();
        first
            .unchecked_ref::<web_sys::HtmlElement>()
            .focus()
            .unwrap();
        crate::before_home::tests::key(&first, "keydown", "A", true);
        tick().await;
        assert!(
            container.query_selector(".ambre-caps").unwrap().is_some(),
            "{face:?}: Caps Lock is not said"
        );
        crate::before_home::tests::key(&first, "keyup", "a", false);
        tick().await;
        assert!(container.query_selector(".ambre-caps").unwrap().is_none());
    }
    container.remove();
}

/// `CHROME-557`: the gate reads no passphrase field before its
/// submission. A keystroke, the Show control and the Caps Lock line
/// read nothing. The submission reads each field.
#[wasm_bindgen_test]
async fn a_passphrase_field_is_read_at_its_submission_alone() {
    let (container, gate, _keys, rx) = mounted();
    gate.face.set(Some(KeysFace::SetUp));
    tick().await;
    let fields = [
        field(&container, "ambre-keys-passphrase"),
        field(&container, "ambre-keys-confirm"),
    ];
    for input in &fields {
        crate::before_home::tests::spy_reads(input);
        input.set_value("anchovy glider");
        crate::before_home::tests::key(input, "keydown", "r", true);
        input
            .dispatch_event(&web_sys::Event::new("input").unwrap())
            .unwrap();
        crate::before_home::tests::key(input, "keyup", "r", false);
        input
            .next_element_sibling()
            .unwrap()
            .unchecked_ref::<web_sys::HtmlElement>()
            .click();
        tick().await;
        assert_eq!(
            crate::before_home::tests::reads(input),
            0.0,
            "a field was read before its submission"
        );
    }
    click_action(&container);
    tick().await;
    for input in &fields {
        assert!(crate::before_home::tests::reads(input) > 0.0);
    }
    assert_eq!(sent(&rx), [("setup", true)]);
    container.remove();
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

/// `CHROME-594`: the setup offers the words the Sync worker draws, in both
/// fields and shown, and a passphrase typed over them is the one sent. The
/// unlock offers nothing.
#[wasm_bindgen_test]
async fn the_setup_offers_the_drawn_words_and_takes_typed_ones() {
    let (container, gate, _keys, rx) = mounted();
    gate.face.set(Some(KeysFace::Unlock));
    tick().await;
    assert!(container.query_selector(".ambre-offer").unwrap().is_none());
    gate.face.set(Some(KeysFace::SetUp));
    tick().await;
    let offer: web_sys::HtmlElement = container
        .query_selector(".ambre-offer")
        .unwrap()
        .expect("the setup offers no passphrase")
        .unchecked_into();
    offer.click();
    let asked = rx
        .try_iter()
        .filter(|cmd| {
            matches!(
                cmd,
                LogicCommand::Rest {
                    cmd: RestCommand::OfferPassphrase,
                    ..
                }
            )
        })
        .count();
    assert_eq!(asked, 1, "the click asks the worker for one offer");
    let words = "bundle orbit timber velvet humble crane";
    // The launcher hands the worker's answer to the form shown.
    crate::account::fill_offer(&typed(words));
    tick().await;
    for class in ["ambre-keys-passphrase", "ambre-keys-confirm"] {
        let input = field(&container, class);
        assert_eq!(input.value(), words, "{class}");
        assert_eq!(input.type_(), "text", "{class}");
        let eye = input.next_element_sibling().unwrap();
        assert_eq!(
            eye.get_attribute("aria-pressed").as_deref(),
            Some("true"),
            "{class}"
        );
    }
    field(&container, "ambre-keys-passphrase").set_value("anchovy glider");
    field(&container, "ambre-keys-confirm").set_value("anchovy glider");
    click_action(&container);
    tick().await;
    assert_eq!(sent(&rx), vec![("setup", true)]);
}
