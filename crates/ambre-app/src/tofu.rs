// ambre-app/src/tofu.rs
// The recipient's key, compared and confirmed before a share
// (`ambre-spec-key-verification.md`). The classification, the confirmation
// and the prompt live here. This file alone builds the second phase of an
// invitation and the request of a direct message, so every route to either
// passes a decision.

use ambre_bus::{Authored, DirectMember, Instant, RecipientKeys, RestCommand, Role};
#[cfg(target_arch = "wasm32")]
use ambre_chrome::Dialog;
use ambre_core::id::{Channel, Document, Id, User};
use ambre_logic::app::LogicCommand;
use ambre_murmure::message::DirectMessageDraft;
#[cfg(target_arch = "wasm32")]
use leptos::prelude::*;

/// What a confirmed key is for.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Purpose {
    /// An invitation to a document, sent to the recipient's email.
    Invite {
        document_id: Id<Document>,
        email: ambre_bus::Email,
        /// Whether a provider proved `email`. An asserted address may belong
        /// to whoever set up the account first (`CHROME-138`).
        email_proof: ambre_core::EmailProof,
    },
    /// The direct message of this user and the recipient alone (the Murmure
    /// members spec). `channel_id` names the request.
    Direct { channel_id: Id<Channel> },
    /// An invitation of a space member into an open channel, by id (the
    /// Murmure channels spec). The invitee joins as an editor.
    Channel { channel_id: Id<Channel> },
}

/// A pending trust decision. Built by the switchboard from a fetched
/// key, once that key has been compared with the pinned one.
///
/// Only the states that interrupt the user become a prompt. That is a **new**
/// key ([`KeyContact::New`], the first contact) or a **changed** key
/// ([`KeyContact::Changed`], a divergence from the pin). A **trusted** key
/// never does: the relay proceeds straight to what the key is for.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct TofuPrompt {
    /// What the key is for.
    pub(crate) purpose: Purpose,
    /// The recipient, under whose identity the pin is filed.
    pub(crate) user_id: Id<User>,
    /// The recipient's display name, shown in the prompt. `None` when the
    /// relay named no one, and the prompt reads "This member".
    pub(crate) display_name: Option<ambre_core::Validated<ambre_core::DisplayName>>,
    /// The two keys the server just returned, both pinned on confirmation.
    /// The exchange key travels beside the request, so Sync wraps only if it
    /// still matches. The signing key is the one the fingerprint covers and
    /// the invite binds (`CHROME-141`).
    pub(crate) keys: RecipientKeys,
    /// Preformatted fingerprint (`ambre_crypto::fingerprint`); displayed verbatim.
    pub(crate) fingerprint: ambre_core::Opaque<ambre_core::KeyFingerprints>,
    /// Whether the key is a first contact or diverges from the pin.
    pub(crate) contact: KeyContact,
}

/// How a fetched key that interrupts the user relates to the pin.
///
/// The two states select different words and a warning, so they are an
/// `enum`. A swap of the two would hide a substituted key behind the prompt
/// of a first contact.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum KeyContact {
    /// No key is pinned for the recipient: the first contact.
    New,
    /// A key is pinned, and the fetched one differs from it.
    Changed,
}

impl TofuPrompt {
    /// Whether the prompt invites an address no provider proved. The modal
    /// then warns that the address may be a squat before any key is wrapped
    /// (`CHROME-138`).
    #[cfg(any(test, target_arch = "wasm32"))]
    pub(crate) fn unproven(&self) -> bool {
        matches!(
            self.purpose,
            Purpose::Invite {
                email_proof: ambre_core::EmailProof::Asserted,
                ..
            }
        )
    }

    /// The email the prompt shows under the name, for an invitation alone.
    #[cfg(target_arch = "wasm32")]
    fn email(&self) -> Option<&ambre_bus::Email> {
        match &self.purpose {
            Purpose::Invite { email, .. } => Some(email),
            Purpose::Direct { .. } | Purpose::Channel { .. } => None,
        }
    }
}

/// What a fetched key leads to.
#[derive(Debug)]
pub(crate) enum Next {
    /// The pinned key came back: the request goes out with no prompt.
    Proceed(LogicCommand),
    /// A new or a changed key: the user decides before anything is sent.
    Ask(TofuPrompt),
}

/// Classify the fetched keys against the pin (`CHROME-050`, `CHROME-051`).
/// Both keys must equal the pinned pair: another signing key beside the
/// pinned exchange key is a change too (`CHROME-141`).
/// `role` is the one an invitation grants; a direct message ignores it.
/// `now` dates the request a trusted key sends, and nothing else.
pub(crate) fn classify(
    prompt: TofuPrompt,
    pinned: Option<RecipientKeys>,
    role: Role,
    now: Instant<Authored>,
) -> Next {
    match pinned {
        Some(keys) if keys == prompt.keys => Next::Proceed(request(&prompt, role, now)),
        Some(_) => Next::Ask(TofuPrompt {
            contact: KeyContact::Changed,
            ..prompt
        }),
        None => Next::Ask(TofuPrompt {
            contact: KeyContact::New,
            ..prompt
        }),
    }
}

/// Pin the confirmed key, then dispatch the request that carries it
/// (`CHROME-052`). The pin is filed under the recipient's identity alone.
/// `now` dates the request.
#[cfg(target_arch = "wasm32")]
pub(crate) fn confirm(
    prompt: &TofuPrompt,
    role: Role,
    now: Instant<Authored>,
    pin: impl FnOnce(Id<User>, &RecipientKeys),
    dispatch: impl FnOnce(LogicCommand),
) {
    pin(prompt.user_id, &prompt.keys);
    dispatch(request(prompt, role, now));
}

/// The request the key is for, carrying the key the user saw so Sync can
/// refuse a substitution (`CHROME-047`). Private: [`classify`] and
/// [`confirm`] are the only routes to it.
///
/// It names the user the key came with, and the instant `now` it leaves. The
/// Logic thread cannot read that instant for itself, and the caller reads the
/// clock, so the decision runs on the host.
fn request(prompt: &TofuPrompt, role: Role, now: Instant<Authored>) -> LogicCommand {
    match &prompt.purpose {
        Purpose::Invite {
            document_id, email, ..
        } => LogicCommand::Rest {
            id: ambre_bus::next_request(),
            cmd: RestCommand::InviteToDocument {
                document_id: *document_id,
                invitee_email: Some(email.clone()),
                invitee: prompt.user_id,
                role,
                expect_exchange_pub_key: prompt.keys.exchange,
                now,
            },
        },
        Purpose::Direct { channel_id } => LogicCommand::OpenDirectMessage {
            draft: DirectMessageDraft {
                channel_id: *channel_id,
                members: vec![DirectMember {
                    user_id: prompt.user_id,
                    exchange_pub_key: prompt.keys.exchange,
                }],
            },
            now,
        },
        Purpose::Channel { channel_id } => LogicCommand::InviteToChannel {
            id: ambre_bus::next_request(),
            channel_id: *channel_id,
            invitee: DirectMember {
                user_id: prompt.user_id,
                exchange_pub_key: prompt.keys.exchange,
            },
            now,
        },
    }
}

/// The key verification modal. A modal, never a toast: a possible
/// substitution must not dismiss itself. Escape, the backdrop and the refusing
/// action clear `prompt` and leave `confirmed` alone. The confirming action
/// hands the prompt to `confirmed`, for the relay to pin and dispatch.
#[cfg(target_arch = "wasm32")]
#[component]
pub(crate) fn TofuDialog(
    /// The decision waiting for the user, or `None`.
    prompt: RwSignal<Option<TofuPrompt>>,
    /// Set to the prompt the user confirmed. The relay takes it from here.
    confirmed: RwSignal<Option<TofuPrompt>>,
) -> impl IntoView {
    // The modal mirrors the prompt; a native close clears it.
    let open = RwSignal::new(ambre_chrome::Openness::Closed);
    Effect::new(move |_| {
        open.set(<ambre_chrome::Openness as ambre_core::Flag>::from_bool(
            prompt.get().is_some(),
        ))
    });
    let on_close = Callback::new(move |()| prompt.set(None));

    view! {
        <Dialog
            open=open
            on_close=on_close
            class={ambre_core::StaticKey::<ambre_core::CssClasses>::new("ambre-tofu")}
        >
            {move || {
                prompt
                    .get()
                    .map(|p| {
                        let contact = p.contact;
                        let direct = matches!(p.purpose, Purpose::Direct { .. });
                        let unproven = p.unproven();
                        // The address leaves its type only at the text node.
                        let email = p.email().map(ToString::to_string);
                        let fp_copy = p.fingerprint.clone();
                        let confirm_p = p.clone();
                        view! {
                            <div class="ambre-tofu-panel">
                                <h2>
                                    {match contact {
                                        KeyContact::Changed => ambre_chrome::commands::tr!("Recipient key changed", "La cl\u{e9} du destinataire a chang\u{e9}"),
                                        KeyContact::New => ambre_chrome::commands::tr!("Verify recipient key", "V\u{e9}rifier la cl\u{e9} du destinataire"),
                                    }}
                                </h2>
                                <p class="ambre-tofu-who">
                                    <span class="ambre-tofu-name">{p.display_name.as_ref().map_or("This member", ambre_core::Validated::as_str).to_owned()}</span>
                                    {email
                                        .map(|email| {
                                            view! { <span class="ambre-tofu-email">{email}</span> }
                                        })}
                                </p>
                                {unproven
                                    .then(|| {
                                        view! {
                                            <p class="ambre-tofu-warning ambre-tofu-unproven" role="alert">
                                                {ambre_chrome::commands::tr!(
                                                "No provider has proven this address. Whoever set up \
                                                 the account first holds it, and may not be the person \
                                                 you mean. Compare the fingerprint with them before you \
                                                 invite.",
                                                    "Aucun fournisseur n'a prouv\u{e9} cette adresse. Celui qui a cr\u{e9}\u{e9} le compte en premier la d\u{e9}tient, et ce n'est peut-\u{ea}tre pas la personne que vous pensez. Comparez l'empreinte avec elle avant d'inviter."
                                                )}
                                            </p>
                                        }
                                    })}
                                {(contact == KeyContact::Changed)
                                    .then(|| {
                                        view! {
                                            <p class="ambre-tofu-warning" role="alert">
                                                {ambre_chrome::commands::tr!(
                                                "This user's key differs from the one you trusted before. \
                                                 A legitimate cause exists (they reinstalled and lost their \
                                                 keys), but a compromised server can also substitute keys. \
                                                 Re-verify out of band before proceeding.",
                                                    "La cl\u{e9} de cette personne diff\u{e8}re de celle \u{e0} laquelle vous faisiez confiance. Une cause l\u{e9}gitime existe (elle a r\u{e9}install\u{e9} et perdu ses cl\u{e9}s), mais un serveur compromis peut aussi substituer des cl\u{e9}s. Rev\u{e9}rifiez hors bande avant de continuer."
                                                )}
                                            </p>
                                        }
                                    })}
                                <p class="ambre-tofu-fingerprint">{p.fingerprint.as_str().to_owned()}</p>
                                <button
                                    r#type="button"
                                    class="ambre-tofu-copy"
                                    on:click=move |_| {
                                        if let Some(win) = web_sys::window() {
                                            let _ = win.navigator().clipboard().write_text(fp_copy.as_str());
                                        }
                                    }
                                >
                                    {ambre_chrome::commands::tr!("Copy fingerprint", "Copier l'empreinte")}
                                </button>
                                <p class="ambre-tofu-limit">
                                    {ambre_chrome::commands::tr!(
                                    "Without out-of-band verification (in person, phone, SMS), this \
                                     protection reduces to trusting the server. Compare this fingerprint \
                                     with the recipient over a channel the server does not control.",
                                        "Sans v\u{e9}rification hors bande (en personne, par t\u{e9}l\u{e9}phone, par SMS), cette protection se r\u{e9}duit \u{e0} faire confiance au serveur. Comparez cette empreinte avec le destinataire par un canal que le serveur ne contr\u{f4}le pas."
                                    )}
                                </p>
                                <div class="ambre-dialog-actions">
                                    // Refusal comes first: it pins nothing
                                    // and sends nothing.
                                    <button
                                        r#type="button"
                                        class="ambre-tofu-cancel"
                                        on:click=move |_| prompt.set(None)
                                    >
                                        {ambre_chrome::commands::tr!("Cancel", "Annuler")}
                                    </button>
                                    <button
                                        r#type="button"
                                        class="ambre-tofu-confirm"
                                        on:click=move |_| {
                                            confirmed.set(Some(confirm_p.clone()));
                                            prompt.set(None);
                                        }
                                    >
                                        {match (contact, direct) {
                                            (KeyContact::Changed, false) => ambre_chrome::commands::tr!("Re-pin and invite", "R\u{e9}\u{e9}pingler et inviter"),
                                            (KeyContact::New, false) if unproven => {
                                                ambre_chrome::commands::tr!("Invite the unproven address", "Inviter l'adresse non prouv\u{e9}e")
                                            }
                                            (KeyContact::New, false) => ambre_chrome::commands::tr!("Confirm and invite", "Confirmer et inviter"),
                                            (KeyContact::Changed, true) => ambre_chrome::commands::tr!("Re-pin and message", "R\u{e9}\u{e9}pingler et \u{e9}crire"),
                                            (KeyContact::New, true) => ambre_chrome::commands::tr!("Confirm and message", "Confirmer et \u{e9}crire"),
                                        }}
                                    </button>
                                </div>
                            </div>
                        }
                    })
            }}
        </Dialog>
    }
}

#[cfg(test)]
// The prompt is mounted in a page, so these tests need the browser.
#[cfg(target_arch = "wasm32")]
mod tests {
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
            fingerprint: ambre_core::Opaque::<ambre_core::KeyFingerprints>::new(
                "ABCD EFGH".to_owned(),
            ),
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
    fn a_trusted_member_key_opens_the_direct_message_of_the_two() {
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
            |_, keys| {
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
        );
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
    /// identity, and the invitation carries the pinned key (`CHROME-052`).
    #[wasm_bindgen_test]
    fn a_confirmation_pins_before_it_dispatches() {
        let prompt = fetched(4);
        let log = RefCell::new(Vec::new());
        confirm(
            &prompt,
            Role::Viewer,
            NOW,
            |user, keys| {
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
        );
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
}
