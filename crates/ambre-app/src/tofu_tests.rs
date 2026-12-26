use super::*;
use ambre_bus::FixedBytes;
use leptos::mount::mount_to;
use leptos::wasm_bindgen::JsCast;
use std::cell::RefCell;
use wasm_bindgen_test::wasm_bindgen_test;

/// The instant every request of these tests leaves at.
const NOW: Instant<Authored> = Instant::<Authored>::new(1_000);

/// A prompt for a key of `byte`, as the first phase answers it.
fn fetched(byte: u8) -> TofuPrompt {
    TofuPrompt {
        purpose: Purpose::Invite {
            document_id: Id::<Document>::mint(),
            email: ambre_core::Email::from("bob@test.local"),
            email_proof: ambre_core::EmailProof::Verified,
        },
        user_id: Id::<User>::mint(),
        display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse("Bob").ok(),
        keys: keys(byte),
        fingerprint: ambre_core::Opaque::<ambre_core::KeyFingerprints>::new("ABCD EFGH".to_owned()),
        contact: KeyContact::New,
    }
}

/// The pair of keys of `byte`, as the relay serves it and the pin holds it.
fn keys(byte: u8) -> RecipientKeys {
    RecipientKeys {
        exchange: FixedBytes::from_array([byte; 32]),
        signing: FixedBytes::from_array([byte; 32]),
    }
}

/// The same key, fetched for a direct message.
fn fetched_for_direct(byte: u8) -> TofuPrompt {
    TofuPrompt {
        purpose: Purpose::Direct {
            channel_id: Id::<Channel>::mint(),
        },
        ..fetched(byte)
    }
}

/// The key the invitation carries, or `None` for a prompt.
fn invited_with(next: &Next) -> Option<[u8; 32]> {
    match next {
        Next::Proceed(LogicCommand::Rest {
            cmd:
                RestCommand::InviteToDocument {
                    expect_exchange_pub_key,
                    ..
                },
            ..
        }) => Some(*(*expect_exchange_pub_key).as_array()),
        _ => None,
    }
}

/// A key never seen interrupts, a substituted one alerts, and only the
/// pinned one goes out unasked (`CHROME-050`, `CHROME-051`).
#[wasm_bindgen_test]
fn a_new_or_changed_key_asks_and_only_the_pinned_key_invites() {
    for prompt in [fetched(1), fetched_for_direct(1)] {
        match classify(prompt.clone(), None, Role::Editor, NOW) {
            Next::Ask(p) => assert_eq!(p.contact, KeyContact::New, "a first contact is new"),
            other => panic!("a new key went out: {other:?}"),
        }
        match classify(prompt, Some(keys(9)), Role::Editor, NOW) {
            Next::Ask(p) => assert_eq!(
                p.contact,
                KeyContact::Changed,
                "a substituted key is a change"
            ),
            other => panic!("a substituted key went out: {other:?}"),
        }
    }
    let trusted = classify(fetched(1), Some(keys(1)), Role::Editor, NOW);
    assert_eq!(invited_with(&trusted), Some([1; 32]));
}

/// A direct message goes out under the channel id the prompt names. It
/// carries the recipient alone and the key the user saw (the Murmure
/// members spec). The pin lands first, as for an invitation.
#[wasm_bindgen_test]
async fn a_trusted_member_key_opens_the_direct_message_of_the_two() {
    let prompt = fetched_for_direct(6);
    let Purpose::Direct { channel_id } = prompt.purpose else {
        panic!("a direct message prompt")
    };
    let expected = vec![DirectMember {
        user_id: prompt.user_id,
        exchange_pub_key: FixedBytes::from_array([6; 32]),
    }];
    let Next::Proceed(LogicCommand::OpenDirectMessage { draft, .. }) =
        classify(prompt.clone(), Some(keys(6)), Role::Viewer, NOW)
    else {
        panic!("a pinned key asks again");
    };
    assert_eq!(draft.channel_id, channel_id);
    assert_eq!(draft.members, expected);

    let log = RefCell::new(Vec::new());
    confirm(
        &prompt,
        Role::Viewer,
        NOW,
        async |_, keys| {
            log.borrow_mut()
                .push(format!("pin {}", keys.exchange.as_array()[0]))
        },
        |cmd| {
            let LogicCommand::OpenDirectMessage { draft, .. } = cmd else {
                panic!("not a direct message: {cmd:?}");
            };
            assert_eq!(draft.members, expected);
            log.borrow_mut().push("dispatch".to_owned());
        },
    )
    .await;
    assert_eq!(log.into_inner(), ["pin 6", "dispatch"]);
}

/// An invitation into a channel names the channel and the member, with the
/// key the user saw. It asks first, as every share does.
#[wasm_bindgen_test]
fn a_trusted_key_invites_the_member_into_the_channel() {
    let channel_id = Id::<Channel>::mint();
    let prompt = TofuPrompt {
        purpose: Purpose::Channel { channel_id },
        ..fetched(7)
    };
    assert!(prompt.email().is_none(), "an invite by id shows no email");
    assert!(matches!(
        classify(prompt.clone(), None, Role::Editor, NOW),
        Next::Ask(_)
    ));
    let Next::Proceed(LogicCommand::InviteToChannel {
        channel_id: sent,
        invitee,
        ..
    }) = classify(prompt.clone(), Some(keys(7)), Role::Editor, NOW)
    else {
        panic!("a pinned key did not invite into the channel");
    };
    assert_eq!(sent, channel_id);
    assert_eq!(
        invitee,
        DirectMember {
            user_id: prompt.user_id,
            exchange_pub_key: FixedBytes::from_array([7; 32]),
        }
    );
}

/// The pin lands before the invitation leaves, under the recipient's
/// identity, and the invitation carries the pinned key (`CHROME-052`). A
/// pin that waits on a later turn still lands first.
#[wasm_bindgen_test]
async fn a_confirmation_pins_before_it_dispatches() {
    let prompt = fetched(4);
    let log = RefCell::new(Vec::new());
    confirm(
        &prompt,
        Role::Viewer,
        NOW,
        async |user, keys| {
            // The seal and the write each answer on a later turn.
            leptos::task::tick().await;
            log.borrow_mut().push(format!(
                "pin {:?} {}",
                user.as_bytes(),
                keys.exchange.as_array()[0]
            ))
        },
        |cmd| {
            let LogicCommand::Rest {
                cmd:
                    RestCommand::InviteToDocument {
                        role,
                        expect_exchange_pub_key,
                        ..
                    },
                ..
            } = cmd
            else {
                panic!("not an invitation: {cmd:?}");
            };
            assert_eq!(role, Role::Viewer);
            log.borrow_mut().push(format!(
                "dispatch {}",
                expect_exchange_pub_key.as_array()[0]
            ));
        },
    )
    .await;
    let pin = format!("pin {:?} 4", prompt.user_id.as_bytes());
    assert_eq!(log.into_inner(), vec![pin, "dispatch 4".to_owned()]);
}

/// A mounted prompt, its two signals, and the element to remove after.
struct Mounted {
    root: web_sys::Element,
    dialog: web_sys::HtmlDialogElement,
    prompt: RwSignal<Option<TofuPrompt>>,
    confirmed: RwSignal<Option<TofuPrompt>>,
}

/// Mount the modal with `prompt` pending, and wait for it to open.
async fn mount(prompt: TofuPrompt) -> Mounted {
    let root = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&root).unwrap();
    let target: web_sys::HtmlElement = root.clone().dyn_into().unwrap();
    let pending = RwSignal::new(Some(prompt));
    let confirmed = RwSignal::new(None);
    let handle = mount_to(target, move || {
        view! { <TofuDialog prompt=pending confirmed=confirmed /> }
    });
    handle.forget();
    leptos::task::tick().await;
    let dialog: web_sys::HtmlDialogElement = root
        .query_selector("dialog")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    assert!(dialog.open(), "the prompt opens the modal");
    Mounted {
        root,
        dialog,
        prompt: pending,
        confirmed,
    }
}

/// The element of `selector` inside the mounted modal.
fn find(m: &Mounted, selector: &str) -> web_sys::HtmlElement {
    m.root
        .query_selector(selector)
        .unwrap()
        .unwrap_or_else(|| panic!("no {selector}"))
        .dyn_into()
        .unwrap()
}

/// A future that resolves once the dialog's native `close` event fires.
fn closed(dialog: &web_sys::HtmlDialogElement) -> wasm_bindgen_futures::JsFuture {
    let dialog = dialog.clone();
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        dialog
            .add_event_listener_with_callback("close", &resolve)
            .unwrap();
    });
    wasm_bindgen_futures::JsFuture::from(promise)
}

/// The prompt states the limit of the protection, and its refusing action
/// comes before the confirming one, new key or changed (`CHROME-054`,
/// `CHROME-077`).
#[wasm_bindgen_test]
async fn the_prompt_states_its_limit_and_offers_refusal_first() {
    for contact in [KeyContact::New, KeyContact::Changed] {
        let m = mount(TofuPrompt {
            contact,
            ..fetched(2)
        })
        .await;
        let limit = find(&m, ".ambre-tofu-limit").text_content().unwrap();
        assert!(limit.contains("reduces to trusting the server"), "{limit}");
        assert!(limit.contains("out-of-band"), "{limit}");
        let actions = m
            .root
            .query_selector_all(".ambre-dialog-actions button")
            .unwrap();
        let first: web_sys::Element = actions.item(0).unwrap().dyn_into().unwrap();
        let last: web_sys::Element = actions.item(1).unwrap().dyn_into().unwrap();
        assert_eq!(
            first.class_name(),
            "ambre-tofu-cancel",
            "contact: {contact:?}"
        );
        assert_eq!(
            last.class_name(),
            "ambre-tofu-confirm",
            "contact: {contact:?}"
        );
        m.root.remove();
    }
}

/// `CHROME-138`: an invitation to an address no provider proved warns
/// that the address may be a squat. Its confirming action names the
/// address as unproven. A proven address shows no such warning.
#[wasm_bindgen_test]
async fn an_unproven_address_is_named_before_the_invitation_wraps() {
    let proven = mount(fetched(4)).await;
    assert!(
        proven
            .root
            .query_selector(".ambre-tofu-unproven")
            .unwrap()
            .is_none()
    );
    proven.root.remove();

    let mut prompt = fetched(4);
    if let Purpose::Invite { email_proof, .. } = &mut prompt.purpose {
        *email_proof = ambre_core::EmailProof::Asserted;
    }
    let m = mount(prompt).await;
    let warning = find(&m, ".ambre-tofu-unproven").text_content().unwrap();
    assert!(warning.contains("No provider has proven"), "{warning}");
    let confirm = find(&m, ".ambre-tofu-confirm").text_content().unwrap();
    assert_eq!(confirm, "Invite the unproven address");
    m.root.remove();
}

/// A prompt for a direct message names the member without an email, and
/// its confirming action opens a conversation rather than an invitation.
#[wasm_bindgen_test]
async fn a_prompt_for_a_direct_message_names_the_conversation() {
    let m = mount(fetched_for_direct(7)).await;
    assert!(
        m.root
            .query_selector(".ambre-tofu-email")
            .unwrap()
            .is_none()
    );
    let confirm = find(&m, ".ambre-tofu-confirm").text_content().unwrap();
    assert_eq!(confirm, "Confirm and message");
    m.root.remove();
}

/// Escape, the backdrop and the refusing action leave no decision behind
/// and confirm nothing. So nothing is pinned and nothing is sent
/// (`CHROME-055`, `CHROME-075`, `CHROME-076`).
#[wasm_bindgen_test]
async fn every_refusal_route_leaves_nothing_to_pin_or_send() {
    for route in ["escape", "backdrop", "cancel"] {
        let m = mount(fetched(3)).await;
        let shut = closed(&m.dialog);
        match route {
            // A headless browser drops a synthetic Escape; this is the
            // close the browser performs for it.
            "escape" => m.dialog.close(),
            "backdrop" => {
                let click = web_sys::MouseEvent::new("click").unwrap();
                m.dialog.dispatch_event(&click).unwrap();
            }
            _ => find(&m, ".ambre-tofu-cancel").click(),
        }
        shut.await.unwrap();
        leptos::task::tick().await;
        assert_eq!(m.prompt.get_untracked(), None, "{route} leaves a decision");
        assert_eq!(m.confirmed.get_untracked(), None, "{route} confirms");
        m.root.remove();
    }
}

/// The confirming action hands the prompt on and closes the modal.
#[wasm_bindgen_test]
async fn the_confirming_action_hands_the_prompt_to_the_relay() {
    let prompt = fetched(5);
    let m = mount(prompt.clone()).await;
    let shut = closed(&m.dialog);
    find(&m, ".ambre-tofu-confirm").click();
    shut.await.unwrap();
    assert_eq!(m.confirmed.get_untracked(), Some(prompt));
    assert_eq!(m.prompt.get_untracked(), None);
    m.root.remove();
}

/// `CHROME-691`: the copy action writes the whole fingerprint to the
/// clipboard, and decides nothing.
#[wasm_bindgen_test]
async fn the_copy_action_writes_the_fingerprint_and_decides_nothing() {
    let prompt = fetched(5);
    let m = mount(prompt.clone()).await;
    let clipboard = web_sys::window().unwrap().navigator().clipboard();
    // The write itself needs a user activation, which no script gives.
    let stub = js_sys::Function::new_with_args(
        "clipboard",
        "clipboard.writeText = (text) => { clipboard.copied = text; return Promise.resolve(); };",
    );
    stub.call1(&wasm_bindgen::JsValue::NULL, &clipboard)
        .unwrap();
    find(&m, ".ambre-tofu-copy").click();
    let copied = js_sys::Reflect::get(&clipboard, &"copied".into()).unwrap();
    js_sys::Reflect::delete_property(&clipboard, &"writeText".into()).unwrap();
    assert_eq!(
        copied.as_string().as_deref(),
        Some(prompt.fingerprint.as_str())
    );
    assert!(m.dialog.open(), "the prompt still waits");
    assert_eq!(m.confirmed.get_untracked(), None);
    m.root.remove();
}
