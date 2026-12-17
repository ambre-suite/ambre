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
/// The request waits until the pin is durable, so no crash between the two
/// sends a request whose pin the device forgot (`CHROME-052`). `now` dates
/// the request.
#[cfg(target_arch = "wasm32")]
pub(crate) async fn confirm(
    prompt: &TofuPrompt,
    role: Role,
    now: Instant<Authored>,
    pin: impl AsyncFnOnce(Id<User>, &RecipientKeys),
    dispatch: impl FnOnce(LogicCommand),
) {
    pin(prompt.user_id, &prompt.keys).await;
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

/// The unit tests of this module.
#[cfg(test)]
// The prompt is mounted in a page, so these tests need the browser.
#[cfg(target_arch = "wasm32")]
#[path = "tofu_tests.rs"]
mod tests;
