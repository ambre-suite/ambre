// ambre-app/src/keys_gate.rs
// ============================================================================
// The keys gate of the home screen (`ambre-spec-launcher.md` section 1.6).
//
// A provider sign-in vouches for who the person is, and opens no key. The home
// screen then shows one of two faces before the list. An account that holds
// its keys sees a passphrase field that opens them (`CHROME-097`). An account
// that owes them sees the setup that creates them (`CHROME-098`). A later
// refusal for a setup still owed brings the setup back over the list. The
// unlock face links to the recovery form, the one way in after a forgotten
// passphrase (`CHROME-133`).
//
// The passphrase lives in the field alone. It is read once, at submission,
// into a `Confidential`, and the field is emptied in the same step. No signal,
// store or log line of this thread holds it afterwards (`CHROME-100`). The words of a
// refusal, the worker's or the field's own, sit in one alert line, which a
// screen reader announces when it changes (`CHROME-131`).
//
// Each face names the account the provider vouched for, so the setup asks for
// no name or address the provider gave (`CHROME-144`). Each face offers a
// sign-out, for a person who signed in with the wrong account (`CHROME-142`).
// ============================================================================

use ambre_bus::KeySetup;

/// The face a provider account shows before its list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum KeysFace {
    /// The account holds its keys: a passphrase opens them (`CHROME-097`).
    Unlock,
    /// The account owes its keys: the setup creates them (`CHROME-098`).
    SetUp,
}

impl KeysFace {
    /// The face a provider sign-in calls for, by whether the relay stores the
    /// account's keys.
    pub(crate) fn after_sign_in(keys: KeySetup) -> Self {
        match keys {
            KeySetup::Stored => Self::Unlock,
            KeySetup::Absent => Self::SetUp,
        }
    }
}

/// What the page knows of the way the person arrives, before a session holds
/// (`ambre-spec-launcher.md` section 2, the failures of a sign-in).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Arrival {
    /// The boot asked for the kept session or signed a development name in,
    /// and no answer came yet: the placeholder stands (`CHROME-563`).
    Waiting,
    /// The page booted on a provider return, which the Sync worker exchanges
    /// (`CHROME-096`).
    Returning,
    /// No session: the sign-in panel, with no notice.
    SignedOut,
    /// The tab dropped a provider return, or the return carried an error
    /// (`CHROME-560`).
    Unfinished,
    /// The relay refused the kept session at boot (`CHROME-561`).
    Ended,
    /// The relay was out of reach at boot (`CHROME-562`).
    Unreachable,
    /// A sign-in from the panel, or the development name of the boot, failed
    /// for `cause` (`CHROME-589`).
    Failed(ambre_bus::AuthFailure),
}

impl Arrival {
    /// The arrival once a sign-in with no face shown is refused for `cause`.
    /// A refused provider return did not finish. Any other refused sign-in
    /// names its failure on the panel, which redraws its control idle
    /// (`CHROME-589`). A relay out of reach keeps its own face.
    pub(crate) const fn refused(self, cause: ambre_bus::AuthFailure) -> Self {
        match self {
            Self::Returning => Self::Unfinished,
            Self::Unreachable => Self::Unreachable,
            Self::Waiting | Self::SignedOut | Self::Unfinished | Self::Ended | Self::Failed(_) => {
                Self::Failed(cause)
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) use view::{GateRefusal, KeysGate, SetupStep, keys_gate_view, step};

#[cfg(target_arch = "wasm32")]
mod view {
    use super::KeysFace;
    use crate::before_home::{Entry, GATE_ALERT, SecretField, Validity, passphrase_field};
    use ambre_bus::{AuthFailure, RestCommand};
    use ambre_chrome::PassphraseIntent;
    use ambre_chrome::Show;
    use ambre_core::{Confidential, DisplayName, Email, Passphrase, Validated};
    use ambre_logic::app::LogicCommand;
    use leptos::html;
    use leptos::prelude::*;

    /// Why the gate keeps the person on its face.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub(crate) enum GateRefusal {
        /// The field held nothing to send, or a confirmation that differs.
        Typed(ambre_chrome::PassphraseRefusal),
        /// The Sync worker refused the unlock or the setup: a wrong passphrase,
        /// or a weak one with its reason (`ZK-036`).
        Worker(AuthFailure),
    }

    /// Who the provider signed in: the name and the address it gave
    /// (`CHROME-144`).
    #[derive(Clone, PartialEq, Eq, Debug)]
    pub(crate) struct GateIdentity {
        pub(crate) display_name: Validated<DisplayName>,
        pub(crate) email: Email,
    }

    /// The state of the gate: the face it shows, the account it names and the
    /// last refusal. It holds no passphrase, by construction (`CHROME-100`).
    #[derive(Clone, Copy)]
    pub(crate) struct KeysGate {
        /// `None` while no provider account waits on its keys.
        pub(crate) face: RwSignal<Option<KeysFace>>,
        /// The account the provider signed in, once it answered.
        pub(crate) identity: RwSignal<Option<GateIdentity>>,
        /// The words the alert line shows, or `None` for a quiet line.
        pub(crate) refusal: RwSignal<Option<GateRefusal>>,
        /// What the page knows of the boot, which the sign-in panel says.
        pub(crate) arrival: RwSignal<super::Arrival>,
    }

    impl KeysGate {
        /// A gate that shows no face.
        pub(crate) fn new() -> Self {
            Self {
                face: RwSignal::new(None),
                identity: RwSignal::new(None),
                refusal: RwSignal::new(None),
                arrival: RwSignal::new(super::Arrival::Waiting),
            }
        }

        /// Name on each face the account the provider signed in.
        pub(crate) fn identify(self, display_name: Validated<DisplayName>, email: Email) {
            self.identity.set(Some(GateIdentity {
                display_name,
                email,
            }));
        }

        /// Close the gate: the session is ready, and the list shows.
        pub(crate) fn open(self) {
            self.face.set(None);
            self.identity.set(None);
            self.refusal.set(None);
        }
    }

    /// Whether a submission waits on the worker's answer.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Submission {
        /// Nothing sent, or the last one answered with a refusal.
        Idle,
        /// Sent, and no refusal came back yet.
        Sent,
    }

    /// Read a field once and empty it, so its text outlives the submission
    /// nowhere on this thread (`CHROME-100`).
    fn take_field(field: NodeRef<html::Input>) -> Confidential<Passphrase> {
        let Some(input) = field.get_untracked() else {
            return Confidential::<Passphrase>::new(String::new());
        };
        let typed = Confidential::<Passphrase>::new(input.value());
        input.set_value("");
        typed
    }

    /// The account the provider signed in, and the way out of a wrong one
    /// (`CHROME-142`, `CHROME-144`). The address sits in a read-only field
    /// marked as the user name, so a password manager files the passphrase
    /// under it. The field sends nothing (`CHROME-566`).
    fn who(gate: KeysGate, to_logic: crate::outbox::ShellOutbox) -> impl IntoView {
        let leaving = RwSignal::new(Submission::Idle);
        let sign_out = move |_| {
            if leaving.get_untracked() == Submission::Sent {
                return;
            }
            // A refused sign-out leaves the link live (`BUS-018`).
            let sent = to_logic.send(LogicCommand::Rest {
                id: ambre_bus::next_request(),
                cmd: RestCommand::Logout,
            });
            if sent.accepted() {
                leaving.set(Submission::Sent);
            }
        };
        view! {
            <div class="ambre-who">
                {move || gate.identity.get().map(|identity| {
                    let name = identity.display_name.clone();
                    view! {
                        <ambre_chrome::Avatar
                            name=name.clone()
                            color=ambre_core::Rgb::from_channels(0xc9, 0xa2, 0x27)
                        />
                        <span class="ambre-who-text ambre-keys-identity">
                            <b class="ambre-keys-name">{name.into_string()}</b>
                            <input
                                class="ambre-keys-email"
                                type="email"
                                name="username"
                                autocomplete="username"
                                readonly=true
                                aria-label=ambre_chrome::commands::tr!("Account address", "Adresse du compte")
                                value=identity.email.as_str().to_owned()
                            />
                        </span>
                    }
                })}
                <button
                    type="button"
                    class="ambre-link ambre-sign-out"
                    disabled=move || leaving.get() == Submission::Sent
                    on:click=sign_out
                >
                    {move || if leaving.get() == Submission::Sent {
                        ambre_chrome::commands::tr!("Signing out...", "D\u{e9}connexion...")
                    } else {
                        ambre_chrome::commands::tr!("Not you? Sign out", "Pas vous\u{a0}? Se d\u{e9}connecter")
                    }}
                </button>
            </div>
        }
    }

    /// The step of the setup, and the step that follows (`CHROME-549`).
    pub(crate) fn step(n: SetupStep) -> impl IntoView {
        let (second, words) = match n {
            SetupStep::Passphrase => (
                "",
                ambre_chrome::commands::tr!(
                    "Step 1 of 2. Next: your recovery words.",
                    "\u{c9}tape 1 sur 2. Ensuite\u{a0}: vos mots de r\u{e9}cup\u{e9}ration."
                ),
            ),
            SetupStep::Words => (
                "on",
                ambre_chrome::commands::tr!(
                    "Step 2 of 2. Last step.",
                    "\u{c9}tape 2 sur 2. Derni\u{e8}re \u{e9}tape."
                ),
            ),
        };
        view! {
            <div class="ambre-step">
                <span class="ambre-step-dots" aria-hidden="true"><i class="on"></i><i class=second></i></span>
                <span class="ambre-step-text">{words}</span>
            </div>
        }
    }

    /// The step a face of the setup shows.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub(crate) enum SetupStep {
        /// The first passphrase.
        Passphrase,
        /// The recovery words, and their check.
        Words,
    }

    /// The face the gate shows, or nothing while no account waits on its keys.
    /// `keys` opens the recovery form over the gate (`CHROME-133`).
    pub(crate) fn keys_gate_view(
        gate: KeysGate,
        keys: crate::account::KeysSignals,
        to_logic: crate::outbox::ShellOutbox,
    ) -> impl IntoView {
        move || {
            let face = gate.face.get()?;
            // Every word redraws in a language picked at the foot.
            let _ = ambre_chrome::language();
            let first = NodeRef::<html::Input>::new();
            let second = NodeRef::<html::Input>::new();
            let submission = RwSignal::new(Submission::Idle);
            let to_logic_who = to_logic.clone();
            let to_logic = to_logic.clone();
            // A `Callback` is `Copy`, so the Enter key of either field and the
            // button each hold it.
            let submit = Callback::new(move |()| {
                if submission.get_untracked() == Submission::Sent
                    && gate.refusal.get_untracked().is_none()
                {
                    return;
                }
                let typed = take_field(first);
                let confirmed = take_field(second);
                let intent = match face {
                    KeysFace::Unlock => PassphraseIntent::Open,
                    KeysFace::SetUp => PassphraseIntent::Seal,
                };
                if let Err(refusal) = ambre_chrome::vet_passphrase(&typed, &confirmed, intent) {
                    gate.refusal.set(Some(GateRefusal::Typed(refusal)));
                    return;
                }
                let cmd = match face {
                    KeysFace::Unlock => RestCommand::Unlock { passphrase: typed },
                    KeysFace::SetUp => RestCommand::SetUpKeys { passphrase: typed },
                };
                // A refused send leaves the face live, to try again (`BUS-018`).
                let sent = to_logic.send(LogicCommand::Rest {
                    id: ambre_bus::next_request(),
                    cmd,
                });
                if sent.accepted() {
                    gate.refusal.set(None);
                    submission.set(Submission::Sent);
                }
            });
            let waiting =
                move || submission.get() == Submission::Sent && gate.refusal.get().is_none();
            let entry = Signal::derive(move || {
                if waiting() {
                    Entry::Locked
                } else {
                    Entry::Open
                }
            });
            let validity = Signal::derive(move || match gate.refusal.get() {
                Some(_) => Validity::Invalid,
                None => Validity::Valid,
            });
            // The second field holds what the first does: only the first
            // marks itself.
            let quiet = Signal::derive(|| Validity::Valid);
            // A refusal names the passphrase: the focus returns to its empty
            // field (`CHROME-559`).
            Effect::new(move |_| {
                if gate.refusal.get().is_some()
                    && let Some(input) = first.get_untracked()
                {
                    let _ = input.focus();
                }
            });
            let (heading, lede, action, busy) = match face {
                KeysFace::Unlock => (
                    ambre_chrome::commands::tr!(
                        "Unlock your account",
                        "D\u{e9}verrouillez votre compte"
                    ),
                    ambre_chrome::commands::tr!(
                        "Type your passphrase. It opens your keys on this device, and never leaves it.",
                        "Saisissez votre phrase de passe. Elle ouvre vos cl\u{e9}s sur cet appareil, et ne le quitte jamais."
                    ),
                    ambre_chrome::commands::tr!("Unlock", "D\u{e9}verrouiller"),
                    ambre_chrome::commands::tr!("Unlocking...", "D\u{e9}verrouillage..."),
                ),
                KeysFace::SetUp => (
                    ambre_chrome::commands::tr!(
                        "Choose your passphrase",
                        "Choisissez votre phrase de passe"
                    ),
                    ambre_chrome::commands::tr!(
                        "It opens your account on each new device. Nobody can reset it, Ambre included: your recovery words, shown next, are the only other way in.",
                        "Elle ouvre votre compte sur chaque nouvel appareil. Personne ne peut la r\u{e9}initialiser, Ambre compris\u{a0}: vos mots de r\u{e9}cup\u{e9}ration, affich\u{e9}s ensuite, sont le seul autre moyen d'entrer."
                    ),
                    ambre_chrome::commands::tr!("Continue", "Continuer"),
                    ambre_chrome::commands::tr!(
                        "Sealing your keys...",
                        "Scellement de vos cl\u{e9}s..."
                    ),
                ),
            };
            let (field, again) = match face {
                KeysFace::Unlock => (SecretField::Unlock, None),
                KeysFace::SetUp => (SecretField::SetUp, Some(SecretField::SetUpAgain)),
            };
            Some(crate::before_home::frame(
                crate::before_home::CardWidth::Narrow,
                view! {
                    <div class="ambre-face ambre-keys">
                        {crate::before_home::brand()}
                        {who(gate, to_logic_who)}
                        <Show when=move || face == KeysFace::SetUp>
                            {step(SetupStep::Passphrase)}
                        </Show>
                        <h1>{heading}</h1>
                        <p class="ambre-lede">{lede}</p>
                        {passphrase_field(field, first, validity, entry, submit)}
                        {again.map(|again| passphrase_field(again, second, quiet, entry, submit))}
                        <Show when=move || face == KeysFace::SetUp>
                            <p class="ambre-hint">{ambre_chrome::commands::tr!(
                                "Four or more random words resist a guess. Ambre checks the strength on this device when you continue.",
                                "Quatre mots al\u{e9}atoires ou plus r\u{e9}sistent \u{e0} une tentative. Ambre v\u{e9}rifie la solidit\u{e9} sur cet appareil quand vous continuez."
                            )}</p>
                        </Show>
                        <p id=GATE_ALERT.as_str() class="ambre-alert ambre-keys-refusal" role="alert">
                            {move || match gate.refusal.get() {
                                None => String::new(),
                                Some(GateRefusal::Typed(refusal)) => refusal.message().to_owned(),
                                Some(GateRefusal::Worker(cause)) => ambre_chrome::commands::failure::auth(&cause),
                            }}
                        </p>
                        // The wait names itself on the action (`CHROME-558`).
                        <button
                            class="ambre-btn ambre-btn-primary ambre-btn-wide ambre-signin-btn"
                            class:busy=waiting
                            disabled=waiting
                            on:click=move |_| submit.run(())
                        >
                            {move || if waiting() {
                                view! { <span class="ambre-spin" aria-hidden="true"></span>{busy} }.into_any()
                            } else {
                                action.into_any()
                            }}
                        </button>
                        <Show when=move || waiting() && face == KeysFace::Unlock>
                            <p class="ambre-hint ambre-keys-slow" role="status">{ambre_chrome::commands::tr!(
                                "This takes a second or two. The key is slow to derive on purpose, so a guess is slow too.",
                                "Cela prend une seconde ou deux. La cl\u{e9} est lente \u{e0} d\u{e9}river \u{e0} dessein, et une tentative l'est donc aussi."
                            )}</p>
                        </Show>
                        // The words open the account under a new passphrase. The
                        // form covers the gate, which shows again once it closes.
                        <Show when=move || face == KeysFace::Unlock>
                            <button
                                type="button"
                                class="ambre-link ambre-keys-recover"
                                on:click=move |_| keys.open(crate::account::KeysFace::Recover)
                            >
                                {ambre_chrome::commands::tr!("Forgot your passphrase? Use your recovery words", "Phrase de passe oubli\u{e9}e\u{a0}? Utilisez vos mots de r\u{e9}cup\u{e9}ration")}
                            </button>
                        </Show>
                    </div>
                },
            ))
        }
    }

    // -- Tests (wasm tier) ---------------------------------------------------
    // The gate is DOM: these mount it in headless Chrome and drive it through
    // `web-sys` (`just test-wasm`).
    /// The unit tests of this module.
    #[cfg(test)]
    mod tests;
}
