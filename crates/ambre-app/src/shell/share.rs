// ambre-app/src/shell/share.rs
// The link of the last invite (`SYNC-245`), in the share dialog and in the
// toolbar of a Murmure page.

use ambre_chrome::Show;
use ambre_core::id::{Document, Id};
use ambre_core::{FixedBytes, InviterPin};
use leptos::prelude::*;
use wasm_bindgen_futures::JsFuture;

/// The last invite this page sent: the document it shares, and the pin of
/// the inviter's signing key its link carries (`SYNC-208`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct InviteLink {
    pub(crate) document_id: Id<Document>,
    pub(crate) inviter: FixedBytes<InviterPin>,
}

/// How the last click on the copy button ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CopyOutcome {
    /// The link is on the clipboard.
    Copied,
    /// The browser refused the write.
    Refused,
}

/// The link of the last invite, when it shares the document the dialog is
/// on, with a copy button (`SYNC-245`).
#[component]
pub(crate) fn ShareInviteLink(
    link: RwSignal<Option<InviteLink>>,
    #[prop(into)] current_doc: Signal<Option<Id<Document>>>,
) -> impl IntoView {
    let shown = Signal::derive(move || {
        link.get()
            .filter(|l| current_doc.get() == Some(l.document_id))
    });
    view! { <InviteLinkField shown=shown /> }
}

/// The link of the last invite into a space of a Murmure page, with a copy
/// button and a button that puts it away (`SYNC-245`). A Murmure page binds
/// no document, so the link is the page's own address with the pin. The
/// invitee's page roots every Murmure open of its session on that pin
/// (`SYNC-236`).
#[component]
pub(crate) fn MurmureInviteLink(link: RwSignal<Option<InviteLink>>) -> impl IntoView {
    view! {
        <Show when=move || link.with(Option::is_some)>
            <div class="murmure-invite-link">
                <InviteLinkField shown=Signal::from(link) />
                <button
                    r#type="button"
                    class="ambre-btn-secondary murmure-invite-link-close"
                    on:click=move |_| link.set(None)
                >
                    {ambre_chrome::commands::tr!("Close")}
                </button>
            </div>
        </Show>
    }
}

/// The field that shows the invite link `shown` names, and its copy button.
/// The copy runs inside the click: a browser that asks a fresh user
/// activation, as Firefox does, refuses a write outside one. A refused copy
/// says so, and the field stays there to select by hand.
#[component]
fn InviteLinkField(shown: Signal<Option<InviteLink>>) -> impl IntoView {
    let shown = move || shown.get();
    // The address of the link: the path of the page, which shows the document
    // the link shares, then the fragment that carries the pin. The text stays
    // inside this view: the field shows it and the click copies it.
    let invite_address = |inviter: &FixedBytes<InviterPin>| {
        let location = web_sys::window()?.location();
        Some(format!(
            "{}{}{}",
            location.origin().ok()?,
            location.pathname().ok()?,
            crate::route::invite_fragment(inviter)
        ))
    };
    // The outcome names its link, so a later invite starts with no outcome.
    let outcome = RwSignal::new(None::<(InviteLink, CopyOutcome)>);
    let on_copy = move |_| {
        let Some(copied) = shown() else {
            return;
        };
        let (Some(address), Some(window)) = (invite_address(&copied.inviter), web_sys::window())
        else {
            return;
        };
        let write = window.navigator().clipboard().write_text(&address);
        wasm_bindgen_futures::spawn_local(async move {
            let ended = match JsFuture::from(write).await {
                Ok(_) => CopyOutcome::Copied,
                Err(_) => CopyOutcome::Refused,
            };
            outcome.set(Some((copied, ended)));
        });
    };
    view! {
        <Show when=move || shown().is_some()>
            <div class="ambre-share-link">
                <label class="ambre-share-link-label">
                    {ambre_chrome::commands::tr!("Send this invite link to the person you invited")}
                    <input
                        r#type="text"
                        readonly=true
                        class="ambre-share-link-input"
                        prop:value=move || {
                            shown().and_then(|l| invite_address(&l.inviter)).unwrap_or_default()
                        }
                        on:focus=move |ev| {
                            let input: web_sys::HtmlInputElement = event_target(&ev);
                            input.select();
                        }
                    />
                </label>
                <button r#type="button" class="ambre-btn-secondary ambre-share-link-copy" on:click=on_copy>
                    {ambre_chrome::commands::tr!("Copy link")}
                </button>
                <span class="ambre-share-link-outcome" role="status">
                    {move || match outcome.get() {
                        Some((l, CopyOutcome::Copied)) if shown() == Some(l) => ambre_chrome::commands::tr!("Copied"),
                        Some((l, CopyOutcome::Refused)) if shown() == Some(l) => {
                            ambre_chrome::commands::tr!("The browser refused the copy: select the link and copy it.")
                        }
                        _ => "",
                    }}
                </span>
            </div>
        </Show>
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "share_tests.rs"]
mod tests;
