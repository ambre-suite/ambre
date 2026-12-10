// ambre-app/src/shell/share.rs
// The member list of the share dialog. Each row carries the member's role and
// what the signed-in user may do there. They revoke another member, or leave
// the document from their own row (`SYNC-141`). Every action leaves as a
// `RestCommand` through `send`, so a test reads the command without a worker.
// Under the list, the dialog shows the link of the last invite (`SYNC-245`).

use ambre_bus::{MemberInfo, MemberStanding, RestCommand, Role};
use ambre_chrome::{For, Show};
use ambre_core::id::{Document, Id, User};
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
            ambre_chrome::commands::tr!("Unverified", "Non v\u{e9}rifi\u{e9}"),
            ambre_chrome::commands::tr!(
                "No signed entry links this member to the document's creator",
                "Aucune entr\u{e9}e sign\u{e9}e ne relie ce membre au cr\u{e9}ateur du document"
            ),
        ),
        MemberStanding::Revoked => (
            ambre_chrome::commands::tr!("Revoked", "R\u{e9}voqu\u{e9}"),
            ambre_chrome::commands::tr!(
                "A signed entry removed this member",
                "Une entr\u{e9}e sign\u{e9}e a retir\u{e9} ce membre"
            ),
        ),
    };
    Some(view! { <span class="ambre-share-member-standing" title=title>{label}</span> })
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
                    let cur_role = member.role;
                    let on_role = move |ev| {
                        let Some(document_id) = current_doc.get_untracked() else {
                            return;
                        };
                        if let Ok(role) = event_target_value(&ev).parse::<Role>() {
                            send.run(RestCommand::UpdateDocumentMemberRole {
                                document_id,
                                user_id: uid,
                                role,
                            });
                        }
                    };
                    let action = move || row_action(uid, cur_role, me.get());
                    view! {
                        <li>
                            <span class="ambre-share-member-name">
                                {member.display_name.as_str().to_owned()}
                                {standing_badge(member.standing)}
                            </span>
                            <span class="ambre-share-member-email">{member.email.as_str().to_owned()}</span>
                            <select prop:value=cur_role.as_str() on:change=on_role>
                                <option value="owner" selected=cur_role == Role::Owner>"Owner"</option>
                                <option value="editor" selected=cur_role == Role::Editor>"Editor"</option>
                                <option value="viewer" selected=cur_role == Role::Viewer>"Viewer"</option>
                            </select>
                            {move || match action() {
                                RowAction::Revoke => view! {
                                    <button
                                        class="ambre-share-revoke"
                                        title=ambre_chrome::commands::tr!("Revoke access", "R\u{e9}voquer l'acc\u{e8}s")
                                        aria-label=ambre_chrome::commands::tr!("Revoke access", "R\u{e9}voquer l'acc\u{e8}s")
                                        on:click=move |_| {
                                            if let Some(document_id) = current_doc.get_untracked() {
                                                send.run(RestCommand::RevokeFromDocument {
                                                    document_id,
                                                    user_id: uid,
                                                });
                                            }
                                        }
                                    >
                                        {ambre_chrome::commands::tr!("Revoke", "R\u{e9}voquer")}
                                    </button>
                                }
                                .into_any(),
                                RowAction::Leave => view! {
                                    <Show
                                        when=move || confirm_leave.get()
                                        fallback=move || view! {
                                            <button
                                                class="ambre-share-leave"
                                                title=ambre_chrome::commands::tr!("Leave this document", "Quitter ce document")
                                                on:click=move |_| confirm_leave.set(true)
                                            >
                                                {ambre_chrome::commands::tr!("Leave", "Quitter")}
                                            </button>
                                        }
                                    >
                                        <span class="ambre-share-leave-ask">
                                            {ambre_chrome::commands::tr!("Only an owner can invite you back.", "Seul un propri\u{e9}taire peut vous inviter \u{e0} nouveau.")}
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
                                            {ambre_chrome::commands::tr!("Leave document", "Quitter le document")}
                                        </button>
                                        <button on:click=move |_| confirm_leave.set(false)>
                                            {ambre_chrome::commands::tr!("Cancel", "Annuler")}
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
                    {ambre_chrome::commands::tr!("Close", "Fermer")}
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
                    {ambre_chrome::commands::tr!("Send this invite link to the person you invited", "Envoyez ce lien d'invitation \u{e0} la personne invit\u{e9}e")}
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
                    {ambre_chrome::commands::tr!("Copy link", "Copier le lien")}
                </button>
                <span class="ambre-share-link-outcome" role="status">
                    {move || match outcome.get() {
                        Some((l, CopyOutcome::Copied)) if shown() == Some(l) => "Copied",
                        Some((l, CopyOutcome::Refused)) if shown() == Some(l) => {
                            ambre_chrome::commands::tr!("The browser refused the copy: select the link and copy it.", "Le navigateur a refus\u{e9} la copie\u{a0}: s\u{e9}lectionnez le lien et copiez-le.")
                        }
                        _ => "",
                    }}
                </span>
            </div>
        </Show>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use leptos::mount::mount_to;
    use leptos::wasm_bindgen::JsCast;
    use wasm_bindgen_test::wasm_bindgen_test;

    fn member(byte: u8, role: Role) -> MemberInfo {
        MemberInfo {
            user_id: Id::from_bytes([byte; 16]),
            display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse(format!(
                "member {byte}"
            ))
            .unwrap(),
            email: ambre_bus::Email::new(format!("m{byte}@example.com")),
            role,
            standing: MemberStanding::Verified,
        }
    }

    /// Mount the list for a document owned by member 1, with `me` signed in,
    /// and hand back the root and every command a row sent.
    fn mount(me: u8) -> (web_sys::Element, RwSignal<Vec<RestCommand>>, Id<Document>) {
        let document_id = Id::<Document>::mint();
        let sent = RwSignal::new(Vec::<RestCommand>::new());
        let members = RwSignal::new(vec![member(1, Role::Owner), member(2, Role::Editor)]);
        let me = RwSignal::new(Some(Id::from_bytes([me; 16])));
        let current_doc = RwSignal::new(Some(document_id));
        let send = Callback::new(move |cmd| sent.update(|v| v.push(cmd)));
        let container = document().create_element("div").unwrap();
        document().body().unwrap().append_child(&container).unwrap();
        let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
        StoredValue::new_local(mount_to(target, move || {
            view! { <ShareMembers members=members me=me current_doc=current_doc send=send /> }
        }));
        (container, sent, document_id)
    }

    fn click(root: &web_sys::Element, selector: &str) {
        let el: web_sys::HtmlElement = root
            .query_selector(selector)
            .unwrap()
            .unwrap_or_else(|| panic!("no `{selector}` on screen"))
            .dyn_into()
            .unwrap();
        el.click();
    }

    /// `SYNC-141`: an editor leaves from their own row, after a confirmation,
    /// and the one command sent is the departure from this document.
    #[wasm_bindgen_test]
    async fn a_member_who_does_not_own_the_document_leaves_it_from_their_row() {
        let (root, sent, document_id) = mount(2);
        // The owner's row offers a revoke; the user's own row does not.
        assert_eq!(
            root.query_selector_all(".ambre-share-revoke")
                .unwrap()
                .length(),
            1
        );
        click(&root, ".ambre-share-leave");
        assert!(sent.get_untracked().is_empty(), "one click sends nothing");
        // The confirmation is drawn by an effect, which runs on the next tick.
        leptos::task::tick().await;
        click(&root, ".ambre-share-leave-confirm");
        let sent = sent.get_untracked();
        assert_eq!(sent.len(), 1, "one command: {sent:?}");
        assert!(
            matches!(sent[0], RestCommand::LeaveDocument { document_id: d } if d == document_id),
            "{sent:?}"
        );
        root.remove();
    }

    /// `SYNC-142`: an owner's own row offers no departure and no revoke.
    #[wasm_bindgen_test]
    fn an_owner_is_offered_no_departure() {
        let (root, _sent, _) = mount(1);
        assert!(root.query_selector(".ambre-share-leave").unwrap().is_none());
        assert_eq!(
            root.query_selector_all(".ambre-share-revoke")
                .unwrap()
                .length(),
            1
        );
        root.remove();
    }

    /// The row decision, without a browser: whose row, and which role.
    #[wasm_bindgen_test]
    fn each_row_offers_the_action_its_owner_may_take() {
        let (me, other) = (Id::from_bytes([1; 16]), Id::from_bytes([2; 16]));
        assert_eq!(row_action(other, Role::Owner, Some(me)), RowAction::Revoke);
        assert_eq!(row_action(me, Role::Editor, Some(me)), RowAction::Leave);
        assert_eq!(row_action(me, Role::Viewer, Some(me)), RowAction::Leave);
        assert_eq!(row_action(me, Role::Owner, Some(me)), RowAction::None);
        assert_eq!(row_action(me, Role::Editor, None), RowAction::Revoke);
    }

    /// `SYNC-245`: the dialog shows the link of the last invite of the
    /// document it is on, with a copy button, and none for another document.
    #[wasm_bindgen_test]
    async fn the_dialog_shows_the_last_invite_link_of_its_document() {
        let document_id = Id::<Document>::mint();
        let link = RwSignal::new(None::<InviteLink>);
        let current_doc = RwSignal::new(Some(document_id));
        let container = document().create_element("div").unwrap();
        document().body().unwrap().append_child(&container).unwrap();
        let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
        StoredValue::new_local(mount_to(target, move || {
            view! { <ShareInviteLink link=link current_doc=current_doc /> }
        }));
        let shown = |root: &web_sys::Element| {
            root.query_selector(".ambre-share-link-input")
                .unwrap()
                .map(|e| e.dyn_into::<web_sys::HtmlInputElement>().unwrap().value())
        };
        assert_eq!(shown(&container), None, "no invite, no link");

        let pin = |byte| FixedBytes::<InviterPin>::from_array([byte; 32]);
        link.set(Some(InviteLink {
            document_id: Id::<Document>::mint(),
            inviter: pin(1),
        }));
        leptos::task::tick().await;
        assert_eq!(shown(&container), None, "the link of another document");

        for byte in [2, 3] {
            link.set(Some(InviteLink {
                document_id,
                inviter: pin(byte),
            }));
            leptos::task::tick().await;
            let address = shown(&container).expect("the link of this document");
            assert!(
                address.ends_with(&crate::route::invite_fragment(&pin(byte))),
                "{address}"
            );
            assert!(
                container
                    .query_selector(".ambre-share-link-copy")
                    .unwrap()
                    .is_some()
            );
        }
        container.remove();
    }
}
