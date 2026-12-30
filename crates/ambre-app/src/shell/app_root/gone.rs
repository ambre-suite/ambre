//! The cards that take the place of a document. One is gone from the relay,
//! one waits in the trash, one this build does not read, and one needs its
//! invite link.

use super::*;
use crate::chrome_status::Refused;

/// The card of a document the relay no longer holds, in place of the
/// loading screen (`CHROME-486`, `CHROME-487`). A document this device listed
/// names its expiry and its date. A link it never listed names the retention
/// among the causes.
pub(super) fn gone_card(
    docs: RwSignal<Vec<crate::landing::DocItem>>,
    current_doc: RwSignal<Option<Id<Document>>>,
) -> impl IntoView {
    let limits = use_context::<crate::shell::LimitsContext>();
    move || {
        let context = limits?;
        let id = current_doc
            .get()
            .filter(|id| context.gone.get() == Some(*id))?;
        let retention = context.limits.with(|l| l.retention)?;
        let listed = docs.with(|list| {
            list.iter()
                .find(|d| d.document_id == id)
                .map(|d| (d.name.clone(), d.expires_at))
        });
        let (head, body) = match listed {
            Some((name, at)) => (
                ambre_chrome::commands::tr!("This document was deleted"),
                view! {
                    {crate::limits::rule_sentence(retention)}
                    " "
                    <b>{ambre_chrome::ComposedName::or_placeholder(name.as_ref()).into_view()}</b>
                    {[
                        ambre_chrome::commands::tr!(" expired on "),
                        &at.map(|at| crate::limits::Date::of(at).long()).unwrap_or_default(),
                        ".",
                    ]
                    .concat()}
                }
                .into_any(),
            ),
            None => (
                ambre_chrome::commands::tr!("This document cannot be opened"),
                [
                    ambre_chrome::commands::tr!(
                        "It does not exist, you have no access to it, or it expired: "
                    ),
                    &crate::limits::rule_clause(retention),
                ]
                .concat()
                .into_any(),
            ),
        };
        Some(card_view(head, body, Way::Home))
    }
}

/// What a card offers beside the way home.
enum Way {
    /// Nothing more.
    Home,
    /// The restore of a document in the trash.
    Restore(Callback<()>),
    /// The reload of the page.
    Reload,
}

/// A card in place of the content: what became of the document, what the user
/// can do, and the way home.
fn card_view(head: &'static str, body: AnyView, way: Way) -> AnyView {
    let first = match way {
        Way::Home => None,
        Way::Restore(restore) => Some(
            view! {
                <button r#type="button" class="ambre-btn-primary" on:click=move |_| restore.run(())>
                    {crate::home::restore_words()}
                </button>
            }
            .into_any(),
        ),
        Way::Reload => Some(
            view! {
                <button r#type="button" class="ambre-btn-primary" on:click=move |_| crate::platform::reload()>
                    <Icon icon=icondata::LuRotateCw />
                    {ambre_chrome::commands::tr!("Reload")}
                </button>
            }
            .into_any(),
        ),
    };
    view! {
        <div class="ambre-doc-gone">
            <div class="ambre-gone-card" role="alert">
                <h3>{head}</h3>
                <p>{body}</p>
                <div class="ambre-gone-actions">
                    {first}
                    <a class="ambre-gone-home" href="/" rel="external">
                        <Icon icon=icondata::LuHouse />
                        {ambre_chrome::commands::tr!("Ambre home")}
                    </a>
                </div>
            </div>
        </div>
    }
    .into_any()
}

/// The head of the card of a document this page shows nothing of.
pub(crate) fn refused_head(refusal: Refused) -> &'static str {
    match refusal {
        Refused::NeedsLink => ambre_chrome::commands::tr!("Open the invite link once"),
        Refused::Schema(ambre_core::SchemaRefusal::Newer) => {
            ambre_chrome::commands::tr!("This document needs a newer Ambre")
        }
        Refused::Schema(ambre_core::SchemaRefusal::Unreadable) => {
            ambre_chrome::commands::tr!("This document cannot be opened")
        }
    }
}

/// The card of a document this build does not read, in place of its page
/// (`CHROME-756`). It offers a reload, unless the server offers no newer build:
/// it then says whom to ask (`CHROME-754`). A document that needs its invite
/// link asks for it there (`CHROME-763`).
pub(super) fn refused_card(
    docs: RwSignal<Vec<crate::landing::DocItem>>,
    chrome_status: RwSignal<ChromeStatus>,
    current_doc: RwSignal<Option<Id<Document>>>,
) -> impl IntoView {
    use crate::platform::Offered;
    let offered = RwSignal::new(Offered::default());
    let refusal = Memo::new(move |_| {
        chrome_status.with(|status| status.refused.filter(|_| status.gone.is_none()))
    });
    Effect::new(move |_| {
        offered.set(Offered::default());
        if refusal.get() == Some(Refused::Schema(ambre_core::SchemaRefusal::Newer)) {
            leptos::task::spawn_local(async move {
                offered.set(crate::platform::offered_build().await);
            });
        }
    });
    move || {
        let refusal = refusal.get()?;
        let id = current_doc.get()?;
        let name = docs.with(|list| {
            let listed = list.iter().find(|doc| doc.document_id == id);
            ambre_chrome::ComposedName::or_placeholder(listed.and_then(|doc| doc.name.as_ref()))
        });
        Some(match refusal {
            Refused::Schema(refusal) => refused_view(refusal, offered.get(), name),
            Refused::NeedsLink => needs_link_view(),
        })
    }
}

/// The card of a document that waits for its invite link. The document has no
/// name here: nothing of it opens before.
fn needs_link_view() -> AnyView {
    let body = ambre_chrome::commands::tr!(
        "This document was shared with you. To read it, open its invite link here. If you opened it on another of your devices, reload this page. Whoever invited you can send the link again."
    );
    let head = refused_head(Refused::NeedsLink);
    let card = card_view(head, body.into_any(), Way::Reload);
    view! { <div class="ambre-doc-refused">{card}</div> }.into_any()
}

/// The card of `refusal`, for what a reload would bring.
pub(super) fn refused_view(
    refusal: ambre_core::SchemaRefusal,
    offered: crate::platform::Offered,
    name: ambre_chrome::ComposedName,
) -> AnyView {
    use ambre_core::SchemaRefusal;
    let ((before, after), way) = match (refusal, offered) {
        (SchemaRefusal::Newer, crate::platform::Offered::Maybe) => (
            (
                "",
                ambre_chrome::commands::tr!(
                    " was edited with a newer version of Ambre than this page. Nothing is lost. Reload the page to get that version."
                ),
            ),
            Way::Reload,
        ),
        (SchemaRefusal::Newer, crate::platform::Offered::Same) => (
            (
                ambre_chrome::commands::tr!(
                    "This page is the latest version your server offers, and "
                ),
                ambre_chrome::commands::tr!(
                    " was edited with a newer one. Nothing is lost. Ask the person who runs your server to update Ambre."
                ),
            ),
            Way::Home,
        ),
        (SchemaRefusal::Unreadable, _) => (
            (
                ambre_chrome::commands::tr!("This version of Ambre could not read the copy of "),
                ambre_chrome::commands::tr!(
                    " it received. Reload the page. If this message comes back, tell the person who runs your server."
                ),
            ),
            Way::Reload,
        ),
    };
    let body = view! { {before}<b>{name.into_view()}</b>{after} }.into_any();
    let card = card_view(refused_head(Refused::Schema(refusal)), body, way);
    view! { <div class="ambre-doc-refused">{card}</div> }.into_any()
}

/// The card over a document the relay moved to the trash, or erased since
/// (`CHROME-662`). An owner restores it from here.
pub(super) fn trash_card(
    home: crate::home::HomeState,
    chrome_status: RwSignal<ChromeStatus>,
    current_doc: RwSignal<Option<Id<Document>>>,
    to_logic: StoredValue<crate::outbox::ShellOutbox, LocalStorage>,
) -> impl IntoView {
    move || {
        let id = current_doc.get()?;
        let state = chrome_status.get().gone?;
        let card = home.trash.with(|t| t.card(id, state))?;
        let way = if matches!(card, crate::trash::Card::Mine(_)) {
            Way::Restore(Callback::new(move |()| {
                let back = crate::trash::Ask::Trash(ambre_bus::TrashAct::Restore(id));
                let _ = to_logic.with_value(|outbox| crate::home::send(home.trash, outbox, back));
            }))
        } else {
            Way::Home
        };
        Some(card_view(card.head(), card.body().into_any(), way))
    }
}
