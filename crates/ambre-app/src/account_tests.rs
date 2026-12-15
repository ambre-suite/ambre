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

fn click(container: &web_sys::Element, selector: &str) {
    find(container, selector)
        .unwrap_or_else(|| panic!("no {selector}"))
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap()
        .click();
}

/// The place a check field asks for, read from its label.
fn asked(container: &web_sys::Element, id: &str) -> usize {
    find(container, &format!("label[for='{id}']"))
        .unwrap()
        .text_content()
        .unwrap()
        .trim_start_matches("Word ")
        .parse()
        .unwrap()
}

/// The word of `PHRASE` at the place `n`, from 1.
fn word_at(n: usize) -> &'static str {
    PHRASE.split_whitespace().nth(n - 1).unwrap()
}

/// Continue, then the two words asked for, then Done.
async fn pass_the_check(container: &web_sys::Element) {
    click(container, ".ambre-words-continue");
    tick().await;
    for id in ["ambre-check-first", "ambre-check-second"] {
        let n = asked(container, id);
        type_into(container, &format!("#{id}"), word_at(n));
    }
    click(container, ".ambre-words-done");
    tick().await;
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

    pass_the_check(&container).await;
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

    pass_the_check(&container).await;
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

    let cause = AuthFailure::BadRecoveryWords(RecoveryWordsRefusal::UnknownWord(
        ambre_core::Ordinal::from_position(1),
    ));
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

/// `CHROME-553`, `CHROME-554`, `CHROME-549`: the words show as an
/// ordered list, each under its place from 1 to 24, on step 2 of the
/// setup. The face offers Print and Continue, and no control that copies
/// or downloads the words.
#[wasm_bindgen_test]
async fn the_words_show_numbered_with_print_and_no_copy() {
    let owner = Owner::new();
    owner.set();
    let keys = KeysSignals::new();
    let (to_logic, _rx) = outbox();
    let container = mount_in_container(move || keys_view(keys, to_logic));
    keys.show_words(Confidential::<RecoveryWords>::new(PHRASE.to_owned()));
    tick().await;
    let items = container
        .query_selector_all("ol.ambre-recovery-words li")
        .unwrap();
    assert_eq!(items.length(), 24);
    for i in 0..items.length() {
        let item: web_sys::HtmlLiElement = items.item(i).unwrap().dyn_into().unwrap();
        assert_eq!(item.value(), i32::try_from(i).unwrap() + 1);
    }
    let list = find(&container, ".ambre-words-list").unwrap();
    assert!(list.text_content().unwrap().contains("Step 2 of 2"));
    let buttons = list.query_selector_all("button").unwrap();
    let named: Vec<String> = (0..buttons.length())
        .map(|i| buttons.item(i).unwrap().text_content().unwrap())
        .collect();
    assert_eq!(named, ["Print", "Continue"]);
    assert!(find(&container, "a[download]").is_none());
    let words_face = find(&container, ".ambre-keys-words").unwrap().inner_html();
    for banned in ["Copy", "Download", "clipboard"] {
        assert!(!words_face.contains(banned), "{banned}");
    }
    container.remove();
}

/// `CHROME-564`: Print prints the page once, and the print sheet shows
/// the words alone while their modal is open.
#[wasm_bindgen_test]
async fn print_prints_the_words_alone() {
    let owner = Owner::new();
    owner.set();
    let keys = KeysSignals::new();
    let (to_logic, _rx) = outbox();
    let container = mount_in_container(move || keys_view(keys, to_logic));
    keys.show_words(Confidential::<RecoveryWords>::new(PHRASE.to_owned()));
    tick().await;
    let window = web_sys::window().unwrap();
    let counter = js_sys::Function::new_no_args("window.__prints = (window.__prints || 0) + 1;");
    let real = js_sys::Reflect::get(&window, &"print".into()).unwrap();
    js_sys::Reflect::set(&window, &"print".into(), &counter).unwrap();
    click(&container, ".ambre-words-print");
    tick().await;
    js_sys::Reflect::set(&window, &"print".into(), &real).unwrap();
    let prints = js_sys::Reflect::get(&window, &"__prints".into())
        .unwrap()
        .as_f64();
    assert_eq!(prints, Some(1.0));
    assert!(
        find(
            &container,
            "dialog[open].ambre-words-dialog .ambre-recovery-words"
        )
        .is_some()
    );
    let sheet = include_str!("../styles.css");
    let print = &sheet[sheet.find("@media print").expect("no print sheet")..];
    assert!(print.contains("body:has(.ambre-words-dialog[open]) * {\n        visibility: hidden;"));
    assert!(print.contains("body:has(.ambre-words-dialog[open]) .ambre-recovery-words,"));
    container.remove();
}

/// `CHROME-555`, `CHROME-565`: Continue hides the list and asks for two
/// places among the 24, in reading order. A word that does not match its
/// place keeps the modal, names the place and takes the focus. Back to
/// the words shows the list again. Only two matching words close it.
#[wasm_bindgen_test]
async fn the_modal_closes_only_once_two_words_are_typed_back() {
    let owner = Owner::new();
    owner.set();
    let keys = KeysSignals::new();
    let (to_logic, _rx) = outbox();
    let container = mount_in_container(move || keys_view(keys, to_logic));
    keys.show_words(Confidential::<RecoveryWords>::new(PHRASE.to_owned()));
    tick().await;
    click(&container, ".ambre-words-continue");
    tick().await;
    assert!(
        find(&container, ".ambre-words-list[hidden]").is_some(),
        "the list shows"
    );
    let (first, second) = (
        asked(&container, "ambre-check-first"),
        asked(&container, "ambre-check-second"),
    );
    assert!(
        1 <= first && first < second && second <= 24,
        "{first} {second}"
    );

    type_into(&container, "#ambre-check-first", word_at(first));
    type_into(&container, "#ambre-check-second", "zebra");
    click(&container, ".ambre-words-done");
    tick().await;
    assert!(
        find(&container, "dialog[open]").is_some(),
        "a wrong word closed the modal"
    );
    let line = find(&container, ".ambre-words-refusal")
        .unwrap()
        .text_content()
        .unwrap();
    assert_eq!(
        line,
        format!("Word {second} does not match. Go back to the words and check it.")
    );
    assert!(!line.contains("zebra"));
    let focused = document().active_element().unwrap();
    assert_eq!(focused.id(), "ambre-check-second");

    click(&container, ".ambre-words-back");
    tick().await;
    assert!(find(&container, ".ambre-words-list:not([hidden]) li").is_some());
    click(&container, ".ambre-words-continue");
    tick().await;
    type_into(&container, "#ambre-check-second", word_at(second));
    click(&container, ".ambre-words-done");
    tick().await;
    assert!(
        find(&container, "dialog").is_none(),
        "two matching words kept the modal"
    );
    assert!(
        keys.face
            .with_untracked(|face| matches!(face, KeysFace::Closed))
    );
    container.remove();
}

/// `CHROME-569`, `CHROME-559`, `CHROME-550`: a recovery word outside the
/// list reads by its place, the field keeps the words, marks that word
/// and takes the focus. A weak new passphrase moves the focus to the new
/// passphrase. Each field of the form carries a visible label.
#[wasm_bindgen_test]
async fn a_refused_recovery_names_and_marks_the_unknown_word() {
    let owner = Owner::new();
    owner.set();
    let keys = KeysSignals::new();
    let (to_logic, _rx) = outbox();
    let container = mount_in_container(move || keys_view(keys, to_logic));
    keys.open(KeysFace::Recover);
    tick().await;
    for id in [
        "ambre-recover-words",
        "ambre-pp-recover",
        "ambre-pp-recover-again",
    ] {
        assert!(
            find(&container, &format!("label[for='{id}']")).is_some(),
            "{id} has no label"
        );
    }
    // `CHROME-551`, `CHROME-552`: each new passphrase shows its text in
    // place, and says Caps Lock while it holds the focus.
    for id in ["ambre-pp-recover", "ambre-pp-recover-again"] {
        let input: web_sys::HtmlInputElement = find(&container, &format!("#{id}"))
            .unwrap()
            .dyn_into()
            .unwrap();
        let eye: web_sys::HtmlElement = input.next_element_sibling().unwrap().dyn_into().unwrap();
        eye.click();
        tick().await;
        assert_eq!(input.type_(), "text", "{id}");
        eye.click();
        tick().await;
        assert_eq!(input.type_(), "password", "{id}");
        input.focus().unwrap();
        crate::before_home::tests::key(&input, "keydown", "A", true);
        tick().await;
        assert!(find(&container, ".ambre-caps").is_some(), "{id}");
        input
            .dispatch_event(&web_sys::Event::new("blur").unwrap())
            .unwrap();
        tick().await;
        assert!(find(&container, ".ambre-caps").is_none(), "{id}");
    }
    let typed = "orbit maple velvet canyon tumble harbour lizard";
    type_into(&container, ".ambre-keys-words-field", typed);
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
    keys.refuse(AuthFailure::BadRecoveryWords(
        RecoveryWordsRefusal::UnknownWord(ambre_core::Ordinal::from_position(5)),
    ));
    tick().await;
    let line = find(&container, ".ambre-keys-refusal")
        .unwrap()
        .text_content()
        .unwrap();
    assert!(
        line.contains("word 6 is not one of the recovery words"),
        "{line}"
    );
    assert!(!line.contains("harbour"));
    let field: web_sys::HtmlTextAreaElement = find(&container, ".ambre-keys-words-field")
        .unwrap()
        .dyn_into()
        .unwrap();
    assert_eq!(field.value(), typed, "the words left the field");
    assert_eq!(field.get_attribute("aria-invalid"), Some("true".to_owned()));
    let mark =
        find(&container, ".ambre-marked-layer mark").expect("the unknown word is not marked");
    assert_eq!(mark.text_content().unwrap(), "harbour");
    assert_eq!(
        document().active_element().unwrap().id(),
        "ambre-recover-words"
    );

    // A new letter takes the mark off, and reads nothing.
    field
        .dispatch_event(&web_sys::Event::new("input").unwrap())
        .unwrap();
    tick().await;
    assert!(find(&container, ".ambre-marked-layer mark").is_none());

    keys.refuse(AuthFailure::WeakPassphrase(
        ambre_core::PassphraseWeakness::TooShort,
    ));
    tick().await;
    assert_eq!(
        document().active_element().unwrap().id(),
        "ambre-pp-recover"
    );
    container.remove();
}

/// `CHROME-557`: the recovery form reads neither the words nor a new
/// passphrase before its submission.
#[wasm_bindgen_test]
async fn the_recovery_form_reads_its_fields_at_the_submission_alone() {
    let owner = Owner::new();
    owner.set();
    let keys = KeysSignals::new();
    let (to_logic, rx) = outbox();
    let container = mount_in_container(move || keys_view(keys, to_logic));
    keys.open(KeysFace::Recover);
    tick().await;
    let fields: Vec<web_sys::Element> = [
        ".ambre-keys-words-field",
        ".ambre-keys-passphrase",
        ".ambre-keys-confirm",
    ]
    .into_iter()
    .map(|selector| find(&container, selector).unwrap())
    .collect();
    for (field, text) in fields
        .iter()
        .zip([PHRASE, "correct horse", "correct horse"])
    {
        crate::before_home::tests::spy_reads(field);
        js_sys::Reflect::set(field, &"value".into(), &text.into()).unwrap();
        crate::before_home::tests::key(field, "keydown", "e", false);
        field
            .dispatch_event(&web_sys::Event::new("input").unwrap())
            .unwrap();
        tick().await;
        assert_eq!(crate::before_home::tests::reads(field), 0.0);
    }
    submit(&container);
    tick().await;
    for field in &fields {
        assert!(crate::before_home::tests::reads(field) > 0.0);
    }
    assert!(matches!(
        rx.try_iter().collect::<Vec<_>>().as_slice(),
        [LogicCommand::Rest {
            cmd: RestCommand::RecoverAccount { .. },
            ..
        }]
    ));
    container.remove();
}

/// Click the offer of `container`, then answer it as the Sync worker does
/// with `offer`: both new fields hold it, and show it.
async fn take_offer(
    container: &web_sys::Element,
    rx: &ambre_bus::conduit::Receiver<LogicCommand>,
    offer: &str,
) {
    find(container, ".ambre-offer")
        .unwrap()
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap()
        .click();
    let sent: Vec<LogicCommand> = rx.try_iter().collect();
    assert!(
        matches!(
            sent.as_slice(),
            [LogicCommand::Rest {
                cmd: RestCommand::OfferPassphrase,
                ..
            }]
        ),
        "the click asks the worker for one offer"
    );
    // The launcher hands the worker's answer to the form shown.
    fill_offer(&Confidential::<Passphrase>::new(offer.to_owned()));
    tick().await;
    for field in [".ambre-keys-passphrase", ".ambre-keys-confirm"] {
        let input = find(container, field)
            .unwrap()
            .dyn_into::<web_sys::HtmlInputElement>()
            .unwrap();
        assert_eq!(input.value(), offer, "{field} holds the offer");
        assert_eq!(input.type_(), "text", "{field} shows the offer");
    }
}

/// `CHROME-594`: the passphrase change and the recovery each offer the
/// words the worker draws. A passphrase typed over them is the one sent.
#[wasm_bindgen_test]
async fn the_change_and_the_recovery_offer_the_drawn_words_and_take_typed_ones() {
    let owner = Owner::new();
    owner.set();
    let offer = "bundle orbit timber velvet humble crane";
    let typed = "anchovy glider ruckus tadpole";
    for face in [KeysFace::ChangePassphrase, KeysFace::Recover] {
        let keys = KeysSignals::new();
        let (to_logic, rx) = outbox();
        let container = mount_in_container(move || keys_view(keys, to_logic));
        keys.open(face.clone());
        tick().await;
        take_offer(&container, &rx, offer).await;
        type_into(&container, ".ambre-keys-passphrase", typed);
        type_into(&container, ".ambre-keys-confirm", typed);
        if matches!(face, KeysFace::ChangePassphrase) {
            type_into(
                &container,
                ".ambre-keys-current",
                "pelican harbor voltage minnow",
            );
        } else {
            type_into(&container, ".ambre-keys-words-field", PHRASE);
        }
        submit(&container);
        tick().await;
        let sent: Vec<LogicCommand> = rx.try_iter().collect();
        let new = match sent.as_slice() {
            [
                LogicCommand::Rest {
                    cmd: RestCommand::ChangePassphrase { new_passphrase, .. },
                    ..
                },
            ]
            | [
                LogicCommand::Rest {
                    cmd: RestCommand::RecoverAccount { new_passphrase, .. },
                    ..
                },
            ] => new_passphrase.clone(),
            _ => panic!("{face:?}: the form did not send one command"),
        };
        assert!(
            new.matches(&Confidential::<Passphrase>::new(typed.to_owned())),
            "{face:?}: the typed passphrase replaces the offer"
        );
        container.remove();
    }
}
