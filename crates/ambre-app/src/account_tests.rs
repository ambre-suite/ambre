use super::*;
use ambre_core::RecoveryWordsRefusal;
use leptos::mount::mount_to;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

/// The phrase of the all-zero seed, a BIP39 vector.
const PHRASE: &str = "abandon abandon abandon abandon abandon abandon abandon abandon \
    abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon \
    abandon abandon abandon abandon abandon art";

fn document() -> web_sys::Document {
    web_sys::window().unwrap().document().unwrap()
}

fn mount_in_container<F, N>(f: F) -> web_sys::Element
where
    F: FnOnce() -> N + 'static,
    N: IntoView + 'static,
{
    let container = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&container).unwrap();
    let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
    // The mount lives as long as the owner of the test, and leaves with the
    // signals it reads. A forgotten mount kept effects that could run in the
    // next test and read disposed signals.
    StoredValue::new_local(mount_to(target, f));
    container
}

async fn tick() {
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

fn find(container: &web_sys::Element, selector: &str) -> Option<web_sys::Element> {
    container.query_selector(selector).unwrap()
}

fn type_into(container: &web_sys::Element, selector: &str, text: &str) {
    let field = find(container, selector).unwrap();
    match field.dyn_ref::<web_sys::HtmlInputElement>() {
        Some(input) => input.set_value(text),
        None => field
            .dyn_ref::<web_sys::HtmlTextAreaElement>()
            .unwrap()
            .set_value(text),
    }
}

fn value(container: &web_sys::Element, selector: &str) -> String {
    find(container, selector)
        .unwrap()
        .dyn_into::<web_sys::HtmlInputElement>()
        .unwrap()
        .value()
}

fn submit(container: &web_sys::Element) {
    find(container, ".ambre-keys-submit")
        .unwrap()
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap()
        .click();
}

/// The words show once, in order, and leave the page and the view with
/// the confirmation (`CHROME-099`).
#[wasm_bindgen_test]
async fn the_words_show_once_and_leave_with_the_confirmation() {
    let owner = Owner::new();
    owner.set();
    let keys = KeysSignals::new();
    let (to_logic, _rx) = outbox();
    let container = mount_in_container(move || keys_view(keys, to_logic));
    keys.show_words(Confidential::<RecoveryWords>::new(PHRASE.to_owned()));
    tick().await;

    let list = find(&container, ".ambre-recovery-words").unwrap();
    let items = list.query_selector_all("li").unwrap();
    assert_eq!(items.length(), 24);
    let shown: Vec<String> = (0..items.length())
        .map(|i| items.item(i).unwrap().text_content().unwrap())
        .collect();
    assert_eq!(
        shown.join(" "),
        PHRASE.split_whitespace().collect::<Vec<_>>().join(" ")
    );

    find(&container, ".ambre-words-done")
        .unwrap()
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap()
        .click();
    tick().await;
    assert!(find(&container, ".ambre-recovery-words").is_none());
    assert!(!container.text_content().unwrap().contains("art"));
    assert!(
        keys.face
            .with_untracked(|face| matches!(face, KeysFace::Closed))
    );
    container.remove();
}

/// `CHROME-137`: the words show in an open modal over the launcher,
/// which they leave in place. A native close, the one Escape performs,
/// keeps them on screen. Only their confirmation closes the modal. The
/// recovery form still replaces the launcher.
#[wasm_bindgen_test]
async fn the_words_open_in_a_modal_that_only_their_confirmation_closes() {
    let owner = Owner::new();
    owner.set();
    let keys = KeysSignals::new();
    let (to_logic, _rx) = outbox();
    let container = mount_in_container(move || keys_view(keys, to_logic));
    keys.open(KeysFace::Recover);
    assert_eq!(keys.launcher(), Launcher::Covered, "the recovery");

    keys.show_words(Confidential::<RecoveryWords>::new(PHRASE.to_owned()));
    tick().await;
    assert_eq!(
        keys.launcher(),
        Launcher::Shown,
        "the words hide the launcher"
    );
    let modal: web_sys::HtmlDialogElement = find(&container, "dialog.ambre-words-dialog")
        .expect("the words show in a modal")
        .dyn_into()
        .unwrap();
    assert!(modal.open());
    assert!(find(&container, "dialog[open] .ambre-recovery-words li").is_some());

    // The `close` event is queued: wait for it, after the modal's own
    // handler, which was registered first.
    let closed = js_sys::Promise::new(&mut |resolve, _| {
        modal
            .add_event_listener_with_callback("close", &resolve)
            .unwrap();
    });
    modal.close();
    let _ = wasm_bindgen_futures::JsFuture::from(closed).await;
    assert!(modal.open(), "a native close dropped the words");
    assert!(find(&container, ".ambre-recovery-words li").is_some());

    find(&container, ".ambre-words-done")
        .unwrap()
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap()
        .click();
    tick().await;
    assert!(
        find(&container, "dialog").is_none(),
        "the modal outlived the words"
    );
    container.remove();
}

/// `CHROME-145`, `CHROME-143`, `CHROME-129`: the passphrase form sends
/// the current and the new passphrase once, and empties its three fields.
/// Each refusal of the Sync worker reads on the form in its own words. The
/// refusals are a wrong current passphrase, a weak new one and a stale
/// re-seal. Fields that refuse send nothing.
#[wasm_bindgen_test]
async fn the_passphrase_change_sends_both_passphrases_and_shows_each_refusal() {
    let owner = Owner::new();
    owner.set();
    let keys = KeysSignals::new();
    let (to_logic, rx) = outbox();
    let container = mount_in_container(move || keys_view(keys, to_logic));
    keys.open(KeysFace::ChangePassphrase);
    tick().await;
    assert_eq!(keys.launcher(), Launcher::Covered);
    assert!(keys.has_form());

    let fill = |current: &str, new: &str, again: &str| {
        type_into(&container, ".ambre-keys-current", current);
        type_into(&container, ".ambre-keys-passphrase", new);
        type_into(&container, ".ambre-keys-confirm", again);
    };
    fill(
        "pelican harbor voltage minnow",
        "anchovy glider ruckus tadpole",
        "anchovy glider ruckus tadpole",
    );
    submit(&container);
    tick().await;
    for field in [
        ".ambre-keys-current",
        ".ambre-keys-passphrase",
        ".ambre-keys-confirm",
    ] {
        assert_eq!(
            value(&container, field),
            "",
            "{field} outlived the submission"
        );
    }
    let sent: Vec<LogicCommand> = rx.try_iter().collect();
    match sent.as_slice() {
        [
            LogicCommand::Rest {
                cmd:
                    RestCommand::ChangePassphrase {
                        current_passphrase,
                        new_passphrase,
                    },
                ..
            },
        ] => {
            assert!(current_passphrase.matches(&Confidential::<Passphrase>::new(
                "pelican harbor voltage minnow".to_owned()
            )));
            assert!(new_passphrase.matches(&Confidential::<Passphrase>::new(
                "anchovy glider ruckus tadpole".to_owned()
            )));
        }
        _ => panic!("the form did not send one change"),
    }

    for cause in [
        AuthFailure::BadPassphrase,
        AuthFailure::WeakPassphrase(ambre_core::PassphraseWeakness::TooShort),
        AuthFailure::StaleReseal,
    ] {
        keys.refuse(cause);
        tick().await;
        assert_eq!(
            find(&container, ".ambre-keys-refusal")
                .unwrap()
                .text_content()
                .unwrap(),
            ambre_chrome::commands::failure::auth(&cause)
        );
    }
    assert!(ambre_chrome::commands::failure::auth(&AuthFailure::StaleReseal).contains("Try again"));

    // No current passphrase, or two new ones that differ, send nothing.
    fill(
        "",
        "anchovy glider ruckus tadpole",
        "anchovy glider ruckus tadpole",
    );
    submit(&container);
    tick().await;
    fill(
        "pelican harbor voltage minnow",
        "anchovy glider",
        "anchovy glide",
    );
    submit(&container);
    tick().await;
    assert!(
        rx.try_iter().next().is_none(),
        "a refused form sent a change"
    );
    assert_eq!(
        find(&container, ".ambre-keys-refusal")
            .unwrap()
            .text_content()
            .unwrap(),
        "The two passphrases do not match."
    );

    // The answer closes the form.
    keys.close();
    tick().await;
    assert!(find(&container, ".ambre-keys-change").is_none());
    container.remove();
}

/// The recovery form sends the words it reads, and shows the refusal
/// the Sync worker answers in words (`CHROME-128`, `CHROME-130`).
#[wasm_bindgen_test]
async fn the_recovery_sends_the_words_and_shows_the_refusal() {
    let owner = Owner::new();
    owner.set();
    let keys = KeysSignals::new();
    let (to_logic, rx) = outbox();
    let container = mount_in_container(move || keys_view(keys, to_logic));
    keys.open(KeysFace::Recover);
    tick().await;

    type_into(&container, ".ambre-keys-words-field", PHRASE);
    type_into(
        &container,
        ".ambre-keys-passphrase",
        "correct horse battery staple",
    );
    type_into(
        &container,
        ".ambre-keys-confirm",
        "correct horse battery staple",
    );
    submit(&container);
    tick().await;
    let sent: Vec<LogicCommand> = rx.try_iter().collect();
    assert!(matches!(
        sent.as_slice(),
        [LogicCommand::Rest {
            cmd: RestCommand::RecoverAccount { .. },
            ..
        }]
    ));
    assert_eq!(value(&container, ".ambre-keys-passphrase"), "");

    let cause = AuthFailure::BadRecoveryWords(RecoveryWordsRefusal::UnknownWord);
    keys.refuse(cause);
    tick().await;
    assert_eq!(
        find(&container, ".ambre-keys-refusal")
            .unwrap()
            .text_content()
            .unwrap(),
        ambre_chrome::commands::failure::auth(&cause)
    );

    // A refusal with no form shown belongs to another flow.
    keys.close();
    keys.refuse(cause);
    assert_eq!(keys.refusal.get_untracked(), None);
    container.remove();
}
