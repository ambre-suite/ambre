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

/// The link that asks the Sync worker for a passphrase, on a form that sets
/// a new one (`CHROME-594`, `ZK-062`). The worker draws the words: this
/// thread holds no list and no draw. [`fill_offer`] writes the answer.
pub(crate) fn offer_link(to_logic: ShellOutbox) -> impl IntoView {
    view! {
        <button
            type="button"
            class="ambre-link ambre-offer"
            on:click=move |_| {
                to_logic.send(LogicCommand::Rest {
                    id: ambre_bus::next_request(),
                    cmd: RestCommand::OfferPassphrase,
                });
            }
        >
            {ambre_chrome::commands::tr!("Suggest six random words", "Proposer six mots al\u{e9}atoires")}
        </button>
    }
}

/// Writes the passphrase the Sync worker offered into both new fields of the
/// form shown, and shows it, so the person reads the words (`CHROME-594`).
/// Typing over them still works. One form shows at a time, and only a form
/// with the link asked. No signal holds the words on the way
/// (`CHROME-100`).
pub fn fill_offer(offer: &Confidential<Passphrase>) {
    use wasm_bindgen::JsCast;
    let fields = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| {
            document
                .query_selector_all(".ambre-keys-passphrase,.ambre-keys-confirm")
                .ok()
        });
    let Some(fields) = fields else {
        return;
    };
    for place in 0..fields.length() {
        let Some(input) = fields
            .item(place)
            .and_then(|node| node.dyn_into::<web_sys::HtmlInputElement>().ok())
        else {
            continue;
        };
        offer.present_offer(|text| input.set_value(text));
        // A field with a Show control shows through it, so the control reads
        // pressed. The passphrase form has none: its field turns itself.
        let eye = input
            .next_element_sibling()
            .and_then(|eye| eye.dyn_into::<web_sys::HtmlElement>().ok())
            .filter(|eye| eye.has_attribute("aria-pressed"));
        match eye {
            Some(eye) if eye.get_attribute("aria-pressed").as_deref() == Some("false") => {
                eye.click();
            }
            Some(_) => {}
            None => input.set_type("text"),
        }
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
    let to_offer = to_logic.clone();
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
            {offer_link(to_offer)}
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
    let to_offer = to_logic.clone();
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
            {offer_link(to_offer)}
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
/// The unit tests of this module.
#[cfg(test)]
#[path = "account_tests.rs"]
mod tests;
