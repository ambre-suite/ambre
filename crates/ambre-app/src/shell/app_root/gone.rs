//! The cards that take the place of a document: one the relay no longer
//! holds, and one that waits in the trash.

use super::*;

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
        Some(card_view(head, body, None))
    }
}

/// A card in place of the content: what became of the document, the restore
/// if the user can ask one, and the way home.
fn card_view(head: &'static str, body: AnyView, restore: Option<Callback<()>>) -> AnyView {
    view! {
        <div class="ambre-doc-gone">
            <div class="ambre-gone-card" role="alert">
                <h3>{head}</h3>
                <p>{body}</p>
                <div class="ambre-gone-actions">
                    {restore.map(|restore| view! {
                        <button r#type="button" class="ambre-btn-primary" on:click=move |_| restore.run(())>
                            {crate::home::restore_words()}
                        </button>
                    })}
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
        let restore = matches!(card, crate::trash::Card::Mine(_)).then(|| {
            Callback::new(move |()| {
                let back = crate::trash::Ask::Trash(ambre_bus::TrashAct::Restore(id));
                let _ = to_logic.with_value(|outbox| crate::home::send(home.trash, outbox, back));
            })
        });
        Some(card_view(card.head(), card.body().into_any(), restore))
    }
}
