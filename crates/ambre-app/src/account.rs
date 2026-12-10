// ambre-app/src/account.rs
// ============================================================================
// The account keys on the launcher (`ambre-spec-launcher.md` section 1.6).
//
// A key setup on the gate creates the keys, then the words show here once
// (`CHROME-098`, `CHROME-099`). A recovery reads the words back and hands them
// to the Sync worker. The worker refuses a phrase that spells no seed, and the
// form shows why (`ZK-043`, `CHROME-128`, `CHROME-130`). No face creates an account: an
// account comes from a provider, or from the development sign-in (`SRV-319`).
//
// The passphrase form of the account settings changes the passphrase of a
// session. It takes the current passphrase, then the new one twice, and shows
// each refusal of the Sync worker in its own words (`CHROME-145`).
//
// The words reach this thread inside a `Confidential<RecoveryWords>`. Only
// `present_words` writes them, into the list of the face. They leave this
// thread with the face: no signal, store or log keeps them (`CHROME-099`). A
// passphrase leaves its field with the submission (`CHROME-129`).
//
// A provider sign-in may reclaim the address of the account (`SRV-029`). The
// launcher then says so, and says that shares to the address now reach the
// verified account (`CHROME-146`).
// ============================================================================

use ambre_bus::{AuthFailure, RestCommand};
use ambre_chrome::commands::Locale;
use ambre_core::{AddressStanding, Confidential, Passphrase, RecoveryWords};
use ambre_logic::app::LogicCommand;
use leptos::prelude::*;

use crate::outbox::ShellOutbox;

/// The face of the account keys that covers the launcher.
#[derive(Clone, Debug, Default)]
pub enum KeysFace {
    /// No face: the launcher shows its sign-in panel or its list.
    #[default]
    Closed,
    /// The recovery words of the keys a setup created, shown once
    /// (`CHROME-099`). The face holds the one copy of this thread.
    Words(Confidential<RecoveryWords>),
    /// The recovery form: the words and a new passphrase (`CHROME-128`).
    Recover,
    /// The passphrase form of the account settings: the current passphrase
    /// and a new one (`CHROME-145`).
    ChangePassphrase,
}

ambre_core::define_flag! {
    /// Whether the launcher shows under the keys faces.
    pub enum Launcher {
        /// The launcher shows: no face, or the words in a modal over it.
        Shown,
        /// The recovery form replaces it.
        Covered,
    }
}

/// The state of the keys faces, which the launcher and the switchboard share.
#[derive(Clone, Copy)]
pub struct KeysSignals {
    /// The face shown, if any.
    pub face: RwSignal<KeysFace>,
    /// The last refusal the Sync worker answered to the form shown.
    pub refusal: RwSignal<Option<AuthFailure>>,
    /// Whether a provider sign-in reclaimed the address of the account
    /// (`CHROME-146`). A page boots afresh on a sign-out, so a new session
    /// starts from `Held`.
    pub address: RwSignal<AddressStanding>,
}

impl Default for KeysSignals {
    fn default() -> Self {
        Self::new()
    }
}

impl KeysSignals {
    /// No face shown, and no refusal.
    pub fn new() -> Self {
        Self {
            face: RwSignal::new(KeysFace::Closed),
            refusal: RwSignal::new(None),
            address: RwSignal::new(AddressStanding::Held),
        }
    }

    /// The relay said that a provider sign-in reclaimed the address of the
    /// account: the launcher names the reclaim (`CHROME-146`).
    pub fn address_reclaimed(self) {
        self.address.set(AddressStanding::Reclaimed);
    }

    /// Shows `face`, with no refusal of an earlier form.
    pub fn open(self, face: KeysFace) {
        // The face first: the form it replaces unmounts before the refusal
        // clears, so no line of that form reads it again.
        self.face.set(face);
        self.refusal.set(None);
    }

    /// Shows the recovery words of the account just created (`CHROME-099`).
    pub fn show_words(self, words: Confidential<RecoveryWords>) {
        self.open(KeysFace::Words(words));
    }

    /// The Sync worker refused the form shown: the form says why. A refusal
    /// with no form shown belongs to another flow, and changes nothing here.
    pub fn refuse(self, cause: AuthFailure) {
        if self.has_form() {
            self.refusal.set(Some(cause));
        }
    }

    /// Closes the face. Words on screen leave the view and this thread: the
    /// last copy drops, and wipes its bytes (`CHROME-099`).
    pub fn close(self) {
        self.open(KeysFace::Closed);
    }

    /// Whether a form shows, the recovery or the passphrase change:
    /// a refusal of the Sync worker then reads on that form.
    pub fn has_form(self) -> bool {
        self.face
            .with_untracked(|face| matches!(face, KeysFace::Recover | KeysFace::ChangePassphrase))
    }

    /// Whether a form replaces the launcher. The recovery words show in a
    /// modal over it instead, so the list of the new session stays under
    /// them (`CHROME-137`).
    pub fn launcher(self) -> Launcher {
        self.face.with(|face| match face {
            KeysFace::Recover | KeysFace::ChangePassphrase => Launcher::Covered,
            KeysFace::Closed | KeysFace::Words(_) => Launcher::Shown,
        })
    }
}

/// One line of the reclaim notice (`CHROME-146`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ReclaimLine {
    /// The fact: the address left the account.
    Title,
    /// What the fact means for a share to the address.
    Meaning,
}

impl ReclaimLine {
    /// The words of the line in `locale`. A function of the locale, as a
    /// command title is (`ambre-spec-commands.md`): the view supplies the
    /// language, and this table owns the words.
    fn text(self, locale: Locale) -> &'static str {
        match (self, locale) {
            (Self::Title, Locale::En) => ambre_chrome::commands::tr!(
                "Your address was reclaimed",
                "Votre adresse a \u{e9}t\u{e9} r\u{e9}cup\u{e9}r\u{e9}e"
            ),
            (Self::Title, Locale::Fr) => "Votre adresse a \u{e9}t\u{e9} reprise",
            (Self::Meaning, Locale::En) => {
                "An account that its provider verified now holds this address. Documents \
                 shared with the address now reach that account, not yours. Your documents \
                 and keys stay with you."
            }
            (Self::Meaning, Locale::Fr) => {
                "Un compte v\u{e9}rifi\u{e9} par son fournisseur d\u{e9}tient \
                 d\u{e9}sormais cette adresse. Les documents partag\u{e9}s avec cette \
                 adresse parviennent \u{e0} ce compte, plus au v\u{f4}tre. Vos documents \
                 et vos cl\u{e9}s restent les v\u{f4}tres."
            }
        }
    }
}

/// The reclaim notice of the launcher, or nothing while the account holds its
/// address (`CHROME-146`). It names the reclaim, then what a share to the
/// address now reaches. It stays for the whole session: a toast would leave
/// before a person reads it.
pub fn reclaim_notice(keys: KeysSignals) -> impl IntoView {
    move || match keys.address.get() {
        AddressStanding::Held => ().into_any(),
        AddressStanding::Reclaimed => view! {
            <section class="ambre-address-reclaimed" role="alert">
                <h2>{move || ReclaimLine::Title.text(ambre_chrome::language())}</h2>
                <p>{move || ReclaimLine::Meaning.text(ambre_chrome::language())}</p>
            </section>
        }
        .into_any(),
    }
}

/// Why a form refused its own fields, before anything left this thread.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum FieldRefusal {
    /// No passphrase was typed.
    Empty,
    /// The passphrase and its confirmation differ.
    Mismatch,
}

/// The face of the account keys, or nothing when it is closed.
pub fn keys_view(keys: KeysSignals, to_logic: ShellOutbox) -> impl IntoView {
    move || match keys.face.get() {
        KeysFace::Closed => ().into_any(),
        KeysFace::Words(words) => words_dialog(keys, words).into_any(),
        KeysFace::Recover => recovery_form(keys, to_logic.clone()).into_any(),
        KeysFace::ChangePassphrase => change_form(keys, to_logic.clone()).into_any(),
    }
}

/// The line that says why a form refused, from this thread or from the Sync
/// worker. The words of a worker refusal are its own (`ambre-bus`).
fn refusal_line(keys: KeysSignals, local: RwSignal<Option<FieldRefusal>>) -> impl IntoView {
    // A line whose form already unmounted reads no refusal of its own.
    let text = move || match local.try_get().flatten() {
        Some(FieldRefusal::Empty) => {
            ambre_chrome::commands::tr!("Type a passphrase.", "Saisissez une phrase de passe.")
                .to_owned()
        }
        Some(FieldRefusal::Mismatch) => ambre_chrome::commands::tr!(
            "The two passphrases do not match.",
            "Les deux phrases de passe ne correspondent pas."
        )
        .to_owned(),
        None => keys
            .refusal
            .get()
            .map(|cause| ambre_chrome::commands::failure::auth(&cause))
            .unwrap_or_default(),
    };
    view! { <p class="ambre-keys-refusal" role="alert">{text}</p> }
}

/// Reads the passphrase and its confirmation out of their fields, and empties
/// both: the text leaves the page with the submission (`CHROME-129`).
fn take_passphrase(
    first: NodeRef<leptos::html::Input>,
    second: NodeRef<leptos::html::Input>,
) -> Result<Confidential<Passphrase>, FieldRefusal> {
    let take = |field: NodeRef<leptos::html::Input>| {
        field.get_untracked().map(|input| {
            let typed = Confidential::<Passphrase>::new(input.value());
            input.set_value("");
            typed
        })
    };
    let (Some(typed), Some(confirmed)) = (take(first), take(second)) else {
        return Err(FieldRefusal::Empty);
    };
    if typed.is_empty() {
        return Err(FieldRefusal::Empty);
    }
    if !typed.matches(&confirmed) {
        return Err(FieldRefusal::Mismatch);
    }
    Ok(typed)
}

/// Reads the current passphrase out of its field, and empties it: the text
/// leaves the page with the submission (`CHROME-129`).
fn take_current(
    field: NodeRef<leptos::html::Input>,
) -> Result<Confidential<Passphrase>, FieldRefusal> {
    let Some(input) = field.get_untracked() else {
        return Err(FieldRefusal::Empty);
    };
    let typed = Confidential::<Passphrase>::new(input.value());
    input.set_value("");
    if typed.is_empty() {
        return Err(FieldRefusal::Empty);
    }
    Ok(typed)
}

/// The passphrase form of the account settings (`CHROME-145`). The Sync
/// worker answers `PassphraseChanged`, which closes the form. Or it answers a
/// refusal the form shows (`CHROME-143`). That is a wrong current passphrase,
/// a weak new one, or a stale seal, which asks for a new try (`SYNC-295`).
fn change_form(keys: KeysSignals, to_logic: ShellOutbox) -> impl IntoView {
    let current = NodeRef::<leptos::html::Input>::new();
    let first = NodeRef::<leptos::html::Input>::new();
    let second = NodeRef::<leptos::html::Input>::new();
    let local = RwSignal::new(None::<FieldRefusal>);
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        keys.refusal.set(None);
        // Every field empties, a refused one included (`CHROME-129`).
        let current_passphrase = take_current(current);
        let new_passphrase = take_passphrase(first, second);
        let (current_passphrase, new_passphrase) = match (current_passphrase, new_passphrase) {
            (Ok(current), Ok(new)) => (current, new),
            (Err(refusal), _) | (_, Err(refusal)) => {
                local.set(Some(refusal));
                return;
            }
        };
        local.set(None);
        to_logic.send(LogicCommand::Rest {
            id: ambre_bus::next_request(),
            cmd: RestCommand::ChangePassphrase {
                current_passphrase,
                new_passphrase,
            },
        });
    };
    view! {
        <form class="ambre-keys ambre-keys-change" on:submit=submit>
            <h2>{ambre_chrome::commands::tr!("Change your passphrase", "Changez votre phrase de passe")}</h2>
            <p class="ambre-keys-note">
                {ambre_chrome::commands::tr!(
                "Type your current passphrase, then choose a new one. Your recovery words \
                 stay the same.",
                    "Saisissez votre phrase de passe actuelle, puis choisissez-en une nouvelle. Vos mots de r\u{e9}cup\u{e9}ration restent les m\u{ea}mes."
                )}
            </p>
            <input node_ref=current class="ambre-keys-current" type="password"
                aria-label=ambre_chrome::commands::tr!("Current passphrase", "Phrase de passe actuelle") placeholder=ambre_chrome::commands::tr!("Current passphrase", "Phrase de passe actuelle")
                autocomplete="current-password" />
            <input node_ref=first class="ambre-keys-passphrase" type="password"
                aria-label=ambre_chrome::commands::tr!("New passphrase", "Nouvelle phrase de passe") placeholder=ambre_chrome::commands::tr!("New passphrase", "Nouvelle phrase de passe")
                autocomplete="new-password" />
            <input node_ref=second class="ambre-keys-confirm" type="password"
                aria-label=ambre_chrome::commands::tr!("Confirm the new passphrase", "Confirmez la nouvelle phrase de passe") placeholder=ambre_chrome::commands::tr!("Confirm the new passphrase", "Confirmez la nouvelle phrase de passe")
                autocomplete="new-password" />
            {refusal_line(keys, local)}
            <div class="ambre-keys-actions">
                <button type="button" class="ambre-keys-cancel" on:click=move |_| keys.close()>
                    {ambre_chrome::commands::tr!("Cancel", "Annuler")}
                </button>
                <button type="submit" class="ambre-keys-submit">"Change the passphrase"</button>
            </div>
        </form>
    }
}

/// The recovery words, shown once (`CHROME-099`). The list is filled when it
/// mounts, by the one call that reads the words. The confirmation closes the
/// face, which takes the list off the page and drops the words.
fn words_panel(keys: KeysSignals, words: Confidential<RecoveryWords>) -> impl IntoView {
    let list = NodeRef::<leptos::html::Ol>::new();
    list.on_load(move |list| {
        words.present_words(|phrase| {
            let Some(document) = list.owner_document() else {
                return;
            };
            for word in phrase.split(' ') {
                if let Ok(item) = document.create_element("li") {
                    item.set_text_content(Some(word));
                    let _ = list.append_child(&item);
                }
            }
        });
    });
    view! {
        <div class="ambre-keys ambre-keys-words">
            <h2>{ambre_chrome::commands::tr!("Your recovery words", "Vos mots de r\u{e9}cup\u{e9}ration")}</h2>
            <p class="ambre-keys-note">
                {ambre_chrome::commands::tr!(
                "Write these 24 words down, in order, and keep them offline. They are the \
                 only way back into your account if you forget your passphrase. Ambre shows \
                 them once, and cannot show them again.",
                    "Notez ces 24 mots, dans l'ordre, et gardez-les hors ligne. Ils sont le seul moyen de revenir dans votre compte si vous oubliez votre phrase de passe. Ambre les affiche une fois, et ne peut plus les afficher ensuite."
                )}
            </p>
            <ol node_ref=list class="ambre-recovery-words" aria-label="Recovery words"></ol>
            <div class="ambre-keys-actions">
                <button class="ambre-keys-submit ambre-words-done" on:click=move |_| keys.close()>
                    {ambre_chrome::commands::tr!("I have written them down", "Je les ai not\u{e9}s")}
                </button>
            </div>
        </div>
    }
}

/// The recovery words in the shared modal over the launcher (`CHROME-137`).
/// Only their confirmation closes it: Escape or a stray click on the backdrop
/// would drop words shown once.
fn words_dialog(keys: KeysSignals, words: Confidential<RecoveryWords>) -> impl IntoView {
    let open = RwSignal::new(ambre_chrome::Openness::Open);
    // The dialog asks its children as a function. The slot hands the words
    // over once, so no second copy waits in it.
    let slot = std::sync::Mutex::new(Some(words));
    view! {
        <ambre_chrome::Dialog
            open=open
            dismissal=ambre_chrome::Dismissal::Explicit
            class={ambre_core::StaticKey::<ambre_core::CssClasses>::new("ambre-words-dialog")}
        >
            {slot
                .lock()
                .ok()
                .and_then(|mut words| words.take())
                .map(|words| words_panel(keys, words))}
        </ambre_chrome::Dialog>
    }
}

/// The recovery form (`CHROME-128`). The words stay in their field after a
/// refusal, so the person corrects one word rather than typing 24 again.
fn recovery_form(keys: KeysSignals, to_logic: ShellOutbox) -> impl IntoView {
    let words = NodeRef::<leptos::html::Textarea>::new();
    let first = NodeRef::<leptos::html::Input>::new();
    let second = NodeRef::<leptos::html::Input>::new();
    let local = RwSignal::new(None::<FieldRefusal>);
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        keys.refusal.set(None);
        let new_passphrase = match take_passphrase(first, second) {
            Ok(passphrase) => passphrase,
            Err(refusal) => {
                local.set(Some(refusal));
                return;
            }
        };
        let Some(words) = words.get_untracked() else {
            return;
        };
        local.set(None);
        to_logic.send(LogicCommand::Rest {
            id: ambre_bus::next_request(),
            cmd: RestCommand::RecoverAccount {
                recovery_words: Confidential::<RecoveryWords>::new(words.value()),
                new_passphrase,
            },
        });
    };
    view! {
        <form class="ambre-keys ambre-keys-recover" on:submit=submit>
            <h2>{ambre_chrome::commands::tr!("Recover your account", "R\u{e9}cup\u{e9}rez votre compte")}</h2>
            <p class="ambre-keys-note">
                {ambre_chrome::commands::tr!("Type your 24 recovery words in order, then choose a new passphrase.", "Saisissez vos 24 mots de r\u{e9}cup\u{e9}ration dans l'ordre, puis choisissez une nouvelle phrase de passe.")}
            </p>
            <textarea node_ref=words class="ambre-keys-words-field" aria-label="Recovery words"
                placeholder="24 recovery words" rows="4" autocomplete="off"
                autocapitalize="off" spellcheck="false"></textarea>
            <input node_ref=first class="ambre-keys-passphrase" type="password"
                aria-label=ambre_chrome::commands::tr!("New passphrase", "Nouvelle phrase de passe") placeholder=ambre_chrome::commands::tr!("New passphrase", "Nouvelle phrase de passe")
                autocomplete="new-password" />
            <input node_ref=second class="ambre-keys-confirm" type="password"
                aria-label=ambre_chrome::commands::tr!("Confirm the new passphrase", "Confirmez la nouvelle phrase de passe") placeholder=ambre_chrome::commands::tr!("Confirm the new passphrase", "Confirmez la nouvelle phrase de passe")
                autocomplete="new-password" />
            {refusal_line(keys, local)}
            <div class="ambre-keys-actions">
                <button type="button" class="ambre-keys-cancel" on:click=move |_| keys.close()>
                    {ambre_chrome::commands::tr!("Cancel", "Annuler")}
                </button>
                <button type="submit" class="ambre-keys-submit">"Recover the account"</button>
            </div>
        </form>
    }
}

// -- Tests (wasm tier) -------------------------------------------------------
// The crate is `#![cfg(target_arch = "wasm32")]`; these mount each face into a
// real headless Chrome document (`just test-wasm`).
/// The unit tests of this module.
#[cfg(test)]
#[path = "account_tests.rs"]
mod tests;
