//! The deletion of the account (`ambre-spec-session.md` section 3): its
//! section of the settings, and its dialog. The dialog settles the
//! documents, asks the passphrase and shows the run.

use ambre_bus::{DeletionPlan, Holding, MemberInfo, MemberStanding};
use ambre_chrome::commands::{failure, tr, trf, trn};
use ambre_chrome::{ComposedName, Openness};
use ambre_core::id::{Document, Id, User};
use ambre_core::{
    ApiFailure, Confidential, DeletionStanding, DocType, LocalFailure, Passphrase, StaticKey,
};
use ambre_murmure::chrome::MurmureRelay;
use leptos::prelude::*;
use leptos_icons::Icon;

use crate::deletion::{Deletion, Flow, Progress, Settled, Stage, Transfer};
use crate::doc_list::DocItem;
use crate::outbox::ShellOutbox;

/// The section of the settings that opens the dialog. The settings close,
/// so one dialog shows at a time.
#[component]
pub(super) fn AccountSection(
    open: RwSignal<Openness>,
    to_logic: StoredValue<ShellOutbox, LocalStorage>,
) -> impl IntoView {
    let deletion = use_context::<Deletion>().unwrap_or_else(Deletion::new);
    view! {
        <section class="ambre-settings-sessions ambre-settings-account" aria-label=tr!("Account")>
            <h3>{tr!("Account")}</h3>
            <button
                class="ambre-btn-secondary"
                on:click=move |_| {
                    open.set(Openness::Closed);
                    to_logic.with_value(|outbox| deletion.act(|flow| flow.begin(outbox)));
                }
            >
                {tr!("Delete my account...")}
            </button>
        </section>
    }
}

/// Where the page reads the name of what an account holds.
#[derive(Clone, Copy)]
struct Names {
    docs: RwSignal<Vec<DocItem>>,
    murmure: MurmureRelay,
    spaces: Memo<Vec<ambre_murmure::SpaceHead>>,
}

impl Names {
    /// The name of a document, a space or a channel, and how many use it.
    fn row(self, holding: &Holding) -> (ComposedName, String) {
        let item = self.docs.with(|docs| {
            docs.iter()
                .find(|doc| doc.document_id == holding.id)
                .cloned()
        });
        let used = item.as_ref().map_or_else(String::new, |item| {
            trn!("{count} member", "{count} members", item.member_count.get())
        });
        let name = match (holding.channel, holding.doc_type) {
            (Some(channel), _) => self.murmure.name_of(channel),
            (None, DocType::Murmure) => self.spaces.with(|heads| {
                heads
                    .iter()
                    .find(|head| head.space.document_id() == holding.id)
                    .and_then(|head| head.name.clone())
            }),
            (None, _) => item.and_then(|item| item.name),
        };
        (ComposedName::or_placeholder(name.as_ref()), used)
    }
}

/// The picture of the kind of document.
const fn kind_icon(kind: DocType) -> icondata::Icon {
    match kind {
        DocType::Trame => icondata::LuSheet,
        DocType::Toile => icondata::LuPresentation,
        DocType::Murmure => icondata::LuMessagesSquare,
        DocType::Prose | DocType::Settings => icondata::LuFileText,
    }
}

/// The members `me` can hand a document to. One who never answered the
/// request is no member yet, and one the log removed is none any more.
fn heirs(members: &[MemberInfo], me: Option<Id<User>>) -> Vec<MemberInfo> {
    members
        .iter()
        .filter(|member| {
            Some(member.user_id) != me
                && member.consent == ambre_bus::Consent::Accepted
                && member.standing != MemberStanding::Revoked
        })
        .cloned()
        .collect()
}

/// The dialog of the deletion. It shows the stage [`Deletion`] holds.
#[component]
pub(crate) fn DeletionDialog(
    to_logic: ShellOutbox,
    me: RwSignal<Option<Id<User>>>,
    docs: RwSignal<Vec<DocItem>>,
    murmure: MurmureRelay,
) -> impl IntoView {
    let deletion = use_context::<Deletion>().unwrap_or_else(Deletion::new);
    let to_logic = StoredValue::new_local(to_logic);
    let names = Names {
        docs,
        murmure,
        spaces: murmure.space_heads(),
    };
    let open = RwSignal::new(Openness::Closed);
    Effect::new(move |_| {
        open.set(if deletion.stage.get() == Stage::Closed {
            Openness::Closed
        } else {
            Openness::Open
        });
    });
    let body = move || {
        match deletion.stage.get() {
        Stage::Closed => ().into_any(),
        Stage::Reading => view! {
            <h3>{tr!("Delete my account")}</h3>
            <p role="status">{tr!("Reading what your account holds...")}</p>
            {actions(deletion, ())}
        }
        .into_any(),
        Stage::Unread => view! {
            <h3>{tr!("Delete my account")}</h3>
            <p role="alert">
                {tr!("What your account holds could not be read. Check the connection.")}
            </p>
            {actions(deletion, view! {
                <button
                    class="ambre-btn-secondary"
                    on:click=move |_| to_logic.with_value(|outbox| deletion.act(|flow| flow.begin(outbox)))
                >
                    {tr!("Try again")}
                </button>
            })}
        }
        .into_any(),
        Stage::Plan => plan_face(deletion, to_logic, names, me).into_any(),
        Stage::Confirm => confirm_face(deletion, to_logic).into_any(),
        Stage::Running(progress) => view! {
            <h3>{tr!("Deleting your account")}</h3>
            <p role="status">{progress.map(leaving)}</p>
            <p>{tr!("Keep this page open. If it closes, your next sign-in offers to finish the deletion.")}</p>
        }
        .into_any(),
        Stage::Stopped(progress) => view! {
            <h3>{tr!("Your account is being deleted")}</h3>
            <p>{match progress {
                Some(Progress { left, total }) => trf!(
                    "The deletion stopped after {left} of {total} documents. Nothing of your own is erased yet.",
                    left = left,
                    total = total
                ),
                None => tr!("The deletion began and did not end. Nothing of your own is erased yet.")
                    .to_owned(),
            }}</p>
            <PassphraseForm deletion=deletion to_logic=to_logic confirm=tr!("Finish the deletion")>
                <button
                    type="button"
                    class="ambre-btn-secondary"
                    on:click=move |_| to_logic.with_value(|outbox| deletion.act(|flow| flow.keep(outbox)))
                >
                    {tr!("Keep my account")}
                </button>
            </PassphraseForm>
        }
        .into_any(),
    }
    };
    view! {
        <ambre_chrome::Dialog
            open=open
            on_close=Callback::new(move |()| deletion.act(|flow| flow.close()))
            dismissal=ambre_chrome::Dismissal::Explicit
            class={StaticKey::<ambre_core::CssClasses>::new("ambre-confirm-dialog ambre-delete-account")}
        >
            {body}
        </ambre_chrome::Dialog>
    }
}

/// How far the departures went.
fn leaving(progress: Progress) -> String {
    trf!(
        "Leaving the documents of other people: {left} of {total}.",
        left = progress.left,
        total = progress.total
    )
}

/// The buttons of a face: Cancel, then `next`.
fn actions(deletion: Deletion, next: impl IntoView) -> impl IntoView {
    view! {
        <div class="ambre-confirm-actions">
            <button class="ambre-btn-secondary" on:click=move |_| deletion.act(|flow| flow.close())>
                {tr!("Cancel")}
            </button>
            {next}
        </div>
    }
}

/// Why the last step failed. A document this device never opened has no log
/// to sign on, so the line says how to give it one (`SYNC-391`).
fn refusal_line(deletion: Deletion) -> impl IntoView {
    move || {
        deletion.refusal.get().map(|cause| {
            let line = if cause
                == ambre_bus::AuthFailure::Api(ApiFailure::Local(LocalFailure::DocumentNotOpen))
            {
                tr!("Open this document once on this device, then transfer it here.").to_owned()
            } else {
                failure::auth(&cause)
            };
            view! { <p class="ambre-delete-refusal" role="alert">{line}</p> }
        })
    }
}

/// The plan: what is left to settle, what goes with the account and what
/// stays with others.
fn plan_face(
    deletion: Deletion,
    to_logic: StoredValue<ShellOutbox, LocalStorage>,
    names: Names,
    me: RwSignal<Option<Id<User>>>,
) -> impl IntoView {
    let row = move |holding: &Holding, end: AnyView| {
        let (name, used) = names.row(holding);
        view! {
            <li class="ambre-settings-session">
                <Icon icon=kind_icon(holding.doc_type) />
                <span class="ambre-settings-session-text">
                    <b>{name.into_view()}</b>
                    <small>{used}</small>
                </span>
                {end}
            </li>
        }
    };
    let to_settle = move |holding: &Holding| {
        let document = holding.id;
        let (name, _) = names.row(holding);
        let (pressed, doubted) = (holding.clone(), holding.clone());
        let transfer = name.clone().accessible_name(tr!("Transfer..."));
        let delete = name.accessible_name(tr!("Delete"));
        let end = view! {
            <button
                class="ambre-btn-secondary ambre-delete-transfer"
                aria-label=transfer
                disabled=move || deletion.settling.get()
                on:click=move |_| {
                    to_logic.with_value(|outbox| deletion.act(|flow| flow.choose_owner(outbox, document)));
                }
            >
                {tr!("Transfer...")}
            </button>
            <button
                class="ambre-btn-secondary ambre-delete-document"
                aria-label=delete
                disabled=move || deletion.settling.get()
                on:click=move |_| {
                    to_logic.with_value(|outbox| deletion.act(|flow| flow.delete(outbox, &pressed)));
                }
            >
                {tr!("Delete")}
            </button>
        };
        let chosen = move || {
            deletion
                .transfer
                .get()
                .filter(|transfer| transfer.document == document)
                .map(|transfer| owner_choice(deletion, to_logic, me, transfer))
        };
        let doubt = move || {
            (deletion.doubt.get() == Some(document))
                .then(|| erase_question(deletion, to_logic, doubted.clone()))
        };
        view! {
            {row(holding, end.into_any())}
            {chosen}
            {doubt}
        }
    };
    let lists = move || {
        let plan = deletion.plan.get().unwrap_or(DeletionPlan {
            documents: Vec::new(),
            organizations: Vec::new(),
        });
        let waiting: Vec<_> = plan
            .standing(DeletionStanding::Settle)
            .map(to_settle)
            .collect();
        let left = waiting.len() + plan.organizations.len();
        let done = deletion.settled.get();
        let goes: Vec<_> = plan
            .standing(DeletionStanding::Goes)
            .filter(|holding| done.iter().all(|(document, _)| *document != holding.id))
            .map(|holding| row(holding, ().into_any()))
            .collect();
        let settled: Vec<_> = done
            .into_iter()
            .filter_map(|(document, how)| {
                let holding = plan.documents.iter().find(|held| held.id == document)?;
                let end = match how {
                    Settled::Owner(name) => trf!("{name} owns it", name = name),
                    Settled::Deleted => tr!("Deleted").to_owned(),
                };
                let end = view! { <span class="ambre-settings-session-here">{end}</span> };
                Some(row(holding, end.into_any()))
            })
            .collect();
        let leaves = plan.departures().count();
        let organizations: Vec<_> = plan
            .organizations
            .iter()
            .map(|name| {
                view! {
                    <li class="ambre-settings-session">
                        <Icon icon=icondata::LuBuilding2 />
                        <span class="ambre-settings-session-text">
                            <b>{name.clone()}</b>
                            <small>{tr!("Name another owner of this organization first.")}</small>
                        </span>
                    </li>
                }
            })
            .collect();
        view! {
            <p>{if left == 0 {
                tr!("Every shared document has an owner who stays.")
            } else {
                tr!("You own documents that other people use. Transfer or delete each one first.")
            }}</p>
            {(left > 0).then(|| view! {
                <h4>{trf!("To settle: {count}", count = left)}</h4>
                <ul class="ambre-delete-settle">{waiting}{organizations}</ul>
            })}
            {(!settled.is_empty()).then(|| view! {
                <h4>{tr!("Settled")}</h4>
                <ul>{settled}</ul>
            })}
            {(!goes.is_empty()).then(|| view! {
                <h4>{tr!("Deleted with your account")}</h4>
                <ul class="ambre-delete-goes">{goes}</ul>
            })}
            {(leaves > 0).then(|| view! {
                <h4>{tr!("You leave")}</h4>
                <p>{trn!(
                    "{count} document or conversation of other people. Your edits and your messages stay there, with no name.",
                    "{count} documents and conversations of other people. Your edits and your messages stay there, with no name.",
                    leaves
                )}</p>
            })}
        }
    };
    view! {
        <h3>{tr!("Delete my account")}</h3>
        <div class="ambre-settings-sessions ambre-delete-lists">{lists}</div>
        {refusal_line(deletion)}
        {actions(deletion, view! {
            <button
                class="ambre-btn-danger ambre-delete-continue"
                disabled=move || !deletion.plan.get().is_some_and(|plan| plan.is_settled()) || deletion.settling.get()
                on:click=move |_| deletion.act(|flow| flow.confirm())
            >
                {tr!("Continue")}
            </button>
        })}
    }
}

/// The question before the delete of a space or a private channel, which no
/// trash keeps.
fn erase_question(
    deletion: Deletion,
    to_logic: StoredValue<ShellOutbox, LocalStorage>,
    holding: Holding,
) -> impl IntoView {
    view! {
        <li class="ambre-delete-heirs ambre-delete-doubt">
            <span>{if holding.channel.is_some() {
                tr!("The channel goes for every member, with its messages and its files. Nobody can restore it.")
            } else {
                tr!("The space goes for every member, with its channels, its messages and its files. Nobody can restore it.")
            }}</span>
            <button class="ambre-btn-secondary" on:click=move |_| deletion.act(Flow::spare)>
                {tr!("Cancel")}
            </button>
            <button
                class="ambre-btn-danger"
                on:click=move |_| to_logic.with_value(|outbox| {
                    deletion.act(|flow| flow.erase(outbox, &holding));
                })
            >
                {tr!("Delete for ever")}
            </button>
        </li>
    }
}

/// The members one document can go to, each a button.
fn owner_choice(
    deletion: Deletion,
    to_logic: StoredValue<ShellOutbox, LocalStorage>,
    me: RwSignal<Option<Id<User>>>,
    transfer: Transfer,
) -> impl IntoView {
    let document = transfer.document;
    let Some(members) = transfer.members else {
        return view! {
            <li class="ambre-delete-heirs" role="status">{tr!("Reading the members...")}</li>
        }
        .into_any();
    };
    let heirs = heirs(&members, me.get_untracked());
    if heirs.is_empty() {
        return view! {
            <li class="ambre-delete-heirs">{tr!("No other member can own it. Delete it instead.")}</li>
        }
        .into_any();
    }
    let heirs = heirs.into_iter().map(|member| {
        let name = member.display_name.as_str().to_owned();
        let shown = name.clone();
        view! {
            <button
                class="ambre-btn-secondary"
                on:click=move |_| to_logic.with_value(|outbox| {
                    deletion.act(|flow| flow.transfer_to(outbox, document, member.user_id, name.clone()));
                })
            >
                {shown}
            </button>
        }
    });
    view! {
        <li class="ambre-delete-heirs" role="group" aria-label=tr!("New owner")>
            <span>{tr!("New owner")}</span>
            {heirs.collect_view()}
        </li>
    }
    .into_any()
}

/// The last question: what is erased, what stays, and the passphrase.
fn confirm_face(
    deletion: Deletion,
    to_logic: StoredValue<ShellOutbox, LocalStorage>,
) -> impl IntoView {
    let goes = deletion.plan.with_untracked(|plan| {
        plan.as_ref()
            .map_or(0, |plan| plan.standing(DeletionStanding::Goes).count())
    });
    view! {
        <h3>{tr!("Delete my account for good?")}</h3>
        <p>
            {trn!(
                "Your name, your address, your picture, your settings and {count} document are erased.",
                "Your name, your address, your picture, your settings and {count} documents are erased.",
                goes
            )}
            " "
            {tr!("Nobody can bring them back, and the recovery words open nothing any more.")}
        </p>
        <p>{tr!("Edits not sent yet, in another tab or on another device, are lost.")}</p>
        <p>{tr!(
            "Your signing key stays, with no name, so that other people can still check your past edits. You can sign up again with the same address: it is a new, empty account."
        )}</p>
        <PassphraseForm deletion=deletion to_logic=to_logic confirm=tr!("Delete my account")>
            <button
                type="button"
                class="ambre-btn-secondary"
                on:click=move |_| deletion.act(Flow::back)
            >
                {tr!("Back")}
            </button>
        </PassphraseForm>
    }
}

/// The passphrase that proves the owner asks, and the button that runs the
/// deletion. The field empties at each try (`CHROME-129`).
#[component]
fn PassphraseForm(
    deletion: Deletion,
    to_logic: StoredValue<ShellOutbox, LocalStorage>,
    /// The words of the button that deletes.
    confirm: &'static str,
    /// The button that steps back.
    children: Children,
) -> impl IntoView {
    let field = NodeRef::<leptos::html::Input>::new();
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let Some(input) = field.get_untracked() else {
            return;
        };
        let typed = Confidential::<Passphrase>::new(input.value());
        input.set_value("");
        if !typed.is_empty() {
            to_logic.with_value(|outbox| deletion.act(|flow| flow.run(outbox, typed)));
        }
    };
    view! {
        <form class="ambre-delete-passphrase" on:submit=submit>
            <label>
                {tr!("Your passphrase")}
                <input node_ref=field type="password" required autocomplete="current-password" />
            </label>
            <p>{tr!("If you lost it, ask the person who runs this server to delete your account.")}</p>
            {refusal_line(deletion)}
            <div class="ambre-confirm-actions">
                {children()}
                <button type="submit" class="ambre-btn-danger">{confirm}</button>
            </div>
        </form>
    }
}

/// The browser-tier tests of the dialog.
#[cfg(test)]
#[path = "deletion_dialog_tests.rs"]
mod tests;
