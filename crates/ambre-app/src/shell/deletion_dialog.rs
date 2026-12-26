//! The deletion of the account (`ambre-spec-session.md` section 3): its
//! section of the settings, and its dialog. The dialog settles the
//! documents, asks the passphrase and shows the run.

use ambre_bus::{Holding, MemberInfo, MemberStanding};
use ambre_chrome::commands::{failure, tr, trf, trn};
use ambre_chrome::{ComposedName, Openness};
use ambre_core::id::{Id, User};
use ambre_core::{
    ApiFailure, Confidential, DeletionStanding, DocType, LocalFailure, Passphrase, StaticKey,
};
use ambre_murmure::chrome::MurmureRelay;
use leptos::prelude::*;

use super::parts::{self, Look, Voice};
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
            {parts::button(Look::Quiet, tr!("Delete my account..."), move || {
                open.set(Openness::Closed);
                to_logic.with_value(|outbox| deletion.act(|flow| flow.begin(outbox)));
            })}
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
    let run = Run { deletion, to_logic };
    let body = move || {
        match deletion.stage.get() {
        Stage::Closed => ().into_any(),
        Stage::Reading => vec![
            title(tr!("Delete my account")),
            parts::line(Some(Voice::Status), tr!("Reading what your account holds...")),
            parts::actions(vec![run.cancel()]),
        ]
        .into_any(),
        Stage::Unread => vec![
            title(tr!("Delete my account")),
            parts::line(
                Some(Voice::Alert),
                tr!("What your account holds could not be read. Check the connection."),
            ),
            parts::actions(vec![
                run.cancel(),
                run.button(Look::Quiet, tr!("Try again"), Flow::begin),
            ]),
        ]
        .into_any(),
        Stage::Plan => {
            (move || deletion.read(|flow| plan_face(run, flow, names, me))).into_any()
        }
        Stage::Confirm => confirm_face(run).into_any(),
        Stage::Running(progress) => vec![
            title(tr!("Deleting your account")),
            parts::line(Some(Voice::Status), progress.map_or_else(String::new, leaving)),
            parts::line(
                None,
                tr!("Keep this page open. If it closes, your next sign-in offers to finish the deletion."),
            ),
        ]
        .into_any(),
        Stage::Stopped(progress) => vec![
            title(tr!("Your account is being deleted")),
            parts::line(None, match progress {
                Some(Progress { left, total }) => trf!(
                    "The deletion stopped after {left} of {total} documents. Nothing of your own is erased yet.",
                    left = left,
                    total = total
                ),
                None => tr!("The deletion began and did not end. Nothing of your own is erased yet.")
                    .to_owned(),
            }),
            passphrase_form(
                run,
                tr!("Finish the deletion"),
                run.button(Look::Quiet, tr!("Keep my account"), Flow::keep),
            ),
        ]
        .into_any(),
    }
    };
    view! {
        <ambre_chrome::Dialog
            open=open
            on_close=Callback::new(move |()| deletion.act(Flow::close))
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

/// The title of a face.
fn title(text: &'static str) -> AnyView {
    view! { <h3>{text}</h3> }.into_any()
}

/// The title of a part of the plan.
fn part(text: impl Into<String>) -> AnyView {
    let text: String = text.into();
    view! { <h4>{text}</h4> }.into_any()
}

/// The rows of a part of the plan.
fn rows(class: &'static str, rows: Vec<AnyView>) -> AnyView {
    view! { <ul class=class>{rows}</ul> }.into_any()
}

/// The deletion, with the queue its buttons send on.
#[derive(Clone, Copy)]
struct Run {
    deletion: Deletion,
    to_logic: StoredValue<ShellOutbox, LocalStorage>,
}

impl Run {
    /// Runs `step` on the state, with the queue it sends on.
    fn step(self, step: impl FnOnce(&mut Flow, &ShellOutbox)) {
        self.to_logic
            .with_value(|outbox| self.deletion.act(|flow| step(flow, outbox)));
    }

    /// A button that runs `step`.
    fn button(
        self,
        look: Look,
        label: impl Into<String>,
        step: impl Fn(&mut Flow, &ShellOutbox) + 'static,
    ) -> AnyView {
        parts::button(look, label, move || self.step(&step))
    }

    /// The button that closes the dialog.
    fn cancel(self) -> AnyView {
        self.button(Look::Quiet, tr!("Cancel"), |flow, _| flow.close())
    }
}

/// Why the last step failed. A document this device never opened has no log
/// to sign on, so the line says how to give it one (`SYNC-391`).
fn refusal(cause: &ambre_bus::AuthFailure) -> AnyView {
    let text = if *cause
        == ambre_bus::AuthFailure::Api(ApiFailure::Local(LocalFailure::DocumentNotOpen))
    {
        tr!("Open this document once on this device, then transfer it here.").to_owned()
    } else {
        failure::auth(cause)
    };
    parts::styled_line("ambre-delete-refusal", Some(Voice::Alert), text)
}

/// The row of one holding, with `end` at its end.
fn holding_row(names: Names, holding: &Holding, end: AnyView) -> AnyView {
    let (name, used) = names.row(holding);
    parts::row(kind_icon(holding.doc_type), name.into_view(), used, end)
}

/// The rows of a holding to settle: its two controls, then the choice or the
/// question one of them opened.
fn settle_rows(
    run: Run,
    flow: &Flow,
    names: Names,
    me: Option<Id<User>>,
    holding: &Holding,
) -> Vec<AnyView> {
    let document = holding.id;
    let (name, _) = names.row(holding);
    let idle = flow.is_settling();
    let transfer = parts::named_button(
        "ambre-btn-secondary ambre-delete-transfer",
        tr!("Transfer..."),
        Some(name.clone().accessible_name(tr!("Transfer..."))),
        idle,
        move || run.step(|flow, outbox| flow.choose_owner(outbox, document)),
    );
    let pressed = holding.clone();
    let delete = parts::named_button(
        "ambre-btn-secondary ambre-delete-document",
        tr!("Delete"),
        Some(name.accessible_name(tr!("Delete"))),
        idle,
        move || run.step(|flow, outbox| flow.delete(outbox, &pressed)),
    );
    let mut rows = vec![holding_row(
        names,
        holding,
        vec![transfer, delete].into_any(),
    )];
    if let Some(transfer) = &flow.transfer
        && transfer.document == document
    {
        rows.push(owner_choice(run, me, transfer));
    }
    if flow.doubt == Some(document) {
        rows.push(erase_question(run, holding.clone()));
    }
    rows
}

/// The plan: what is left to settle, what goes with the account and what
/// stays with others.
fn plan_face(run: Run, flow: &Flow, names: Names, me: RwSignal<Option<Id<User>>>) -> Vec<AnyView> {
    let mut lists = Vec::new();
    if let Some(plan) = &flow.plan {
        let me = me.get_untracked();
        let waiting: Vec<_> = plan.standing(DeletionStanding::Settle).collect();
        let left = waiting.len().saturating_add(plan.organizations.len());
        lists.push(parts::line(
            None,
            if left == 0 {
                tr!("Every shared document has an owner who stays.")
            } else {
                tr!("You own documents that other people use. Transfer or delete each one first.")
            },
        ));
        if left > 0 {
            let mut settle: Vec<_> = waiting
                .into_iter()
                .flat_map(|holding| settle_rows(run, flow, names, me, holding))
                .collect();
            settle.extend(plan.organizations.iter().map(|name| {
                let wait = tr!("Name another owner of this organization first.").to_owned();
                parts::row(icondata::LuBuilding2, name.clone(), wait, ().into_any())
            }));
            lists.push(part(trf!("To settle: {count}", count = left)));
            lists.push(rows("ambre-delete-settle", settle));
        }
        let settled: Vec<_> = flow
            .settled
            .iter()
            .filter_map(|(document, how)| {
                let holding = plan.documents.iter().find(|held| held.id == *document)?;
                let end = match how {
                    Settled::Owner(name) => trf!("{name} owns it", name = name),
                    Settled::Deleted => tr!("Deleted").to_owned(),
                };
                Some(holding_row(names, holding, parts::row_note(end)))
            })
            .collect();
        if !settled.is_empty() {
            lists.push(part(tr!("Settled")));
            lists.push(rows("", settled));
        }
        let goes: Vec<_> = plan
            .standing(DeletionStanding::Goes)
            .filter(|holding| flow.settled.iter().all(|(id, _)| *id != holding.id))
            .map(|holding| holding_row(names, holding, ().into_any()))
            .collect();
        if !goes.is_empty() {
            lists.push(part(tr!("Deleted with your account")));
            lists.push(rows("ambre-delete-goes", goes));
        }
        let leaves = plan.departures().count();
        if leaves > 0 {
            lists.push(part(tr!("You leave")));
            lists.push(parts::line(None, trn!(
                "{count} document or conversation of other people. Your edits and your messages stay there, with no name.",
                "{count} documents and conversations of other people. Your edits and your messages stay there, with no name.",
                leaves
            )));
        }
    }
    let mut face = vec![
        title(tr!("Delete my account")),
        view! { <div class="ambre-settings-sessions ambre-delete-lists">{lists}</div> }.into_any(),
    ];
    face.extend(flow.refusal.as_ref().map(refusal));
    face.push(parts::actions(vec![
        run.cancel(),
        parts::named_button(
            "ambre-btn-danger ambre-delete-continue",
            tr!("Continue"),
            None::<String>,
            !flow.is_settled() || flow.is_settling(),
            move || run.step(|flow, _| flow.confirm()),
        ),
    ]));
    face
}

/// What a line under the row of a holding is to a screen reader.
#[derive(Clone, Copy)]
enum Under {
    /// Text the reader meets in its order.
    Plain,
    /// A wait, read aloud when it appears.
    Wait,
    /// A group of choices, which takes the text as its name.
    Choices,
}

/// A line under the row of a holding, which `parts` answers.
fn under(class: &'static str, kind: Under, text: &'static str, parts: Vec<AnyView>) -> AnyView {
    let (role, name) = match kind {
        Under::Plain => (None, None),
        Under::Wait => (Some(Voice::Status.role()), None),
        Under::Choices => (Some("group"), Some(text)),
    };
    view! { <li class=class role=role aria-label=name><span>{text}</span>{parts}</li> }.into_any()
}

/// The question before the delete of a space or a private channel, which no
/// trash keeps.
fn erase_question(run: Run, holding: Holding) -> AnyView {
    let effect = if holding.channel.is_some() {
        tr!(
            "The channel goes for every member, with its messages and its files. Nobody can restore it."
        )
    } else {
        tr!(
            "The space goes for every member, with its channels, its messages and its files. Nobody can restore it."
        )
    };
    let buttons = vec![
        run.button(Look::Quiet, tr!("Cancel"), |flow, _| flow.spare()),
        run.button(Look::Danger, tr!("Delete for ever"), move |flow, outbox| {
            flow.erase(outbox, &holding);
        }),
    ];
    under(
        "ambre-delete-heirs ambre-delete-doubt",
        Under::Plain,
        effect,
        buttons,
    )
}

/// The members one document can go to, each a button.
fn owner_choice(run: Run, me: Option<Id<User>>, transfer: &Transfer) -> AnyView {
    const CLASS: &str = "ambre-delete-heirs";
    let document = transfer.document;
    let Some(members) = &transfer.members else {
        return under(
            CLASS,
            Under::Wait,
            tr!("Reading the members..."),
            Vec::new(),
        );
    };
    let heirs: Vec<_> = heirs(members, me)
        .into_iter()
        .map(|member| {
            let name = member.display_name.as_str().to_owned();
            run.button(Look::Quiet, name.clone(), move |flow, outbox| {
                flow.transfer_to(outbox, document, member.user_id, name.clone());
            })
        })
        .collect();
    if heirs.is_empty() {
        let none = tr!("No other member can own it. Delete it instead.");
        return under(CLASS, Under::Plain, none, heirs);
    }
    under(CLASS, Under::Choices, tr!("New owner"), heirs)
}

/// The last question: what is erased, what stays, and the passphrase.
fn confirm_face(run: Run) -> Vec<AnyView> {
    let goes = run.deletion.peek(|flow| {
        flow.plan
            .as_ref()
            .map_or(0, |plan| plan.standing(DeletionStanding::Goes).count())
    });
    let erased = trn!(
        "Your name, your address, your picture, your settings and {count} document are erased.",
        "Your name, your address, your picture, your settings and {count} documents are erased.",
        goes
    );
    let last = tr!("Nobody can bring them back, and the recovery words open nothing any more.");
    vec![
        title(tr!("Delete my account for good?")),
        parts::line(None, format!("{erased} {last}")),
        parts::line(
            None,
            tr!("Edits not sent yet, in another tab or on another device, are lost."),
        ),
        parts::line(
            None,
            tr!(
                "Your signing key stays, with no name, so that other people can still check your past edits. You can sign up again with the same address: it is a new, empty account."
            ),
        ),
        passphrase_form(
            run,
            tr!("Delete my account"),
            run.button(Look::Quiet, tr!("Back"), |flow, _| flow.back()),
        ),
    ]
}

/// The passphrase that proves the owner asks, and the button that runs the
/// deletion: `back` steps back, `confirm` deletes. The field empties at each
/// try (`CHROME-129`).
fn passphrase_form(run: Run, confirm: &'static str, back: AnyView) -> AnyView {
    let field = NodeRef::<leptos::html::Input>::new();
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let Some(input) = field.get_untracked() else {
            return;
        };
        let typed = Confidential::<Passphrase>::new(input.value());
        input.set_value("");
        if !typed.is_empty() {
            run.step(|flow, outbox| flow.run(outbox, typed));
        }
    };
    let deletion = run.deletion;
    view! {
        <form class="ambre-delete-passphrase" on:submit=submit>
            <label>
                {tr!("Your passphrase")}
                <input node_ref=field type="password" required autocomplete="current-password" />
            </label>
            <p>{tr!("If you lost it, ask the person who runs this server to delete your account.")}</p>
            {move || deletion.read(|flow| flow.refusal.as_ref().map(refusal))}
            <div class="ambre-confirm-actions">
                {back}
                <button type="submit" class="ambre-btn-danger">{confirm}</button>
            </div>
        </form>
    }
    .into_any()
}

/// The browser-tier tests of the dialog.
#[cfg(test)]
#[path = "deletion_dialog_tests.rs"]
mod tests;
