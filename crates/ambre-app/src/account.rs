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
use ambre_core::{AddressStanding, Confidential, Passphrase, RecoveryWords, RecoveryWordsRefusal};
use ambre_logic::app::LogicCommand;
use leptos::prelude::*;

use crate::before_home::{Entry, RECOVER_ALERT, SecretField, Validity, passphrase_field};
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

/// The stage of the face of the recovery words.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum WordsStage {
    /// The numbered list, with Print and Continue.
    List,
    /// The check of two words typed back, with the list out of sight.
    Check,
}

/// The recovery words, shown once (`CHROME-099`), step 2 of the setup
/// (`CHROME-549`). The list is filled when it mounts, by the one call that
/// reads the words, each word under its number (`CHROME-553`). The face offers
/// Print and no copy or download (`CHROME-554`, `CHROME-564`). Continue asks
/// for two words drawn at random, typed back from the copy. Only a match
/// closes the face, which takes the list off the page and drops the words
/// (`CHROME-555`, `CHROME-565`).
fn words_panel(keys: KeysSignals, words: Confidential<RecoveryWords>) -> impl IntoView {
    let words = std::rc::Rc::new(words);
    let list = NodeRef::<leptos::html::Ol>::new();
    let shown = std::rc::Rc::clone(&words);
    list.on_load(move |list| {
        shown.present_words(|phrase| {
            let Some(document) = list.owner_document() else {
                return;
            };
            for (place, word) in phrase.split_whitespace().enumerate() {
                if let Ok(item) = document.create_element("li") {
                    let number =
                        ambre_core::Ordinal::<ambre_core::RecoveryWordPlaces>::from_position(place);
                    let _ = item.set_attribute("value", &number.to_string());
                    item.set_text_content(Some(word));
                    let _ = list.append_child(&item);
                }
            }
        });
    });
    let stage = RwSignal::new(WordsStage::List);
    let check = ambre_core::WordCheck::draw();
    let first = NodeRef::<leptos::html::Input>::new();
    let second = NodeRef::<leptos::html::Input>::new();
    let mismatch = RwSignal::new(None::<ambre_core::Ordinal<ambre_core::RecoveryWordPlaces>>);
    // The fields are read at Done alone, on the device, against the words
    // the face holds (`CHROME-557`).
    let done = move |_| {
        let typed = |field: NodeRef<leptos::html::Input>| {
            Confidential::<RecoveryWords>::new(
                field
                    .get_untracked()
                    .map(|input| input.value())
                    .unwrap_or_default(),
            )
        };
        let wrong = [(check.first, first), (check.second, second)]
            .into_iter()
            .find(|(place, field)| !words.word_matches(*place, &typed(*field)));
        match wrong {
            None => keys.close(),
            Some((place, field)) => {
                mismatch.set(Some(place));
                if let Some(input) = field.get_untracked() {
                    let _ = input.focus();
                }
            }
        }
    };
    let print = move |_| {
        if let Some(window) = web_sys::window() {
            let _ = window.print();
        }
    };
    let word_field = move |field: NodeRef<leptos::html::Input>,
                           place: ambre_core::Ordinal<ambre_core::RecoveryWordPlaces>,
                           id: ambre_core::StaticKey<ambre_core::ElementIds>| {
        view! {
            <div class="ambre-fld">
                <label for=id.as_str()>{ambre_chrome::commands::trf!("Word {}", "Mot {}", place)}</label>
                <div class="ambre-inp" class:bad=move || mismatch.get() == Some(place)>
                    <input
                        id=id.as_str()
                        class="ambre-word-check"
                        autocomplete="off"
                        autocapitalize="off"
                        spellcheck="false"
                        aria-describedby=WORDS_ALERT.as_str()
                        aria-invalid=move || if mismatch.get() == Some(place) { "true" } else { "false" }
                        node_ref=field
                    />
                </div>
            </div>
        }
    };
    view! {
        <div class="ambre-face ambre-keys ambre-keys-words">
            <div class="ambre-words-list" hidden=move || stage.get() != WordsStage::List>
                {crate::keys_gate::step(crate::keys_gate::SetupStep::Words)}
                <h1>{ambre_chrome::commands::tr!("Write down your recovery words", "Notez vos mots de r\u{e9}cup\u{e9}ration")}</h1>
                <p class="ambre-lede">
                    {ambre_chrome::commands::tr!(
                        "These 24 words are the only way back into your account if you forget your passphrase. Write them on paper, in order, and keep them offline. Ambre shows them once, and cannot show them again.",
                        "Ces 24 mots sont le seul moyen de revenir dans votre compte si vous oubliez votre phrase de passe. \u{c9}crivez-les sur papier, dans l'ordre, et gardez-les hors ligne. Ambre les affiche une fois, et ne peut plus les afficher ensuite."
                    )}
                </p>
                <ol node_ref=list class="ambre-recovery-words" aria-label=ambre_chrome::commands::tr!("Recovery words", "Mots de r\u{e9}cup\u{e9}ration")></ol>
                <div class="ambre-face-actions">
                    <button type="button" class="ambre-btn ambre-words-print" on:click=print>
                        {ambre_chrome::commands::tr!("Print", "Imprimer")}
                    </button>
                    <button
                        type="button"
                        class="ambre-btn ambre-btn-primary ambre-words-continue"
                        on:click=move |_| {
                            mismatch.set(None);
                            stage.set(WordsStage::Check);
                        }
                    >
                        {ambre_chrome::commands::tr!("Continue", "Continuer")}
                    </button>
                </div>
            </div>
            <div class="ambre-words-check" hidden=move || stage.get() != WordsStage::Check>
                {crate::keys_gate::step(crate::keys_gate::SetupStep::Words)}
                <h1>{ambre_chrome::commands::tr!("Check two of your words", "V\u{e9}rifiez deux de vos mots")}</h1>
                <p class="ambre-lede">{ambre_chrome::commands::trf!(
                    "Type word {} and word {} from what you wrote down. This proves the copy can bring you back in.",
                    "Saisissez le mot {} et le mot {} de ce que vous avez not\u{e9}. Cela prouve que la copie peut vous faire revenir.",
                    check.first,
                    check.second
                )}</p>
                <div class="ambre-check">
                    {word_field(first, check.first, ambre_core::StaticKey::new("ambre-check-first"))}
                    {word_field(second, check.second, ambre_core::StaticKey::new("ambre-check-second"))}
                </div>
                // The line names the place, never the word: a screen reader
                // speaks it aloud.
                <p id=WORDS_ALERT.as_str() class="ambre-alert ambre-words-refusal" role="alert">
                    {move || mismatch.get().map(|place| ambre_chrome::commands::trf!(
                        "Word {} does not match. Go back to the words and check it.",
                        "Le mot {} ne correspond pas. Revenez aux mots et v\u{e9}rifiez-le.",
                        place
                    )).unwrap_or_default()}
                </p>
                <div class="ambre-face-actions">
                    <button type="button" class="ambre-btn ambre-words-back" on:click=move |_| stage.set(WordsStage::List)>
                        {ambre_chrome::commands::tr!("Back to the words", "Retour aux mots")}
                    </button>
                    <button type="button" class="ambre-btn ambre-btn-primary ambre-words-done" on:click=done>
                        {ambre_chrome::commands::tr!("Done", "Terminer")}
                    </button>
                </div>
            </div>
        </div>
    }
}

/// The id of the alert line of the check of two words.
const WORDS_ALERT: ambre_core::StaticKey<ambre_core::ElementIds> =
    ambre_core::StaticKey::new("ambre-words-refusal");

/// The recovery words in the shared modal over the launcher (`CHROME-137`).
/// Only the check of two words closes it: Escape or a stray click on the
/// backdrop would drop words shown once.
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
            label=ambre_chrome::commands::tr!("Recovery words", "Mots de r\u{e9}cup\u{e9}ration").to_owned()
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
/// refusal, so the person corrects one word rather than typing 24 again. The
/// field marks the unknown word at the place the refusal names (`CHROME-569`).
/// The focus moves to the field the refusal names (`CHROME-559`).
fn recovery_form(keys: KeysSignals, to_logic: ShellOutbox) -> impl IntoView {
    let words = NodeRef::<leptos::html::Textarea>::new();
    let layer = NodeRef::<leptos::html::Div>::new();
    let first = NodeRef::<leptos::html::Input>::new();
    let second = NodeRef::<leptos::html::Input>::new();
    let local = RwSignal::new(None::<FieldRefusal>);
    let submit = Callback::new(move |()| {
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
    });
    // A refusal of the words marks the unknown word and focuses the words.
    // A refusal of the passphrase focuses the passphrase.
    Effect::new(move |_| {
        let worker = keys.refusal.get();
        let typed = local.get();
        if let Some(layer) = layer.get_untracked() {
            layer.set_text_content(None);
        }
        match (worker, typed) {
            (Some(AuthFailure::BadRecoveryWords(refusal)), _) => {
                let Some(field) = words.get_untracked() else {
                    return;
                };
                if let (RecoveryWordsRefusal::UnknownWord(place), Some(layer)) =
                    (refusal, layer.get_untracked())
                {
                    // The field was read at the submission; it keeps the
                    // words, and the layer under it draws the mark alone.
                    let text = field.value();
                    let skip = usize::try_from(place.position()).unwrap_or(usize::MAX);
                    // The byte range of the word at `skip`, found on the
                    // blanks alone, so a slice never splits a letter.
                    let mut found = None;
                    let mut count = 0_usize;
                    let mut start = None;
                    let ends = std::iter::once((text.len(), ' '));
                    for (at, letter) in text.char_indices().chain(ends) {
                        match (letter.is_whitespace(), start) {
                            (false, None) => start = Some(at),
                            (true, Some(from)) if count == skip => {
                                found = Some((from, at));
                                break;
                            }
                            (true, Some(_)) => {
                                count += 1;
                                start = None;
                            }
                            _ => {}
                        }
                    }
                    let parts = found.and_then(|(start, end)| {
                        Some((text.get(..start)?, text.get(start..end)?, text.get(end..)?))
                    });
                    if let (Some((before, word, after)), Some(document)) =
                        (parts, layer.owner_document())
                    {
                        let _ = layer.append_child(&document.create_text_node(before));
                        if let Ok(mark) = document.create_element("mark") {
                            mark.set_text_content(Some(word));
                            let _ = layer.append_child(&mark);
                        }
                        let _ = layer.append_child(&document.create_text_node(after));
                    }
                }
                let _ = field.focus();
            }
            (Some(AuthFailure::ForeignRecoveryWords), _) => {
                if let Some(field) = words.get_untracked() {
                    let _ = field.focus();
                }
            }
            (Some(_), _) | (None, Some(_)) => {
                if let Some(input) = first.get_untracked() {
                    let _ = input.focus();
                }
            }
            (None, None) => {}
        }
    });
    let words_bad = move || {
        matches!(
            keys.refusal.get(),
            Some(AuthFailure::BadRecoveryWords(_) | AuthFailure::ForeignRecoveryWords)
        )
    };
    let passphrase_bad = Signal::derive(move || {
        if local.get().is_some()
            || matches!(keys.refusal.get(), Some(AuthFailure::WeakPassphrase(_)))
        {
            Validity::Invalid
        } else {
            Validity::Valid
        }
    });
    let quiet = Signal::derive(|| Validity::Valid);
    let open = Signal::derive(|| Entry::Open);
    let face = view! {
        <form
            class="ambre-face ambre-keys ambre-keys-recover"
            on:submit=move |ev: leptos::ev::SubmitEvent| {
                ev.prevent_default();
                submit.run(());
            }
        >
            {crate::before_home::brand()}
            <h1>{ambre_chrome::commands::tr!("Recover your account", "R\u{e9}cup\u{e9}rez votre compte")}</h1>
            <p class="ambre-lede">
                {ambre_chrome::commands::tr!(
                    "Type your 24 recovery words in order, then choose a new passphrase. Your documents and your keys stay as they are.",
                    "Saisissez vos 24 mots de r\u{e9}cup\u{e9}ration dans l'ordre, puis choisissez une nouvelle phrase de passe. Vos documents et vos cl\u{e9}s restent tels quels."
                )}
            </p>
            <div class="ambre-fld">
                <label for="ambre-recover-words">{ambre_chrome::commands::tr!("Recovery words", "Mots de r\u{e9}cup\u{e9}ration")}</label>
                <div class="ambre-marked">
                    <div node_ref=layer class="ambre-marked-layer" aria-hidden="true"></div>
                    <textarea
                        node_ref=words
                        id="ambre-recover-words"
                        class="ambre-keys-words-field"
                        class:bad=words_bad
                        aria-describedby=RECOVER_ALERT.as_str()
                        aria-invalid=move || if words_bad() { "true" } else { "false" }
                        placeholder=ambre_chrome::commands::tr!("24 words, separated by spaces", "24 mots, s\u{e9}par\u{e9}s par des espaces")
                        rows="4"
                        autocomplete="off"
                        autocapitalize="off"
                        spellcheck="false"
                        // A new letter moves the words: the mark goes, and
                        // nothing reads the field.
                        on:input=move |_| {
                            if let Some(layer) = layer.get_untracked() {
                                layer.set_text_content(None);
                            }
                        }
                    ></textarea>
                </div>
            </div>
            {passphrase_field(SecretField::Recover, first, passphrase_bad, open, submit)}
            {passphrase_field(SecretField::RecoverAgain, second, quiet, open, submit)}
            <p id=RECOVER_ALERT.as_str() class="ambre-alert ambre-keys-refusal" role="alert">
                {move || match local.try_get().flatten() {
                    Some(FieldRefusal::Empty) => ambre_chrome::commands::tr!("Type a passphrase.", "Saisissez une phrase de passe.").to_owned(),
                    Some(FieldRefusal::Mismatch) => ambre_chrome::commands::tr!("The two passphrases do not match.", "Les deux phrases de passe ne correspondent pas.").to_owned(),
                    None => keys.refusal.get().map(|cause| ambre_chrome::commands::failure::auth(&cause)).unwrap_or_default(),
                }}
            </p>
            <div class="ambre-face-actions">
                <button type="button" class="ambre-btn ambre-keys-cancel" on:click=move |_| keys.close()>
                    {ambre_chrome::commands::tr!("Cancel", "Annuler")}
                </button>
                <button type="submit" class="ambre-btn ambre-btn-primary ambre-keys-submit">
                    {ambre_chrome::commands::tr!("Recover the account", "R\u{e9}cup\u{e9}rer le compte")}
                </button>
            </div>
        </form>
    };
    crate::before_home::frame(crate::before_home::CardWidth::Wide, face)
}

// -- Tests (wasm tier) -------------------------------------------------------
// The crate is `#![cfg(target_arch = "wasm32")]`; these mount each face into a
// real headless Chrome document (`just test-wasm`).
#[cfg(test)]
mod tests {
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
        assert!(
            ambre_chrome::commands::failure::auth(&AuthFailure::StaleReseal).contains("Try again")
        );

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
        let counter =
            js_sys::Function::new_no_args("window.__prints = (window.__prints || 0) + 1;");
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
        assert!(
            print.contains("body:has(.ambre-words-dialog[open]) * {\n        visibility: hidden;")
        );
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
            let eye: web_sys::HtmlElement =
                input.next_element_sibling().unwrap().dyn_into().unwrap();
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
}
