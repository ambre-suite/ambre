//! The questions the page asks before a deletion, an `@channel` or the
//! removal of threads it could not prove.

use super::MurmureRelay;
use crate::message::LogicCommand;
use crate::ui::commands::asked_all_title;
use ambre_bus::{Authored, Instant};
use ambre_core::Flag as _;
use ambre_core::StaticKey;
use leptos::prelude::*;

/// The dialog that confirms the deletion the actions of a message asked for
/// (`MURMURE-512`). A deletion cannot be undone, so nothing is sent before
/// Delete. Cancel, Escape and the backdrop send nothing. `now` stamps it.
#[component]
pub fn DeleteConfirm(
    relay: MurmureRelay,
    send: Callback<LogicCommand>,
    now: Callback<(), Instant<Authored>>,
) -> impl IntoView {
    let open = RwSignal::new(ambre_chrome::Openness::Closed);
    Effect::new(move |_| {
        open.set(ambre_chrome::Openness::from_bool(
            relay.deleting.with(Option::is_some),
        ))
    });
    let cancel = move || relay.deleting.set(None);
    let confirm = move |_| {
        if let Some(command) = relay.confirm_delete(now.run(())) {
            send.run(command);
        }
    };
    view! {
        <ambre_chrome::Dialog
            open=open
            on_close=Callback::new(move |()| cancel())
            class={StaticKey::<ambre_core::CssClasses>::new("murmure-delete")}
            label=ambre_commands::shown(&crate::ui::commands::DELETE_TITLE)
        >
            <h2>{ambre_commands::tr!("Delete this message?", "Supprimer ce message\u{a0}?")}</h2>
            <p>{ambre_commands::tr!("It is deleted for every member of the channel. This cannot be undone.", "Il est supprim\u{e9} pour chaque membre du canal. Cette action est irr\u{e9}versible.")}</p>
            // Cancel comes first, so the focus the dialog opens on is never
            // the irreversible choice.
            <div class="ambre-dialog-actions">
                <button class="murmure-delete-cancel" on:click=move |_| cancel()>"Cancel"</button>
                <button class="ambre-btn-danger murmure-delete-confirm" on:click=confirm>
                    {ambre_commands::tr!("Delete", "Supprimer")}
                </button>
            </div>
        </ambre_chrome::Dialog>
    }
}

/// The dialog an `@channel` past the member threshold opens (`MURMURE-557`).
/// Nothing leaves before Send. Cancel, Escape and the backdrop give the
/// draft back to its composer (`MURMURE-558`). `now` stamps the send.
#[component]
pub fn ChannelMentionConfirm(
    relay: MurmureRelay,
    send: Callback<LogicCommand>,
    now: Callback<(), Instant<Authored>>,
) -> impl IntoView {
    let open = RwSignal::new(ambre_chrome::Openness::Closed);
    Effect::new(move |_| {
        open.set(ambre_chrome::Openness::from_bool(
            relay.asking_all.with(Option::is_some),
        ))
    });
    let title = move || {
        relay
            .asking_all
            .with(|asked| asked.as_ref().map(|a| asked_all_title(a.members)))
    };
    let confirm = move |_| {
        if let Some(command) = relay.confirm_all(now.run(())) {
            send.run(command);
        }
    };
    view! {
        <ambre_chrome::Dialog
            open=open
            on_close=Callback::new(move |()| relay.cancel_all())
            class={StaticKey::<ambre_core::CssClasses>::new("murmure-all")}
            label=ambre_commands::tr!("Mention the whole channel", "Mentionner tout le canal")
        >
            <h2>{title}</h2>
            <p>{ambre_commands::tr!("Each member of the channel is notified of this message.", "Chaque membre du canal est notifi\u{e9} de ce message.")}</p>
            // Cancel comes first, so the focus the dialog opens on notifies
            // nobody.
            <div class="ambre-dialog-actions">
                <button class="murmure-all-cancel" on:click=move |_| relay.cancel_all()>
                    {ambre_commands::tr!("Cancel", "Annuler")}
                </button>
                <button class="ambre-btn-primary murmure-all-confirm" on:click=confirm>
                    {ambre_commands::tr!("Send", "Envoyer")}
                </button>
            </div>
        </ambre_chrome::Dialog>
    }
}

/// The dialog a removal opens when it set threads apart (`MURMURE-737`). It
/// names each thread, and says the relay holds no proof of its link.
/// Nothing leaves before Erase. Keep, Escape and the backdrop send nothing,
/// and the removal stays undone (`MURMURE-738`).
#[component]
pub fn UnprovenThreadsConfirm(relay: MurmureRelay, send: Callback<LogicCommand>) -> impl IntoView {
    let open = RwSignal::new(ambre_chrome::Openness::Closed);
    Effect::new(move |_| {
        open.set(ambre_chrome::Openness::from_bool(
            relay.unproven.with(Option::is_some),
        ))
    });
    let keep = move || relay.unproven.set(None);
    let threads = move || {
        relay.unproven.with(|unproven| {
            unproven
                .iter()
                .flat_map(|(_, threads)| threads.iter().map(|t| view! { <li>{t.to_string()}</li> }))
                .collect::<Vec<_>>()
        })
    };
    let confirm = move |_| {
        if let Some(command) = relay.confirm_unproven() {
            send.run(command);
        }
    };
    view! {
        <ambre_chrome::Dialog
            open=open
            on_close=Callback::new(move |()| keep())
            class={StaticKey::<ambre_core::CssClasses>::new("murmure-unproven")}
            label="Threads with no proof"
        >
            <h2>"Erase these threads to finish the removal?"</h2>
            <p>
                "The relay did not list these threads, and holds no proof that it linked them. "
                "A member may have named them, or the relay may hide them. "
                "Erase loses their history. Keep leaves the member in the channel."
            </p>
            <ul class="murmure-unproven-threads">{threads}</ul>
            // Keep comes first, so the focus the dialog opens on is never the
            // irreversible choice.
            <div class="ambre-dialog-actions">
                <button class="murmure-unproven-keep" on:click=move |_| keep()>"Keep"</button>
                <button class="ambre-btn-danger murmure-unproven-erase" on:click=confirm>
                    "Erase"
                </button>
            </div>
        </ambre_chrome::Dialog>
    }
}
