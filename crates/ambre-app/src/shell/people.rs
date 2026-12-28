// ambre-app/src/shell/people.rs
// The dialog that shares a document, and names the people of a space of
// Murmure (`SYNC-141`, `SYNC-409`). It draws `people_form_state::State` and
// tells it what the user did. Each decision lives there, tested with no
// browser. What the state asks leaves through `send`, so a test reads the
// command without a worker.

use super::share::{InviteLink, ShareInviteLink};
use crate::people_form_state::{
    Ask, BareName, Departure, Listing, Msg, Place, RowRight, State, Trouble,
};
use ambre_bus::{MemberInfo, MemberStanding, RestCommand, Role, SendOutcome};
use ambre_chrome::commands::{tr, trf};
use ambre_chrome::{ConfirmDialog, Dialog, For, Openness, Show};
use ambre_core::ApiFailure;
use ambre_core::id::{Id, Space, User};
use ambre_logic::app::LogicCommand;
use leptos::prelude::*;

/// The command that carries `ask`, and the request it answers to.
fn command_of(ask: Ask) -> LogicCommand {
    let (id, cmd) = match ask {
        Ask::List {
            document_id,
            request,
        } => (request, RestCommand::ListDocumentMembers { document_id }),
        Ask::FetchKey {
            document_id,
            email,
            request,
        } => (
            request,
            RestCommand::FetchInviteeKey {
                document_id,
                invitee_email: email,
            },
        ),
        Ask::ChangeRole {
            document_id,
            user,
            role,
            request,
        } => (
            request,
            RestCommand::UpdateDocumentMemberRole {
                document_id,
                user_id: user,
                role,
            },
        ),
        Ask::Remove {
            document_id,
            user,
            request,
        } => (
            request,
            RestCommand::RevokeFromDocument {
                document_id,
                user_id: user,
            },
        ),
        Ask::Leave {
            document_id,
            request,
        } => (request, RestCommand::LeaveDocument { document_id }),
    };
    LogicCommand::Rest { id, cmd }
}

/// What a row shows of its member beside the role.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Row {
    role: Role,
    standing: MemberStanding,
    right: RowRight,
    waits: Waits,
}

/// Whether a change of the member waits for its answer.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Waits {
    ForAnswer,
    No,
}

/// The dialog, over `people`. It opens on `place`, and closes itself when the
/// user leaves the document.
#[component]
pub(crate) fn PeopleDialog(
    open: RwSignal<Openness>,
    people: RwSignal<State>,
    /// What an open shows.
    #[prop(into)]
    place: Signal<Option<Place>>,
    /// The name of a space, for the heading.
    space_name: Callback<Id<Space>, String>,
    #[prop(into)] me: Signal<Option<Id<User>>>,
    /// How an address with no `@` reads.
    #[prop(into)]
    bare: Signal<BareName>,
    link: RwSignal<Option<InviteLink>>,
    /// Fired once the dialog closed.
    on_close: Callback<()>,
    send: Callback<LogicCommand, SendOutcome>,
) -> impl IntoView {
    let tell = Callback::new(move |msg: Msg| {
        let Some(ask) = people.try_update(|s| s.update(msg)).flatten() else {
            return;
        };
        let command = command_of(ask);
        let LogicCommand::Rest { id: request, .. } = command else {
            return;
        };
        // A command the queue refused gets no answer: the row goes back now.
        if !send.run(command).accepted() {
            people.update(|s| {
                s.update(Msg::Refused {
                    request,
                    failure: ApiFailure::NoAnswer,
                });
            });
        }
    });
    let opened = Callback::new(move |()| {
        if let Some(place) = place.get_untracked() {
            tell.run(Msg::Opened {
                place,
                me: me.get_untracked(),
                request: ambre_bus::next_request(),
            });
        }
    });
    let closed = Callback::new(move |()| {
        tell.run(Msg::Closed);
        on_close.run(());
    });
    let heading = move || match place.get() {
        Some(Place::Space(space)) => trf!("People of {space}", space = space_name.run(space)),
        _ => tr!("Share document").to_owned(),
    };
    let shared = Signal::derive(move || place.get().map(Place::document_id));
    view! {
        <Dialog
            open=open
            on_open=opened
            on_close=closed
            class={ambre_core::StaticKey::<ambre_core::CssClasses>::new("ambre-share")}
        >
            <div class="ambre-share-panel">
                <h2>{heading}</h2>
                <InviteForm people=people bare=bare tell=tell />
                <ShareInviteLink link=link current_doc=shared />
                <People people=people tell=tell />
                {move || people.with(|s| s.trouble().and_then(|t| trouble_words(s, t))).map(|words| view! {
                    <p class="ambre-share-trouble" role="alert">{words}</p>
                })}
                <div class="ambre-dialog-actions">
                    <button r#type="button" on:click=move |_| open.set(Openness::Closed)>{tr!("Close")}</button>
                </div>
            </div>
        </Dialog>
        <DepartureConfirm people=people space_name=space_name tell=tell />
    }
}

/// The address and the role of an invitee, for a user who may invite.
#[component]
fn InviteForm(
    people: RwSignal<State>,
    bare: Signal<BareName>,
    tell: Callback<Msg>,
) -> impl IntoView {
    let grants = Memo::new(move |_| people.with(State::grants));
    let refused = move || people.with(|s| s.trouble().and_then(invite_trouble));
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        tell.run(Msg::InvitePressed {
            bare: bare.get_untracked(),
            request: ambre_bus::next_request(),
        });
    };
    view! {
        <Show when=move || !grants.get().is_empty()>
            <form class="ambre-share-invite" on:submit=submit>
                <label class="ambre-share-field" data-refused=move || refused().map(|_| "true")>
                    <span>{tr!("Invite by email")}</span>
                    <input
                        r#type="text"
                        inputmode="email"
                        autocomplete="off"
                        class="ambre-share-input"
                        placeholder=move || match bare.get() {
                            BareName::DevAccount => "username or email",
                            BareName::Address => "name@example.com",
                        }
                        prop:value=move || people.with(|s| s.address().to_owned())
                        on:input=move |ev| tell.run(Msg::Typed(event_target_value(&ev)))
                    />
                </label>
                <select
                    aria-label=tr!("Role")
                    prop:value=move || people.with(|s| s.grant().as_str())
                    on:change=move |ev| {
                        if let Ok(role) = event_target_value(&ev).parse::<Role>() {
                            tell.run(Msg::GrantPicked(role));
                        }
                    }
                >
                    {move || grants.get().iter().map(|&role| view! {
                        <option value=role.as_str() selected=move || people.with(|s| s.grant() == role)>
                            {role_word(role)}
                        </option>
                    }).collect_view()}
                </select>
                <button r#type="submit" prop:disabled=move || people.with(State::inviting)>{tr!("Invite")}</button>
            </form>
            {move || refused().map(|words| view! {
                <p class="ambre-share-trouble" role="alert">{words}</p>
            })}
        </Show>
    }
}

/// The members, one row each, or the reason there is none.
#[component]
fn People(people: RwSignal<State>, tell: Callback<Msg>) -> impl IntoView {
    let members = Memo::new(move |_| people.with(|s| s.rows().to_vec()));
    let listing = Memo::new(move |_| people.with(State::listing));
    // One line under the list: nobody else yet, or who may change it.
    let note = move || {
        people.with(|s| {
            let Some(Place::Space(_)) = s.place() else {
                return None;
            };
            if s.listing() != Listing::Held {
                None
            } else if s.grants().is_empty() {
                Some(tr!("Only an owner of the space changes this list."))
            } else if s.rows().len() == 1 {
                Some(tr!("Nobody else is in this space yet."))
            } else {
                None
            }
        })
    };
    view! {
        <Show when=move || listing.get() == Listing::Failed>
            <div class="ambre-share-failed" role="alert">
                <span>{tr!("The members did not load")}</span>
                <button
                    r#type="button"
                    class="ambre-share-retry"
                    on:click=move |_| tell.run(Msg::Retried { request: ambre_bus::next_request() })
                >
                    {tr!("Retry")}
                </button>
            </div>
        </Show>
        <ul class="ambre-share-members" aria-label=tr!("Members")>
            <For each=move || members.get() key=|m| m.user_id let:member>
                <PersonRow people=people member=member tell=tell />
            </For>
        </ul>
        {move || note().map(|words| view! { <p class="ambre-share-note">{words}</p> })}
    }
}

/// One member: who they are, their role, and what the user may do there. The
/// row outlives a change of the list, so that its role list keeps the focus.
#[component]
fn PersonRow(people: RwSignal<State>, member: MemberInfo, tell: Callback<Msg>) -> impl IntoView {
    let user = member.user_id;
    let held = member.clone();
    let row = Memo::new(move |_| {
        people.with(|s| Row {
            role: s.role_of(user).unwrap_or(held.role),
            standing: s.row(user).map_or(held.standing, |m| m.standing),
            right: s.right_on(user),
            waits: if s.waits_for(user) {
                Waits::ForAnswer
            } else {
                Waits::No
            },
        })
    });
    let right = Memo::new(move |_| row.get().right);
    let waits = move || row.get().waits == Waits::ForAnswer;
    let on_role = move |ev| {
        if let Ok(role) = event_target_value(&ev).parse::<Role>() {
            tell.run(Msg::RolePicked {
                user,
                role,
                request: ambre_bus::next_request(),
            });
        }
    };
    let picks = move || matches!(right.get(), RowRight::Manage | RowRight::ChangeOwnRole);
    let name = member.display_name.as_str().to_owned();
    let (role_label, remove_label) = (
        trf!("Role of {name}", name = name),
        trf!("Remove {name}", name = name),
    );
    let email = member.email.as_str().to_owned();
    view! {
        <li>
            <ambre_chrome::Avatar
                name=member.display_name.clone()
                color=ambre_draw::peer_rgb(&user)
                user=Some(user)
            />
            <span class="ambre-share-member-who">
                <span class="ambre-share-member-name">
                    {name}
                    {move || standing_badge(row.get().standing)}
                </span>
                <span class="ambre-share-member-email">
                    {move || match right.get() {
                        RowRight::OnlyOwner => {
                            tr!("The only owner: name another before you change your role").to_owned()
                        }
                        _ => email.clone(),
                    }}
                </span>
            </span>
            <Show
                when=picks
                fallback=move || view! {
                    <span class="ambre-share-member-role">{move || role_word(row.get().role)}</span>
                }
            >
                <select
                    aria-label=role_label.clone()
                    prop:value=move || row.get().role.as_str()
                    prop:disabled=waits
                    on:change=on_role
                >
                    {[Role::Owner, Role::Editor, Role::Viewer].map(|role| view! {
                        <option value=role.as_str() selected=move || row.get().role == role>{role_word(role)}</option>
                    }).into_iter().collect_view()}
                </select>
            </Show>
            {move || match right.get() {
                RowRight::Manage => view! {
                    <button
                        r#type="button"
                        class="ambre-share-revoke"
                        title=remove_label.clone()
                        aria-label=remove_label.clone()
                        prop:disabled=waits
                        on:click=move |_| tell.run(Msg::RemovePressed(user))
                    >
                        {tr!("Remove")}
                    </button>
                }.into_any(),
                RowRight::Leave => view! {
                    <button
                        r#type="button"
                        class="ambre-share-leave"
                        on:click=move |_| tell.run(Msg::LeavePressed)
                    >
                        {tr!("Leave")}
                    </button>
                }.into_any(),
                RowRight::Read | RowRight::ChangeOwnRole | RowRight::OnlyOwner => ().into_any(),
            }}
        </li>
    }
}

/// The question a departure asks before it leaves (`SYNC-411`).
#[component]
fn DepartureConfirm(
    people: RwSignal<State>,
    space_name: Callback<Id<Space>, String>,
    tell: Callback<Msg>,
) -> impl IntoView {
    let asked = Memo::new(move |_| people.with(State::departure));
    let words = Signal::derive(move || {
        people.with(|s| {
            Some(match (s.departure()?, s.place()?) {
                (Departure::Remove(user), place) => {
                    let name = s
                        .row(user)
                        .map(|m| m.display_name.as_str().to_owned())
                        .unwrap_or_default();
                    match place {
                        Place::Space(space) => (
                            trf!(
                                "Remove {name} from {space}?",
                                name = name,
                                space = space_name.run(space)
                            ),
                            tr!(
                                "They leave every channel of the space, the private ones included. The keys change, so they read nothing written from now on. They keep what their device already received."
                            ),
                            tr!("Remove"),
                        ),
                        Place::Document(_) => (
                            trf!("Remove {name} from this document?", name = name),
                            tr!(
                                "The key changes, so they read nothing written from now on. They keep what their device already received."
                            ),
                            tr!("Remove"),
                        ),
                    }
                }
                (Departure::Leave, _) => (
                    tr!("Leave this document?").to_owned(),
                    tr!("Only an owner can invite you back."),
                    tr!("Leave document"),
                ),
            })
        })
    });
    let confirm = move |_| {
        tell.run(Msg::Confirmed {
            request: ambre_bus::next_request(),
        });
    };
    view! {
        <ConfirmDialog
            asked=Signal::derive(move || asked.get().is_some())
            title=Signal::derive(move || words.get().map(|w| w.0).unwrap_or_default())
            on_cancel=Callback::new(move |()| tell.run(Msg::Cancelled))
        >
            <p>{move || words.get().map(|w| w.1)}</p>
            <div class="ambre-confirm-actions">
                <button
                    r#type="button"
                    class="ambre-btn-secondary"
                    on:click=move |_| tell.run(Msg::Cancelled)
                >
                    {tr!("Cancel")}
                </button>
                <button
                    r#type="button"
                    class="ambre-btn-danger ambre-share-confirm"
                    on:click=confirm
                >
                    {move || words.get().map(|w| w.2)}
                </button>
            </div>
        </ConfirmDialog>
    }
}

/// The mark a row carries when the signed membership log does not vouch for
/// it (`SYNC-108`). A verified row carries none.
fn standing_badge(standing: MemberStanding) -> Option<impl IntoView> {
    let (label, title) = match standing {
        MemberStanding::Verified => return None,
        MemberStanding::Unverified => (
            tr!("Unverified"),
            tr!("No signed entry links this member to the document's creator"),
        ),
        MemberStanding::Revoked => (tr!("Revoked"), tr!("A signed entry removed this member")),
    };
    Some(view! { <span class="ambre-share-member-standing" title=title>{label}</span> })
}

fn role_word(role: Role) -> &'static str {
    match role {
        Role::Owner => tr!("Owner"),
        Role::Editor => tr!("Editor"),
        Role::Viewer | Role::Admin | Role::Member => tr!("Viewer"),
    }
}

/// What the invite form says under its address.
fn invite_trouble(trouble: Trouble) -> Option<String> {
    match trouble {
        Trouble::NoAccount => {
            Some(tr!("No Ambre account uses this address. Ask them to sign up first.").to_owned())
        }
        Trouble::InviteFailed(failure) => Some(ambre_chrome::commands::failure::api(&failure)),
        Trouble::RoleRefused(_) | Trouble::RemovalRefused(_) => None,
    }
}

/// What the dialog says under its list. The words of the invite show in its
/// own form.
fn trouble_words(state: &State, trouble: Trouble) -> Option<String> {
    let name_of = |user| {
        state
            .row(user)
            .map(|m| m.display_name.as_str().to_owned())
            .unwrap_or_default()
    };
    match trouble {
        Trouble::RoleRefused(user) => {
            let name = name_of(user);
            Some(match state.role_of(user)? {
                Role::Owner => trf!(
                    "The role of {name} did not change: the server refused it. They are still an owner.",
                    name = name
                ),
                Role::Editor => trf!(
                    "The role of {name} did not change: the server refused it. They are still an editor.",
                    name = name
                ),
                Role::Viewer | Role::Admin | Role::Member => trf!(
                    "The role of {name} did not change: the server refused it. They are still a viewer.",
                    name = name
                ),
            })
        }
        Trouble::RemovalRefused(user) => Some(trf!(
            "{name} is still here: the server refused to remove them.",
            name = name_of(user)
        )),
        Trouble::NoAccount | Trouble::InviteFailed(_) => None,
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "people_tests.rs"]
mod tests;
