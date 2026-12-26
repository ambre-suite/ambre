//! What the page holds of the deletion of the account
//! (`ambre-spec-session.md` section 3).
//!
//! The relay says what the account holds, and the page never works it out.
//! So each step that settles a document asks for the plan again.

use ambre_bus::{
    AuthFailure, DeletionAsk, DeletionPlan, DeletionStep, Departures, Holding, MemberInfo, Request,
    RestCommand, RestEvent,
};
use ambre_client_core::{AccountEnd, SettingChange};
use ambre_core::id::{Document, Id, User};
use ambre_core::{ApiFailure, Confidential, Count, DocType, Passphrase, Role, Seq};
use ambre_logic::app::{LogicCommand, UiEvent};
use leptos::prelude::*;

use crate::outbox::ShellOutbox;

/// How many documents the user left, of those they leave.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Progress {
    pub(crate) left: Count<Departures>,
    pub(crate) total: Count<Departures>,
}

/// What the dialog shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Stage {
    /// Nothing: the dialog is closed.
    #[default]
    Closed,
    /// The plan is asked, with no answer yet.
    Reading,
    /// The relay did not give the plan.
    Unread,
    /// What the account holds, and what is left to settle.
    Plan,
    /// The last question, with the passphrase. The plan has nothing left to
    /// settle.
    Confirm,
    /// The deletion runs. `None` until the first departure.
    Running(Option<Progress>),
    /// A deletion that began did not end, here or on another device.
    Stopped(Option<Progress>),
}

/// How a document was settled.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Settled {
    /// This member owns it too now.
    Owner(String),
    /// It is deleted for every member.
    Deleted,
}

/// A document the user settles, and the members that can own it.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Transfer {
    pub(crate) document: Id<Document>,
    /// `None` until the relay names them.
    pub(crate) members: Option<Vec<MemberInfo>>,
}

/// The settling step that waits for the relay.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Settling {
    request: Seq<Request>,
    document: Id<Document>,
    settled: Settled,
}

/// The deletion of the account, as the page runs it. Plain state: the view
/// reads it through [`Deletion`].
#[derive(Clone, Default)]
pub(crate) struct Flow {
    stage: Stage,
    /// The last plan of the relay. `None` on a page that only finishes a
    /// deletion.
    pub(crate) plan: Option<DeletionPlan>,
    /// Why the last run or the last settling step failed.
    pub(crate) refusal: Option<AuthFailure>,
    pub(crate) transfer: Option<Transfer>,
    /// The space or the channel whose delete asks its question. It has no
    /// trash, so nobody can bring it back.
    pub(crate) doubt: Option<Id<Document>>,
    /// The documents settled since the dialog opened.
    pub(crate) settled: Vec<(Id<Document>, Settled)>,
    settling: Option<Settling>,
    /// The read or the run that waits, so a late answer changes nothing.
    waiting: Option<Seq<Request>>,
    /// The members of [`Self::transfer`] asked.
    naming: Option<Seq<Request>>,
}

impl Flow {
    /// Sends `cmd`, with the id its answer carries. `None` when nothing left.
    fn send(outbox: &ShellOutbox, cmd: RestCommand) -> Option<Seq<Request>> {
        let id = ambre_bus::next_request();
        let sent = outbox.send(LogicCommand::Rest { id, cmd });
        sent.accepted().then_some(id)
    }

    /// Opens the dialog on the plan.
    pub(crate) fn begin(&mut self, outbox: &ShellOutbox) {
        self.settled = Vec::new();
        self.plan = None;
        self.refusal = None;
        self.stage = Stage::Reading;
        self.read(outbox);
    }

    /// Asks what the account holds. The plan shown stays until the answer.
    fn read(&mut self, outbox: &ShellOutbox) {
        let ask = DeletionAsk::Plan;
        let id = Self::send(outbox, RestCommand::Deletion { ask });
        self.waiting = id;
        if id.is_none() {
            self.stage = Stage::Unread;
        }
    }

    /// Closes the dialog. A deletion that runs goes on, so it stays shown.
    pub(crate) fn close(&mut self) {
        if !matches!(self.stage, Stage::Running(_)) {
            self.waiting = None;
            self.transfer = None;
            self.doubt = None;
            self.stage = Stage::Closed;
        }
    }

    /// Whether a settling step waits for the relay.
    pub(crate) fn is_settling(&self) -> bool {
        self.settling.is_some()
    }

    /// Asks who can own `document`.
    pub(crate) fn choose_owner(&mut self, outbox: &ShellOutbox, document: Id<Document>) {
        self.refusal = None;
        self.doubt = None;
        self.transfer = Some(Transfer {
            document,
            members: None,
        });
        let document_id = document;
        self.naming = Self::send(outbox, RestCommand::ListDocumentMembers { document_id });
    }

    fn settle(
        &mut self,
        outbox: &ShellOutbox,
        document: Id<Document>,
        cmd: RestCommand,
        settled: Settled,
    ) {
        self.refusal = None;
        self.settling = Self::send(outbox, cmd).map(|request| Settling {
            request,
            document,
            settled,
        });
    }

    /// Makes `owner` an owner of `document`.
    pub(crate) fn transfer_to(
        &mut self,
        outbox: &ShellOutbox,
        document: Id<Document>,
        owner: Id<User>,
        name: String,
    ) {
        self.transfer = None;
        let cmd = RestCommand::UpdateDocumentMemberRole {
            document_id: document,
            user_id: owner,
            role: Role::Owner,
        };
        self.settle(outbox, document, cmd, Settled::Owner(name));
    }

    /// Answers the Delete of a row. A document goes to the trash at once, as
    /// from the home. A space or a channel asks its question first.
    pub(crate) fn delete(&mut self, outbox: &ShellOutbox, holding: &Holding) {
        self.transfer = None;
        if holding.doc_type == DocType::Murmure {
            self.doubt = Some(holding.id);
        } else {
            self.erase(outbox, holding);
        }
    }

    /// Leaves the space or the channel in doubt whole.
    pub(crate) fn spare(&mut self) {
        self.doubt = None;
    }

    /// Deletes what `holding` names, for every member.
    pub(crate) fn erase(&mut self, outbox: &ShellOutbox, holding: &Holding) {
        self.doubt = None;
        let document_id = holding.id;
        let cmd = match holding.channel {
            Some(channel_id) => RestCommand::Deletion {
                ask: DeletionAsk::Channel {
                    channel_id,
                    document_id,
                },
            },
            None => RestCommand::DeleteDocument { document_id },
        };
        self.settle(outbox, document_id, cmd, Settled::Deleted);
    }

    /// Goes from the plan to the last question, once nothing is left to
    /// settle.
    pub(crate) fn confirm(&mut self) {
        if self.is_settled() {
            self.refusal = None;
            self.stage = Stage::Confirm;
        }
    }

    /// Whether the plan has nothing left to settle.
    pub(crate) fn is_settled(&self) -> bool {
        self.plan.as_ref().is_some_and(DeletionPlan::is_settled)
    }

    /// Goes back from the last question to the plan.
    pub(crate) fn back(&mut self) {
        self.stage = Stage::Plan;
    }

    /// Runs the deletion under `passphrase`.
    pub(crate) fn run(&mut self, outbox: &ShellOutbox, passphrase: Confidential<Passphrase>) {
        self.refusal = None;
        let ask = DeletionAsk::Run(passphrase);
        let id = Self::send(outbox, RestCommand::Deletion { ask });
        self.waiting = id;
        if id.is_some() {
            self.stage = Stage::Running(None);
        }
    }

    /// Records whether the deletion began, for every device of the account.
    fn mark(outbox: &ShellOutbox, end: AccountEnd) {
        outbox.send(LogicCommand::ChangeSetting {
            change: SettingChange::AccountEnd(end),
        });
    }

    /// Gives the deletion up. What the user left stays left.
    pub(crate) fn keep(&mut self, outbox: &ShellOutbox) {
        Self::mark(outbox, AccountEnd::Kept);
        self.close();
    }

    /// Takes the mark the settings of the account carry. A deletion that
    /// began on any device, and did not end, shows on this one
    /// (`SETTINGS-083`).
    pub(crate) fn marked(&mut self, end: AccountEnd) {
        let stage = self.stage;
        match (end, stage) {
            (AccountEnd::Begun, Stage::Closed) => self.stage = Stage::Stopped(None),
            // Another device kept the account.
            (AccountEnd::Kept, Stage::Stopped(None)) => self.stage = Stage::Closed,
            _ => {}
        }
    }

    /// Takes the answers to the requests of the dialog. `true` for one no
    /// other view reads.
    pub(crate) fn hear(&mut self, ev: &UiEvent, outbox: &ShellOutbox) -> bool {
        let (id, answer) = match ev {
            UiEvent::Rest { id: Some(id), evt } => (*id, Ok(evt)),
            UiEvent::ApiError {
                id: Some(id),
                failure,
                ..
            } => (*id, Err(*failure)),
            _ => return false,
        };
        if Some(id) == self.waiting {
            match answer {
                Ok(RestEvent::Deletion(step)) => self.step(step.clone(), outbox),
                Ok(_) => {}
                // The request never reached the worker that answers in steps.
                Err(failure) => {
                    self.step(DeletionStep::Stopped(AuthFailure::Api(failure)), outbox);
                }
            }
            return true;
        }
        if Some(id) == self.naming {
            self.naming = None;
            match answer {
                Ok(RestEvent::DocumentMembers { members, .. }) => {
                    if let Some(transfer) = &mut self.transfer {
                        transfer.members = Some(members.clone());
                    }
                }
                Ok(_) => {}
                Err(failure) => self.refuse(failure),
            }
            return true;
        }
        let Some(settling) = self.settling.take_if(|settling| settling.request == id) else {
            return false;
        };
        // The relay may have settled it already, so a refusal reads the plan
        // again too.
        self.read(outbox);
        match answer {
            Ok(evt) => {
                self.settled.push((settling.document, settling.settled));
                // The home drops the row of a deleted document.
                !matches!(evt, RestEvent::DocumentDeleted { .. })
            }
            Err(failure) => {
                self.refuse(failure);
                true
            }
        }
    }

    fn refuse(&mut self, failure: ApiFailure) {
        self.transfer = None;
        self.refusal = Some(AuthFailure::Api(failure));
    }

    fn step(&mut self, step: DeletionStep, outbox: &ShellOutbox) {
        let stage = self.stage;
        match step {
            DeletionStep::Plan(plan) => {
                self.waiting = None;
                self.plan = Some(plan);
                self.stage = Stage::Plan;
            }
            DeletionStep::Leaving { left, total } => {
                // The first departure is the point another device can finish
                // from. A deletion that leaves nothing has none.
                if left == Count::ZERO && total > Count::ZERO {
                    Self::mark(outbox, AccountEnd::Begun);
                }
                self.stage = Stage::Running(Some(Progress { left, total }));
            }
            DeletionStep::Stopped(cause) => {
                self.waiting = None;
                self.stage = match stage {
                    // Nothing was left yet, so the question stands: a wrong
                    // passphrase is typed again.
                    Stage::Running(None) if self.is_settled() => Stage::Confirm,
                    Stage::Running(progress) => Stage::Stopped(progress),
                    _ => Stage::Unread,
                };
                self.refusal = Some(cause);
            }
        }
    }
}

/// The deletion the views read. The stage is a part of its own, so a change
/// of the plan leaves a typed passphrase alone. Each more part weighs 2 KB in
/// the Main module.
#[derive(Clone, Copy)]
pub(crate) struct Deletion {
    flow: RwSignal<Flow>,
    pub(crate) stage: Memo<Stage>,
}

impl Deletion {
    pub(crate) fn new() -> Self {
        let flow = RwSignal::new(Flow::default());
        Self {
            flow,
            stage: Memo::new(move |_| flow.with(|flow| flow.stage)),
        }
    }

    /// Reads the state for a view, which draws again at each change.
    pub(crate) fn read<T>(self, view: impl FnOnce(&Flow) -> T) -> T {
        self.flow.with(view)
    }

    /// How many documents go with the account.
    pub(crate) fn goes(self) -> usize {
        self.flow.with_untracked(|flow| {
            flow.plan.as_ref().map_or(0, |plan| {
                plan.standing(ambre_core::DeletionStanding::Goes).count()
            })
        })
    }

    /// Runs `step` on the state.
    pub(crate) fn act(self, step: impl FnOnce(&mut Flow)) {
        self.flow.update(step);
    }

    /// [`Flow::hear`], on the state the views read.
    pub(crate) fn hear(self, ev: &UiEvent, outbox: &ShellOutbox) -> bool {
        self.flow
            .try_maybe_update(|flow| {
                // An event of no request leaves the state, so it draws
                // nothing again.
                let answers = matches!(
                    ev,
                    UiEvent::Rest { id: Some(_), .. } | UiEvent::ApiError { id: Some(_), .. }
                );
                (answers, flow.hear(ev, outbox))
            })
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wasm_bindgen_test::wasm_bindgen_test;

    /// `CHROME-682`: a request that fails before the worker takes it leaves
    /// no face waiting. The plan is read again, and a run asks again.
    #[wasm_bindgen_test]
    fn a_request_that_fails_leaves_no_face_waiting() {
        let (to_logic, _sent) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
            ambre_bus::conduit::ChannelSlots,
        >::of::<8>());
        let outbox = ShellOutbox::new(to_logic);
        let mut flow = Flow::default();
        let failed = |flow: &Flow| UiEvent::ApiError {
            id: flow.waiting,
            request: ambre_bus::ApiRequest::CreateSpace,
            failure: ApiFailure::NoAnswer,
        };
        flow.begin(&outbox);
        assert_eq!(flow.stage, Stage::Reading);
        assert!(flow.hear(&failed(&flow), &outbox));
        assert_eq!(flow.stage, Stage::Unread);

        flow.close();
        flow.marked(AccountEnd::Begun);
        flow.run(&outbox, Confidential::<Passphrase>::new("words".to_owned()));
        assert_eq!(flow.stage, Stage::Running(None));
        assert!(flow.hear(&failed(&flow), &outbox));
        assert_eq!(flow.stage, Stage::Stopped(None));
    }
}
