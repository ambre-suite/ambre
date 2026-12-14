// ambre-app/src/before_home.rs
// ============================================================================
// The screens before the home (`ambre-spec-launcher.md` section 2, the
// screens before the home; `research/mockups/signin.html`).
//
// No session exists yet, so each face shows one panel under the Ambre mark,
// and no header (`CHROME-545`). On a desktop the panel is a card in the middle
// of the page; on a phone it fills the screen. The foot of each panel offers
// a language picker (`CHROME-570`).
//
// The sign-in panel says what the page knows of the boot. A kept session
// still renewing shows the placeholder (`CHROME-563`). A dropped return and an
// ended session each say so (`CHROME-560`, `CHROME-561`). A relay out of reach
// replaces the provider control (`CHROME-562`).
//
// A passphrase field carries a visible label, a Show control and a Caps Lock
// line (`CHROME-550` to `CHROME-552`). The page reads it at the submission
// alone (`CHROME-557`). The Show control flips the type of the field. The Caps
// Lock line reads the state of the key, never the text.
//
// A language picked here writes the boot hint, which outlives the round trip
// to the provider. It also writes a pick record in the storage of the tab.
// Once the session holds, the pick joins the settings as one change
// (`CHROME-571`, `SETTINGS-064`). A hint the client wrote back joins nothing.
// ============================================================================

use ambre_bus::RestCommand;
use ambre_chrome::Show;
use ambre_chrome::commands::{Locale, tr};
use ambre_core::{ElementIds, StaticKey};
use ambre_logic::app::LogicCommand;
use leptos::html;
use leptos::prelude::*;
use leptos_icons::Icon;

use crate::keys_gate::Arrival;
use crate::landing::SignInMode;
use crate::outbox::ShellOutbox;

/// The mark and the word Ambre, at the head of each panel.
pub(crate) fn brand() -> impl IntoView {
    view! {
        <div class="ambre-brand"><span class="ambre-mark" aria-hidden="true"></span>"Ambre"</div>
    }
}

/// The line on what the relay reads (`CHROME-547`).
fn guarantee() -> impl IntoView {
    view! {
        <div class="ambre-zk">
            <Icon icon=icondata::LuLock />
            <span>{tr!(
                "Your documents are encrypted on your devices. The server stores them and can read none of them, and it never receives your passphrase.",
                "Vos documents sont chiffr\u{e9}s sur vos appareils. Le serveur les stocke et ne peut en lire aucun, et il ne re\u{e7}oit jamais votre phrase de passe."
            )}</span>
        </div>
    }
}

/// The width of the card on a desktop.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum CardWidth {
    /// The card of a sign-in, an unlock or a setup.
    Narrow,
    /// The card of the recovery form, which holds the 24 words.
    Wide,
}

/// One face before the home: the card in the middle, and the language picker
/// at its foot (`CHROME-545`, `CHROME-570`).
pub(crate) fn frame(width: CardWidth, face: impl IntoView + 'static) -> impl IntoView {
    let card = match width {
        CardWidth::Narrow => "ambre-card",
        CardWidth::Wide => "ambre-card ambre-card-wide",
    };
    view! {
        <div class="ambre-before">
            <main class="ambre-before-mid"><div class=card>{face}</div></main>
            <footer class="ambre-before-foot">{language_foot()}</footer>
        </div>
    }
}

/// A face that waits, with no card and no picker: the boot and the return.
fn waiting_frame(face: impl IntoView + 'static) -> impl IntoView {
    view! {
        <div class="ambre-before">
            <main class="ambre-before-mid">{face}</main>
        </div>
    }
}

/// The language picker at the foot of a panel (`CHROME-570`). A first visit
/// shows the language of the browser (`SETTINGS-033`).
fn language_foot() -> impl IntoView {
    // A native select, as the mockup draws it: the label names it, and the
    // browser carries its value and its keyboard.
    let pick = |ev: leptos::ev::Event| {
        let picked = event_target_value(&ev);
        if let Some(locale) = Locale::ALL
            .into_iter()
            .find(|locale| ambre_chrome::stored_tag(*locale).as_str() == Some(picked.as_str()))
        {
            pick_language(locale);
        }
    };
    let options = Locale::ALL.map(|locale| {
        let tag = ambre_chrome::stored_tag(locale);
        view! {
            <option
                value=tag.as_str().unwrap_or_default().to_owned()
                selected=move || ambre_chrome::language() == locale
            >
                {ambre_chrome::endonym(locale).into_string()}
            </option>
        }
    });
    view! {
        <label class="ambre-lang">
            <Icon icon=icondata::LuGlobe />
            <span>{move || { let _ = ambre_chrome::language(); tr!("Language", "Langue") }}</span>
            <select on:change=pick>{options}</select>
        </label>
    }
}

/// Shows the page in `locale` at once, and keeps the pick for the session
/// to come. The boot hint carries it across the round trip to the provider
/// (`SETTINGS-033`). The pick record tells it from a hint the client wrote
/// back (`SETTINGS-064`).
pub(crate) fn pick_language(locale: Locale) {
    ambre_chrome::set_language(locale);
    let picked = ambre_chrome::stored_tag(locale);
    crate::platform::keep_boot_hint(&ambre_client_core::BootHint {
        theme: crate::platform::boot_hint()
            .map(|hint| hint.theme)
            .unwrap_or_default(),
        interface_language: picked.clone(),
    });
    crate::signin::keep_pick(&picked);
}

/// The session holds: a language picked before it joins the settings once
/// (`CHROME-571`). The Logic thread holds the change until the settings
/// document opens (`SETTINGS-058`). A boot hint the client wrote back is no
/// pick, and joins nothing (`SETTINGS-065`).
pub(crate) fn join_pick(outbox: &ShellOutbox) {
    let Some(picked) = crate::signin::take_pick() else {
        return;
    };
    outbox.send(LogicCommand::ChangeSetting {
        change: ambre_client_core::SettingChange::InterfaceLanguage(picked),
    });
}

/// Forgets a pick: the device signs out, and the next account starts from
/// its own settings.
pub(crate) fn forget_pick() {
    let _ = crate::signin::take_pick();
}

// -- The passphrase field ----------------------------------------------------

/// Each secret field the faces before the home hold. The field names its
/// label, its id, what it tells a password manager and its alert line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SecretField {
    /// The passphrase of the unlock face.
    Unlock,
    /// The first passphrase of the setup face.
    SetUp,
    /// The confirmation of the setup face.
    SetUpAgain,
    /// The new passphrase of the recovery form.
    Recover,
    /// The confirmation of the recovery form.
    RecoverAgain,
}

/// The id of the alert line of the keys gate, which each of its fields names
/// as its description (`CHROME-131`).
pub(crate) const GATE_ALERT: StaticKey<ElementIds> = StaticKey::new("ambre-keys-refusal");

/// The id of the alert line of the recovery form.
pub(crate) const RECOVER_ALERT: StaticKey<ElementIds> = StaticKey::new("ambre-recover-refusal");

impl SecretField {
    fn id(self) -> StaticKey<ElementIds> {
        match self {
            Self::Unlock => StaticKey::new("ambre-pp-unlock"),
            Self::SetUp => StaticKey::new("ambre-pp-setup"),
            Self::SetUpAgain => StaticKey::new("ambre-pp-setup-again"),
            Self::Recover => StaticKey::new("ambre-pp-recover"),
            Self::RecoverAgain => StaticKey::new("ambre-pp-recover-again"),
        }
    }

    fn alert(self) -> StaticKey<ElementIds> {
        match self {
            Self::Unlock | Self::SetUp | Self::SetUpAgain => GATE_ALERT,
            Self::Recover | Self::RecoverAgain => RECOVER_ALERT,
        }
    }
}

/// Whether a field shows its text in place (`CHROME-551`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Reveal {
    Hidden,
    Shown,
}

/// Whether the Caps Lock line shows under a focused field (`CHROME-552`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum CapsLock {
    Off,
    On,
}

/// Whether a field takes input, or waits on the Sync worker.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Entry {
    /// The field takes input.
    Open,
    /// The worker reads the last submission: the field is read-only.
    Locked,
}

/// Whether a field holds what the last refusal names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Validity {
    /// No refusal names the field.
    Valid,
    /// The last refusal names the field.
    Invalid,
}

/// One passphrase field: a visible label, the field, a Show control and the
/// Caps Lock line (`CHROME-550` to `CHROME-552`). Enter runs `submit`. No
/// handler reads the text: the submission alone does (`CHROME-557`).
pub(crate) fn passphrase_field(
    field: SecretField,
    node: NodeRef<html::Input>,
    validity: Signal<Validity>,
    entry: Signal<Entry>,
    submit: Callback<()>,
) -> impl IntoView {
    let reveal = RwSignal::new(Reveal::Hidden);
    let caps = RwSignal::new(CapsLock::Off);
    let label = match field {
        SecretField::Unlock | SecretField::SetUp => tr!("Passphrase", "Phrase de passe"),
        SecretField::SetUpAgain => tr!("Passphrase again", "Phrase de passe, \u{e0} nouveau"),
        SecretField::Recover => tr!("New passphrase", "Nouvelle phrase de passe"),
        SecretField::RecoverAgain => tr!(
            "New passphrase again",
            "Nouvelle phrase de passe, \u{e0} nouveau"
        ),
    };
    // The unlock asks for the current password; every other field sets a new
    // one (`CHROME-567`).
    let autocomplete = match field {
        SecretField::Unlock => "current-password",
        _ => "new-password",
    };
    // The state of the key, never the text (`CHROME-552`).
    let on_key = move |ev: web_sys::KeyboardEvent| {
        caps.set(if ev.get_modifier_state("CapsLock") {
            CapsLock::On
        } else {
            CapsLock::Off
        });
        if ev.key() == "Enter" {
            submit.run(());
        }
    };
    let shown = move || reveal.get() == Reveal::Shown && entry.get() == Entry::Open;
    view! {
        <div class="ambre-fld">
            <label for=field.id().as_str()>{label}</label>
            <div class="ambre-inp" class:bad=move || validity.get() == Validity::Invalid>
                <input
                    id=field.id().as_str()
                    class=match field {
                        SecretField::Unlock | SecretField::SetUp | SecretField::Recover => "ambre-secret ambre-keys-passphrase",
                        SecretField::SetUpAgain | SecretField::RecoverAgain => "ambre-secret ambre-keys-confirm",
                    }
                    type=move || if shown() { "text" } else { "password" }
                    autocomplete=autocomplete
                    aria-describedby=field.alert().as_str()
                    aria-invalid=move || if validity.get() == Validity::Invalid { "true" } else { "false" }
                    readonly=move || entry.get() == Entry::Locked
                    spellcheck="false"
                    autocapitalize="off"
                    node_ref=node
                    on:keydown=on_key
                    on:keyup=move |ev: web_sys::KeyboardEvent| caps.set(if ev.get_modifier_state("CapsLock") { CapsLock::On } else { CapsLock::Off })
                    on:blur=move |_| caps.set(CapsLock::Off)
                />
                <button
                    type="button"
                    class="ambre-eye"
                    aria-pressed=move || if shown() { "true" } else { "false" }
                    aria-label=move || if shown() { tr!("Hide the passphrase", "Masquer la phrase de passe") } else { tr!("Show the passphrase", "Afficher la phrase de passe") }
                    disabled=move || entry.get() == Entry::Locked
                    on:click=move |_| reveal.update(|r| *r = if *r == Reveal::Shown { Reveal::Hidden } else { Reveal::Shown })
                >
                    {move || if shown() { view! { <Icon icon=icondata::LuEyeOff /> } } else { view! { <Icon icon=icondata::LuEye /> } }}
                </button>
            </div>
            <Show when=move || caps.get() == CapsLock::On>
                <p class="ambre-caps"><Icon icon=icondata::LuArrowUpFromLine />{tr!("Caps Lock is on.", "Le verrouillage des majuscules est activ\u{e9}.")}</p>
            </Show>
        </div>
    }
}

// -- The sign-in panel -------------------------------------------------------

/// The sign-in panel, or the face that stands in its place while the boot
/// waits, returns from the provider, or cannot reach the relay.
pub(crate) fn sign_in_panel(
    dev_mode: RwSignal<Option<SignInMode>>,
    username: RwSignal<Option<ambre_core::Validated<ambre_core::DisplayName>>>,
    keys: crate::account::KeysSignals,
    arrival: RwSignal<Arrival>,
    to_logic: ShellOutbox,
) -> impl IntoView {
    move || {
        // Every word redraws in a language picked at the foot.
        let _ = ambre_chrome::language();
        let arrived = arrival.get();
        match (dev_mode.get(), arrived) {
            // In a session, the development panel keeps only the recovery: a
            // recovery re-seals the seed of that session (`CHROME-135`). The
            // sign-in field stays hidden, so the setup ends in the list alone
            // (`CHROME-132`).
            (Some(SignInMode::Dev), _) if username.get().is_some() => view! {
                <div class="ambre-dev-panel">
                    <button
                        class="ambre-signin-link ambre-signin-recover"
                        on:click=move |_| keys.open(crate::account::KeysFace::Recover)
                    >
                        {tr!("Recover an account with its recovery words", "R\u{e9}cup\u{e9}rer un compte avec ses mots de r\u{e9}cup\u{e9}ration")}
                    </button>
                </div>
            }
            .into_any(),
            // The provider exchange runs: say so, so the page does not look
            // stuck (`CHROME-096`).
            (_, Arrival::Returning) => waiting_frame(returning_face(dev_mode.get())).into_any(),
            // A relay out of reach: no provider control, since the session
            // is not lost (`CHROME-562`).
            (_, Arrival::Unreachable) => {
                frame(CardWidth::Narrow, offline_face(arrival, to_logic.clone())).into_any()
            }
            // Neither route until the relay answers which one applies
            // (`CHROME-045`), and none while a kept session renews
            // (`CHROME-563`).
            (None, _) | (_, Arrival::Waiting) => waiting_frame(boot_face()).into_any(),
            (Some(mode), _) => frame(
                CardWidth::Narrow,
                sign_in_face(mode, arrived, to_logic.clone()),
            )
            .into_any(),
        }
    }
}

/// The placeholder of the boot: the mark and a spinner, and no control.
fn boot_face() -> impl IntoView {
    view! {
        <div class="ambre-face ambre-center ambre-signin-loading" role="status" aria-label=tr!("Connecting", "Connexion")>
            <span class="ambre-mark ambre-mark-big" aria-hidden="true"></span>
            <span class="ambre-spin" aria-hidden="true"></span>
            <p>{tr!("Connecting...", "Connexion...")}</p>
        </div>
    }
}

/// The face of a provider return, while the Sync worker exchanges its code.
fn returning_face(mode: Option<SignInMode>) -> impl IntoView {
    let line = match (mode, crate::signin::offered_provider()) {
        (Some(SignInMode::Dev), _) => tr!(
            "The relay answers the name.",
            "Le relais r\u{e9}pond au nom."
        ),
        (_, ambre_core::OidcProvider::Google) => tr!(
            "Google confirmed who you are. Ambre now finds your account.",
            "Google a confirm\u{e9} qui vous \u{ea}tes. Ambre retrouve maintenant votre compte."
        ),
        (_, ambre_core::OidcProvider::Oidc) => tr!(
            "Your organization confirmed who you are. Ambre now finds your account.",
            "Votre organisation a confirm\u{e9} qui vous \u{ea}tes. Ambre retrouve maintenant votre compte."
        ),
    };
    view! {
        <div class="ambre-face ambre-center ambre-signin-returning" role="status">
            {brand()}
            <span class="ambre-spin ambre-spin-big" aria-hidden="true"></span>
            <h1 class="ambre-h-small">{tr!("Signing you in...", "Connexion en cours...")}</h1>
            <p>{line}</p>
        </div>
    }
}

/// The face of a relay out of reach at boot (`CHROME-562`). The session stays
/// on the device. The page asks again on its own each minute, or at Try now.
fn offline_face(arrival: RwSignal<Arrival>, to_logic: ShellOutbox) -> impl IntoView {
    let retry = {
        let to_logic = to_logic.clone();
        move || {
            arrival.set(Arrival::Waiting);
            to_logic.send(LogicCommand::Rest {
                id: ambre_bus::next_request(),
                cmd: RestCommand::ResumeSession,
            });
        }
    };
    let again = retry.clone();
    if let Ok(timer) = set_timeout_with_handle(again, std::time::Duration::from_secs(60)) {
        on_cleanup(move || timer.clear());
    }
    view! {
        <div class="ambre-face ambre-offline">
            {brand()}
            <div class="ambre-offline-head">
                <Icon icon=icondata::LuCloudOff />
                <h1>{tr!("Cannot reach the server", "Impossible de joindre le serveur")}</h1>
                <p>{tr!(
                    "Your session is still on this device. Ambre tries again on its own every minute.",
                    "Votre session est toujours sur cet appareil. Ambre r\u{e9}essaie de lui-m\u{ea}me chaque minute."
                )}</p>
            </div>
            <button class="ambre-btn ambre-btn-primary ambre-btn-wide ambre-try-now" on:click=move |_| retry()>
                {tr!("Try now", "R\u{e9}essayer maintenant")}
            </button>
            <p class="ambre-hint">{tr!(
                "Check the connection of this device. Nothing you wrote is lost: it waits on the device.",
                "V\u{e9}rifiez la connexion de cet appareil. Rien de ce que vous avez \u{e9}crit n'est perdu\u{a0}: tout attend sur l'appareil."
            )}</p>
        </div>
    }
}

/// Whether the provider control waits on the address of the provider.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Leaving {
    Idle,
    Asked,
}

/// The sign-in face: the notice of the boot, the way in and the guarantee.
fn sign_in_face(mode: SignInMode, arrived: Arrival, to_logic: ShellOutbox) -> impl IntoView {
    // Each failure of a sign-in reads in a notice of
    // `research/mockups/signin.html`. A return did not finish (`CHROME-560`).
    // A sign-in failed for its cause, in the same look, and the control below
    // shows idle again (`CHROME-589`). A session ended (`CHROME-561`).
    let unfinished = || {
        tr!(
            "Nobody is signed in on this device. Try again.",
            "Personne n'est connect\u{e9} sur cet appareil. R\u{e9}essayez."
        )
    };
    let notice = match arrived {
        Arrival::Unfinished => Some((
            "ambre-notice ambre-notice-bad ambre-signin-unfinished",
            "alert",
            tr!(
                "The sign-in did not finish.",
                "La connexion n'a pas abouti."
            )
            .to_owned(),
            unfinished(),
        )),
        Arrival::Failed(cause) => {
            let mut head = ambre_chrome::commands::failure::auth(&cause);
            head.push('.');
            Some((
                "ambre-notice ambre-notice-bad ambre-signin-failed",
                "alert",
                head,
                unfinished(),
            ))
        }
        Arrival::Ended => Some((
            "ambre-notice ambre-notice-off ambre-signin-ended",
            "status",
            tr!(
                "Your session on this device ended.",
                "Votre session sur cet appareil a pris fin."
            )
            .to_owned(),
            tr!(
                "Sign in again to open your documents.",
                "Reconnectez-vous pour ouvrir vos documents."
            ),
        )),
        Arrival::Waiting | Arrival::Returning | Arrival::SignedOut | Arrival::Unreachable => None,
    }
    .map(|(class, role, head, line)| {
        let icon = if matches!(arrived, Arrival::Ended) {
            icondata::LuClock
        } else {
            icondata::LuCircleAlert
        };
        view! {
            <div class=class role=role>
                <Icon icon=icon />
                <div><b>{head}</b>" "{line}</div>
            </div>
        }
    });
    let way_in = match mode {
        // The development field, and the band that says what it is
        // (`ZK-045`, `CHROME-548`).
        SignInMode::Dev => view! {
            {crate::dev_login::sign_in_field(to_logic)}
            <div class="ambre-dev-band">
                <Icon icon=icondata::LuCode />
                <span><b>{tr!("Development build.", "Version de d\u{e9}veloppement.")}</b>" "{tr!(
                    "A name alone signs in, with no secret: whoever types this name opens its documents. A release holds no such field.",
                    "Un nom seul suffit pour se connecter, sans secret\u{a0}: quiconque saisit ce nom ouvre ses documents. Une version publi\u{e9}e ne contient pas ce champ."
                )}</span>
            </div>
        }
        .into_any(),
        // Ask the Sync worker for the provider's address; the reply sends the
        // browser there (`CHROME-095`). The page itself requests nothing.
        SignInMode::Oidc => {
            let provider = crate::signin::offered_provider();
            let leaving = RwSignal::new(Leaving::Idle);
            view! {
                <button
                    class="ambre-btn ambre-btn-primary ambre-btn-wide ambre-signin-btn"
                    class:busy=move || leaving.get() == Leaving::Asked
                    disabled=move || leaving.get() == Leaving::Asked
                    on:click=move |_| {
                        let sent = to_logic.send(LogicCommand::Rest {
                            id: ambre_bus::next_request(),
                            cmd: RestCommand::ProviderSignIn { provider },
                        });
                        // A refused send leaves the control live (`BUS-018`).
                        if sent.accepted() {
                            leaving.set(Leaving::Asked);
                        }
                    }
                >
                    {move || match (leaving.get(), provider) {
                        (Leaving::Asked, ambre_core::OidcProvider::Google) => view! { <span class="ambre-spin" aria-hidden="true"></span>{tr!("Opening Google...", "Ouverture de Google...")} }.into_any(),
                        (Leaving::Asked, ambre_core::OidcProvider::Oidc) => view! { <span class="ambre-spin" aria-hidden="true"></span>{tr!("Opening your organization...", "Ouverture de votre organisation...")} }.into_any(),
                        (Leaving::Idle, ambre_core::OidcProvider::Google) => view! { <Icon icon=icondata::LuLogIn />{tr!("Sign in with Google", "Se connecter avec Google")} }.into_any(),
                        (Leaving::Idle, ambre_core::OidcProvider::Oidc) => view! { <Icon icon=icondata::LuBuilding2 />{tr!("Sign in with your organization", "Se connecter avec votre organisation")} }.into_any(),
                    }}
                </button>
                // No sign-up form exists: the relay creates the account a
                // provider vouches for (`SRV-319`, `CHROME-546`).
                <p class="ambre-hint ambre-signin-creates">{tr!(
                    "New to Ambre? Your first sign-in creates your account. You then choose a passphrase that opens it on each new device.",
                    "Nouveau sur Ambre\u{a0}? Votre premi\u{e8}re connexion cr\u{e9}e votre compte. Vous choisissez ensuite une phrase de passe qui l'ouvre sur chaque nouvel appareil."
                )}</p>
            }
            .into_any()
        }
    };
    view! {
        <div class="ambre-face ambre-signin">
            {brand()}
            <h1>{tr!("Sign in", "Connexion")}</h1>
            <p class="ambre-lede">{tr!(
                "A private office suite for your team: documents, spreadsheets, whiteboards and channels.",
                "Une suite bureautique priv\u{e9}e pour votre \u{e9}quipe\u{a0}: documents, tableurs, tableaux blancs et canaux."
            )}</p>
            {notice}
            {way_in}
            {guarantee()}
        </div>
    }
}

// -- Tests (wasm tier) -------------------------------------------------------
// The crate is `#![cfg(target_arch = "wasm32")]`; these mount each face into a
// real headless Chrome document (`just test-wasm`).
#[cfg(test)]
#[path = "before_home_tests.rs"]
pub(crate) mod tests;
