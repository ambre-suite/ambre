// ambre-app/src/shell/share.rs
// The member list of the share dialog. Each row carries the member's role and
// what the signed-in user may do there. They revoke another member, or leave
// the document from their own row (`SYNC-141`). Every action leaves as a
// `RestCommand` through `send`, so a test reads the command without a worker.
// Under the list, the dialog shows the link of the last invite (`SYNC-245`).

use ambre_bus::{MemberInfo, MemberStanding, RestCommand, Role};
use ambre_chrome::{ChoiceRow, ChoiceView, For, Show};
use ambre_core::id::{Document, Id, User};
use ambre_core::index::Pos;
use ambre_core::{FixedBytes, InviterPin};
use leptos::prelude::*;
use wasm_bindgen_futures::JsFuture;

/// What the signed-in user may do on one row of the member list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowAction {
    /// Another member's row: revoke their access.
    Revoke,
    /// The user's own row, when they do not own the document: leave it.
    Leave,
    /// The user's own row as an owner. An owner cannot leave what they own, and
    /// revoking themselves would be a departure that chooses the next key.
    None,
}

/// The action a row offers, from whose row it is and the role it holds. A row
/// read before the session is known is treated as another member's.
pub(crate) fn row_action(member: Id<User>, role: Role, me: Option<Id<User>>) -> RowAction {
    match me {
        Some(me) if me == member && role == Role::Owner => RowAction::None,
        Some(me) if me == member => RowAction::Leave,
        _ => RowAction::Revoke,
    }
}

/// The mark a row carries when the signed membership log does not vouch for
/// it (`SYNC-108`). A verified row carries none.
fn standing_badge(standing: MemberStanding) -> Option<impl IntoView> {
    let (label, title) = match standing {
        MemberStanding::Verified => return None,
        MemberStanding::Unverified => (
            ambre_chrome::commands::tr!("Unverified"),
            ambre_chrome::commands::tr!(
                "No signed entry links this member to the document's creator"
            ),
        ),
        MemberStanding::Revoked => (
            ambre_chrome::commands::tr!("Revoked"),
            ambre_chrome::commands::tr!("A signed entry removed this member"),
        ),
    };
    Some(view! { <span class="ambre-share-member-standing" title=title>{label}</span> })
}

/// The roles a document grants, in the order the list offers them.
const ROLES: [Role; 3] = [Role::Editor, Role::Viewer, Role::Owner];

/// The list of the roles of a document. It shows the role held, so a pick the
/// relay refuses leaves the list on the true one.
#[component]
pub(super) fn RoleList(
    /// The role the list shows.
    #[prop(into)]
    role: Signal<Role>,
    /// What a pick asks for.
    on_pick: Callback<Role>,
) -> impl IntoView {
    let choices = vec![
        ChoiceView::text(ambre_chrome::commands::tr!("Editor")),
        ChoiceView::text(ambre_chrome::commands::tr!("Viewer")),
        ChoiceView::text(ambre_chrome::commands::tr!("Owner")),
    ];
    let selected = Signal::derive(move || {
        let held = role.get();
        let at = ROLES.iter().position(|one| *one == held);
        at.map(Pos::<ChoiceRow>::from_usize)
    });
    let pick = Callback::new(move |row: Pos<ChoiceRow>| {
        if let Some(role) = row.to_index().and_then(|at| ROLES.get(at)) {
            on_pick.run(*role);
        }
    });
    view! {
        <ambre_chrome::Select
            label=ambre_chrome::commands::tr!("Role")
            choices=choices
            selected=selected
            on_pick=pick
        />
    }
}

/// The members of the current document, one row each. `send` takes every
/// command a row issues; the caller stamps it with a request id.
#[component]
pub(crate) fn ShareMembers(
    members: RwSignal<Vec<MemberInfo>>,
    me: RwSignal<Option<Id<User>>>,
    current_doc: RwSignal<Option<Id<Document>>>,
    send: Callback<RestCommand>,
) -> impl IntoView {
    // A departure takes a second click: it cannot be undone from this side,
    // since only an owner can invite the user back.
    let confirm_leave = RwSignal::new(false);
    view! {
        <ul class="ambre-share-members">
            <For each=move || members.get() key=|m| m.user_id let:member>
                {
                    let uid = member.user_id;
                    // The row outlives a change of the list, so that its role
                    // list keeps the focus. It reads what can change from it.
                    let held = Memo::new(move |_| {
                        members.with(|all| {
                            all.iter()
                                .find(|m| m.user_id == uid)
                                .map_or((member.role, member.standing), |m| (m.role, m.standing))
                        })
                    });
                    let role = move || held.get().0;
                    let on_role = Callback::new(move |role| {
                        if let Some(document_id) = current_doc.get_untracked() {
                            send.run(RestCommand::UpdateDocumentMemberRole {
                                document_id,
                                user_id: uid,
                                role,
                            });
                        }
                    });
                    let action = move || row_action(uid, role(), me.get());
                    view! {
                        <li>
                            <span class="ambre-share-member-name">
                                {member.display_name.as_str().to_owned()}
                                {move || standing_badge(held.get().1)}
                            </span>
                            <span class="ambre-share-member-email">{member.email.as_str().to_owned()}</span>
                            <RoleList role=Signal::derive(role) on_pick=on_role />
                            {move || match action() {
                                RowAction::Revoke => view! {
                                    <button
                                        class="ambre-share-revoke"
                                        title=ambre_chrome::commands::tr!("Revoke access")
                                        aria-label=ambre_chrome::commands::tr!("Revoke access")
                                        on:click=move |_| {
                                            if let Some(document_id) = current_doc.get_untracked() {
                                                send.run(RestCommand::RevokeFromDocument {
                                                    document_id,
                                                    user_id: uid,
                                                });
                                            }
                                        }
                                    >
                                        {ambre_chrome::commands::tr!("Revoke")}
                                    </button>
                                }
                                .into_any(),
                                RowAction::Leave => view! {
                                    <Show
                                        when=move || confirm_leave.get()
                                        fallback=move || view! {
                                            <button
                                                class="ambre-share-leave"
                                                title=ambre_chrome::commands::tr!("Leave this document")
                                                on:click=move |_| confirm_leave.set(true)
                                            >
                                                {ambre_chrome::commands::tr!("Leave")}
                                            </button>
                                        }
                                    >
                                        <span class="ambre-share-leave-ask">
                                            {ambre_chrome::commands::tr!("Only an owner can invite you back.")}
                                        </span>
                                        <button
                                            class="ambre-share-leave-confirm"
                                            on:click=move |_| {
                                                confirm_leave.set(false);
                                                if let Some(document_id) = current_doc.get_untracked() {
                                                    send.run(RestCommand::LeaveDocument { document_id });
                                                }
                                            }
                                        >
                                            {ambre_chrome::commands::tr!("Leave document")}
                                        </button>
                                        <button on:click=move |_| confirm_leave.set(false)>
                                            {ambre_chrome::commands::tr!("Cancel")}
                                        </button>
                                    </Show>
                                }
                                .into_any(),
                                RowAction::None => ().into_any(),
                            }}
                        </li>
                    }
                }
            </For>
        </ul>
    }
}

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
    current_doc: RwSignal<Option<Id<Document>>>,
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
                    class="murmure-invite-link-close"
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
                <button r#type="button" class="ambre-share-link-copy" on:click=on_copy>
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
