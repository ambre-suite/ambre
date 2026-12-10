//! A document card of the list: its tile, its name, its relative time and its
//! shared badge, with the inline rename and the confirmed delete.

use ambre_bus::{DocType, RestCommand};
use ambre_core::id::{Document, Id};
use ambre_logic::app::LogicCommand;
use leptos::prelude::*;
use leptos_router::hooks::use_navigate;

use ambre_chrome::{ComposedName, Toasts};

use crate::DocItem;
use crate::landing::open_document;
use ambre_core::Flag as _;
use ambre_core::{Instant, Relayed, Sec, UnixMs};

/// One document card: type-icon tile + name (or "Untitled") + relative time +
/// shared badge. It carries inline rename and a delete that routes through
/// the confirmation dialog.
pub(super) fn doc_card(
    d: DocItem,
    docs: RwSignal<Vec<DocItem>>,
    to_logic: crate::outbox::ShellOutbox,
    pending_delete: RwSignal<Option<(Id<Document>, ComposedName)>>,
    booted: DocType,
    toasts: Toasts,
) -> impl IntoView {
    let doc_type = d.doc_type;
    let id = d.document_id;
    let shared = d.member_count.is_shared();
    let updated_at = d.updated_at;
    let display_name = d.name.clone();

    // Inline-rename editing state, seeded with the current name.
    let editing = RwSignal::new(false);
    let edit_value = RwSignal::new(
        d.name
            .as_ref()
            .map(|n| n.as_str().to_owned())
            .unwrap_or_default(),
    );

    let on_open = {
        let navigate = use_navigate();
        move |_| {
            if !editing.get() {
                open_document(&navigate, doc_type, id, booted);
            }
        }
    };

    let commit_rename = {
        let to_logic = to_logic.clone();
        move || {
            // A name past its budget makes no `Name`. It is refused here, with
            // the field left open to shorten it, rather than cut or sent to
            // fail (`SYNC-178`).
            let Ok(name) =
                ambre_core::Validated::<ambre_core::Name>::parse(edit_value.get().trim())
            else {
                toasts.warning(ambre_core::NAME_TOO_LONG);
                return;
            };
            editing.set(false);
            if !ambre_core::name_is_empty(&name) {
                let sent = to_logic.send(LogicCommand::Rest {
                    id: ambre_bus::next_request(),
                    cmd: RestCommand::RenameDocument {
                        document_id: id,
                        name: name.clone(),
                    },
                });
                // Optimistic update -- the relay also re-lists on `DocumentRenamed`.
                // A refused rename keeps the old name on the card (`BUS-018`).
                if sent.accepted() {
                    docs.update(|v| {
                        if let Some(item) = v.iter_mut().find(|x| x.document_id == id) {
                            item.name = Some(name);
                        }
                    });
                }
            }
        }
    };

    view! {
        <li class="ambre-doc-item">
            <span class=format!("ambre-doc-icon ambre-doc-icon-{}", doc_type.name().to_lowercase())>
                {doc_type.icon()}
            </span>
            <div class="ambre-doc-main" on:click=on_open>
                <Show
                    when=move || editing.get()
                    fallback=move || card_name(display_name.clone())
                >
                    {
                        let commit_rename = commit_rename.clone();
                        view! {
                            <input
                                class="ambre-doc-rename-input"
                                prop:value=move || edit_value.get()
                                on:click=|e| e.stop_propagation()
                                on:input=move |e| edit_value.set(event_target_value(&e))
                                on:keydown={
                                    let commit_rename = commit_rename.clone();
                                    move |e| {
                                        if e.key() == "Enter" {
                                            commit_rename();
                                        } else if e.key() == "Escape" {
                                            editing.set(false);
                                        }
                                    }
                                }
                                on:blur=move |_| commit_rename()
                            />
                        }
                    }
                </Show>
                <span class="ambre-doc-meta">
                    {rel_time(updated_at)}
                    <Show when=move || shared>
                        <span class="ambre-doc-shared">"Shared"</span>
                    </Show>
                </span>
            </div>
            <div class="ambre-doc-actions">
                <button
                    class="ambre-doc-action"
                    title=ambre_chrome::commands::tr!("Rename", "Renommer")
                    on:click=move |e| {
                        e.stop_propagation();
                        edit_value.set(
                            docs.get_untracked()
                                .iter()
                                .find(|x| x.document_id == id)
                                .and_then(|x| x.name.as_ref().map(|n| n.as_str().to_owned()))
                                .unwrap_or_default(),
                        );
                        editing.set(true);
                    }
                >
                    {ambre_chrome::commands::tr!("Rename", "Renommer")}
                </button>
                <button
                    class="ambre-doc-action ambre-doc-action-danger"
                    title=ambre_chrome::commands::tr!("Delete", "Supprimer")
                    on:click=move |e| {
                        e.stop_propagation();
                        let label = docs.with_untracked(|list| {
                            let doc = list.iter().find(|x| x.document_id == id);
                            ComposedName::or_placeholder(doc.and_then(|x| x.name.as_ref()))
                        });
                        pending_delete.set(Some((id, label)));
                    }
                >
                    {ambre_chrome::commands::tr!("Delete", "Supprimer")}
                </button>
            </div>
        </li>
    }
}

/// A card's name: the decrypted name (`CHROME-036`), or a dimmed placeholder.
///
/// It takes the name alone, so no fallback can reach for the identifier or
/// the kind (`CHROME-079`). The text is a [`ComposedName`], which no rename
/// can take back (`CHROME-080`).
pub(super) fn card_name(name: Option<ambre_core::Validated<ambre_core::Name>>) -> impl IntoView {
    let named = name.as_ref().is_some_and(|n| !n.as_str().trim().is_empty());
    let class = if named {
        "ambre-doc-name"
    } else {
        "ambre-doc-name ambre-doc-name-untitled"
    };
    let shown = ComposedName::or_placeholder(name.as_ref());
    view! { <span class=class>{shown.into_view()}</span> }
}

/// The confirmation every delete passes through (`CHROME-041`).
///
/// A card only sets `pending`: the modal names the target, and only its
/// confirming action runs `on_confirm`. Cancel, Escape and the backdrop clear
/// `pending` and dispatch nothing.
#[component]
pub(super) fn DeleteConfirm(
    /// The document a card asked to delete, with the name to confirm against.
    pending: RwSignal<Option<(Id<Document>, ComposedName)>>,
    /// The dispatch, run with the confirmed document.
    on_confirm: Callback<Id<Document>>,
) -> impl IntoView {
    let open = RwSignal::new(ambre_chrome::Openness::Closed);
    Effect::new(move |_| open.set(ambre_chrome::Openness::from_bool(pending.get().is_some())));
    let on_close = Callback::new(move |()| pending.set(None));
    let confirm = move |_| {
        if let Some((document_id, _)) = pending.get_untracked() {
            on_confirm.run(document_id);
        }
        pending.set(None);
    };
    view! {
        <ambre_chrome::Dialog
            open=open
            on_close=on_close
            class={ambre_core::StaticKey::<ambre_core::CssClasses>::new("ambre-confirm-dialog")}
        >
            <h3>{ambre_chrome::commands::tr!("Delete document?", "Supprimer le document\u{a0}?")}</h3>
            <p>
                "\""
                {move || pending.get().map(|(_, label)| label.into_view())}
                {ambre_chrome::commands::tr!(
                    "\" will be permanently deleted. This cannot be undone.",
                    "\" sera supprim\u{e9} d\u{e9}finitivement. Cette action est irr\u{e9}versible."
                )}
            </p>
            <div class="ambre-confirm-actions">
                <button class="ambre-btn-secondary" on:click=move |_| pending.set(None)>
                    {ambre_chrome::commands::tr!("Cancel", "Annuler")}
                </button>
                <button class="ambre-btn-danger" on:click=confirm>
                    {ambre_chrome::commands::tr!("Delete", "Supprimer")}
                </button>
            </div>
        </ambre_chrome::Dialog>
    }
}

/// Formats the relay's last write as a coarse relative time ("2 h ago"). No
/// relay time renders as an empty string rather than a fake date.
///
/// The reader's clock meets the relay's through `Instant::age_at` alone, for
/// display: a reader whose clock runs behind reads "just now".
pub(super) fn rel_time(updated_at: Option<Instant<Relayed>>) -> String {
    let Some(updated_at) = updated_at else {
        return String::new();
    };
    let now = Instant::<UnixMs>::new(js_sys::Date::now() as u64);
    let age_s = updated_at.age_at(now).to_floor::<Sec>().get();
    if age_s < 60 {
        ambre_chrome::commands::tr!("just now", "\u{e0} l'instant").to_owned()
    } else if age_s < 3600 {
        ambre_chrome::commands::trf!("{} min ago", "il y a {}\u{a0}min", age_s / 60)
    } else if age_s < 86_400 {
        ambre_chrome::commands::trf!("{} h ago", "il y a {}\u{a0}h", age_s / 3600)
    } else if age_s < 2_592_000 {
        ambre_chrome::commands::trf!("{} d ago", "il y a {}\u{a0}j", age_s / 86_400)
    } else {
        ambre_chrome::commands::trf!("{} mo ago", "il y a {}\u{a0}mois", age_s / 2_592_000)
    }
}
