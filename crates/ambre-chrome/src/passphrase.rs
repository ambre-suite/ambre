// ambre-chrome/src/passphrase.rs
// ============================================================================
// The passphrase prompt of a sealed `.ambre` file (ambre-spec-docfile.md
// section 5).
//
// App-agnostic, like the container it serves. One operation seals a board and a
// workbook, so one dialog asks for the passphrase. The text never leaves this
// component except through `on_submit` -- not into a store, not into a URL, and
// not into a log line.
// ============================================================================

use crate::Show;
use ambre_core::{Confidential, Passphrase};
use leptos::prelude::*;

use crate::Dialog;

/// What the prompt is for, which decides how many fields it shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PassphraseIntent {
    /// Sealing a file: the prompt takes the passphrase twice, and the two must
    /// match. A typo here is unrecoverable, because nothing else can open the
    /// file. So the confirmation is a rule of the surface, not a courtesy
    /// (`DOCFILE-015`).
    Seal,
    /// Opening a file: one field, and the attempt reports a wrong answer.
    Open,
}

/// Whether the prompt may submit what the user typed, and the message to show
/// when it may not.
///
/// A pure function rather than three lines inside the click handler. It is the
/// only rule this component makes, and the handler around it is DOM glue. A
/// prompt that lets a mismatched confirmation through seals the file under a
/// passphrase the user never meant. Both spellings derive a key, both seal, and
/// nothing downstream can notice (`DOCFILE-015`). An empty confirmation is the same
/// mistake as a mismatched one, and the message says so rather than counting
/// characters at the user. The account setup of the launcher holds its two
/// fields to the same rule (`CHROME-098`).
///
/// # Errors
///
/// The refusal the prompt shows: an empty first field, or a seal whose
/// confirmation differs.
pub fn vet(
    first: &Confidential<Passphrase>,
    second: &Confidential<Passphrase>,
    intent: PassphraseIntent,
) -> Result<(), PassphraseRefusal> {
    if first.is_empty() {
        return Err(PassphraseRefusal::Empty);
    }
    if intent == PassphraseIntent::Seal && !first.matches(second) {
        return Err(PassphraseRefusal::Mismatch);
    }
    Ok(())
}

/// Why the prompt holds a submission back.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PassphraseRefusal {
    /// Nothing typed in the first field.
    Empty,
    /// A seal whose confirmation differs from the first field.
    Mismatch,
}

impl PassphraseRefusal {
    /// The line the prompt shows under its fields.
    pub fn message(self) -> &'static str {
        match self {
            Self::Empty => {
                ambre_commands::tr!("Type a passphrase.", "Saisissez une phrase de passe.")
            }
            Self::Mismatch => ambre_commands::tr!(
                "The two passphrases do not match.",
                "Les deux phrases de passe ne correspondent pas."
            ),
        }
    }
}

/// The line under the fields: the prompt's own refusal, else the weakness
/// the Sync worker named for the last passphrase, else nothing.
///
/// The prompt's own refusal wins, because it answers what is typed now. The
/// worker's refusal answers the passphrase already sent (`DOCFILE-022`).
pub fn prompt_line(
    own: Option<PassphraseRefusal>,
    worker: Option<ambre_core::PassphraseWeakness>,
) -> &'static str {
    match (own, worker) {
        (Some(refusal), _) => refusal.message(),
        (None, Some(weakness)) => ambre_commands::failure::weakness(weakness),
        (None, None) => "",
    }
}

/// A modal that asks for one passphrase.
///
/// Submitting hands the text to `on_submit` and closes; cancelling (Escape, the
/// backdrop, the button) closes and emits nothing. The text lives in the two
/// inputs alone. A submission reads each once into a wiping type, and every
/// close empties them (`DOCFILE-023`). So a reopened dialog never shows the
/// last one's text. The Sync worker may
/// refuse a passphrase. A caller that reopens the prompt then sets
/// `weakness`, and the line says why until the person types or cancels.
#[component]
pub fn PassphraseDialog(
    /// Visibility, owned by the caller (the command that opens it).
    open: RwSignal<crate::Openness>,
    /// Seal or open: the two differ only by the confirmation field and the
    /// wording.
    intent: PassphraseIntent,
    /// The passphrase the user settled on. Fired once per submission.
    #[prop(into)]
    on_submit: Callback<Confidential<Passphrase>>,
    /// The weakness the Sync worker named for the last passphrase sent, if
    /// the caller tracks one (`DOCFILE-022`).
    #[prop(optional)]
    weakness: Option<RwSignal<Option<ambre_core::PassphraseWeakness>>>,
) -> impl IntoView {
    let first = NodeRef::<leptos::html::Input>::new();
    let second = NodeRef::<leptos::html::Input>::new();
    let error = RwSignal::new(None::<PassphraseRefusal>);
    let sealing = intent == PassphraseIntent::Seal;
    let forget_weakness = move || {
        if let Some(weakness) = weakness {
            weakness.set(None);
        }
    };

    let clear = move || {
        empty_field(first);
        empty_field(second);
        error.set(None);
        forget_weakness();
    };

    let submit = move || {
        // A refused submission keeps nothing either: the person types again.
        let typed = take_field(first);
        let confirmed = take_field(second);
        if let Err(refusal) = vet(&typed, &confirmed, intent) {
            error.set(Some(refusal));
            return;
        }
        on_submit.run(typed);
        clear();
        open.set(crate::Openness::Closed);
    };

    // Enter submits from either field: the second field is the natural place to
    // press it, and the first is where a one-field prompt ends.
    let on_key = move |ev: web_sys::KeyboardEvent| {
        if ev.key() == "Enter" {
            submit();
        }
    };

    let heading = if sealing {
        ambre_commands::tr!(
            "Save to an encrypted file",
            "Enregistrer dans un fichier chiffr\u{e9}"
        )
    } else {
        ambre_commands::tr!("Open an encrypted file", "Ouvrir un fichier chiffr\u{e9}")
    };
    let note = if sealing {
        ambre_commands::tr!(
            "This passphrase is the only way to open the file. Ambre cannot recover it, \
         and it is not your account passphrase.",
            "Cette phrase de passe est le seul moyen d'ouvrir le fichier. Ambre ne peut pas la r\u{e9}cup\u{e9}rer, et ce n'est pas la phrase de passe de votre compte."
        )
    } else {
        ambre_commands::tr!(
            "Type the passphrase this file was sealed with.",
            "Saisissez la phrase de passe qui a scell\u{e9} ce fichier."
        )
    };

    view! {
        <Dialog
            open=open
            class={ambre_core::StaticKey::<ambre_core::CssClasses>::new("ambre-passphrase")}
            on_close=Callback::new(move |()| clear())
        >
            <div class="ambre-passphrase-panel">
                <h2>{heading}</h2>
                <p class="ambre-passphrase-note">{note}</p>
                <input
                    type="password"
                    autocomplete="new-password"
                    placeholder=ambre_commands::tr!("Passphrase", "Phrase de passe")
                    node_ref=first
                    on:input=move |_| {
                        error.set(None);
                        forget_weakness();
                    }
                    on:keydown=on_key
                />
                <Show when=move || sealing>
                    <input
                        type="password"
                        autocomplete="new-password"
                        placeholder=ambre_commands::tr!("Passphrase again", "Phrase de passe, \u{e0} nouveau")
                        node_ref=second
                        on:input=move |_| {
                            error.set(None);
                            forget_weakness();
                        }
                        on:keydown=on_key
                    />
                </Show>
                <p class="ambre-passphrase-error" aria-live="polite">
                    {move || prompt_line(error.get(), weakness.and_then(|w| w.get()))}
                </p>
                <div class="ambre-dialog-actions">
                    <button on:click=move |_| {
                        clear();
                        open.set(crate::Openness::Closed);
                    }>{ambre_commands::tr!("Cancel", "Annuler")}</button>
                    <button on:click=move |_| submit()>
                        {if sealing { ambre_commands::tr!("Save", "Enregistrer") } else { ambre_commands::tr!("Open", "Ouverts") }}
                    </button>
                </div>
            </div>
        </Dialog>
    }
}

/// Reads `field` once into a wiping type and empties it, so its text
/// outlives the submission nowhere on this thread (`DOCFILE-023`). A field the
/// prompt does not render reads empty.
fn take_field(field: NodeRef<leptos::html::Input>) -> Confidential<Passphrase> {
    let Some(input) = field.get_untracked() else {
        return Confidential::<Passphrase>::new(String::new());
    };
    let typed = Confidential::<Passphrase>::new(input.value());
    input.set_value("");
    typed
}

/// Empties `field`, when the prompt renders it.
fn empty_field(field: NodeRef<leptos::html::Input>) {
    if let Some(input) = field.get_untracked() {
        input.set_value("");
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "passphrase_tests.rs"]
mod tests;
