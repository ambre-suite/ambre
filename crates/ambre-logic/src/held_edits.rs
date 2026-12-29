//! The commands a document holds until its session identity lands, and their
//! replay under it (`AUTHOR-026`, `AUTHOR-054`).

use super::*;
use ambre_bus::Mutation as _;
use ambre_core::Count;
use ambre_core::id::Sheet;
use ambre_trame::{TrameCommand, TrameEvent};

/// How many edits a document holds while it waits for its session identity
/// (`ambre-spec-budgets.md` section 6). The wait is one message from the Sync
/// worker, or the unlock of a session opened before it. Past the cap a new
/// edit is dropped and logged, so the ones held keep the order they were made
/// in.
pub(super) const HELD_EDITS_LIMIT: Count<HeldEdits> = Count::new(256);

/// The edits a document holds while it waits for its session identity.
pub(super) enum HeldEdits {}

impl ambre_core::NarrowCount for HeldEdits {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("HeldEdits");
}

/// A command held before the identity, and where the user gave it.
pub(super) struct HeldEdit {
    command: AppCommand,
    /// The sheet the view showed, for a workbook.
    sheet: Option<Id<Sheet>>,
}

/// Whether the held commands had room for one more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hold {
    Held,
    Full,
}

impl LiveDoc {
    /// Hold `command` until the identity lands. A move of the active cell
    /// takes the place of one held right before it. A full list takes no
    /// later command either, so no edit loses the place it was made at.
    pub(super) fn hold(&mut self, command: AppCommand) -> Hold {
        let sheet = shown_sheet(&self.state);
        let moves = |held: &AppCommand| {
            matches!(held, AppCommand::Trame(TrameCommand::SetActiveCell { .. }))
        };
        if moves(&command)
            && self
                .held_edits
                .last()
                .is_some_and(|last| moves(&last.command) && last.sheet == sheet)
        {
            self.held_edits.pop();
        }
        if Count::of(self.held_edits.len()) >= HELD_EDITS_LIMIT {
            return Hold::Full;
        }
        self.held_edits.push(HeldEdit { command, sheet });
        Hold::Held
    }
}

/// The sheet a workbook shows.
fn shown_sheet(state: &DocState) -> Option<Id<Sheet>> {
    match state {
        DocState::Trame(state) => Some(state.shown_sheet().clone()),
        DocState::Toile(_) | DocState::Prose(_) => None,
    }
}

impl LogicState {
    /// Run the held commands under the identity, each on the sheet it was
    /// given on. A command whose sheet is gone writes nothing, and the user
    /// is told once (`AUTHOR-056`).
    pub(crate) fn replay_held(&mut self, document_id: Id<Document>, held: Vec<HeldEdit>) {
        let mut lost = false;
        for HeldEdit { command, sheet } in held {
            if self.stands_on(document_id, sheet) || answers_alone(&command) {
                self.handle_app_command(document_id, command);
            } else {
                lost |= command.is_mutating();
            }
        }
        if lost {
            let refusal = ambre_trame::message::TrameRefusal::SheetGone;
            let event = AppEvent::Trame(TrameEvent::Error { refusal });
            self.tell_view(document_id, UiEvent::Viewport { document_id, event });
        }
    }

    /// Whether the document shows `sheet`, once asked to.
    fn stands_on(&mut self, document_id: Id<Document>, sheet: Option<Id<Sheet>>) -> bool {
        let shown = |state: &Self| {
            let doc = state.docs.get(&document_id);
            doc.is_some_and(|doc| shown_sheet(&doc.state) == sheet)
        };
        if let Some(sheet_id) = sheet.clone().filter(|_| !shown(self)) {
            let show = TrameCommand::ActivateSheet { sheet_id };
            self.handle_app_command(document_id, AppCommand::Trame(show));
        }
        shown(self)
    }
}

/// Whether the workbook answers `command` itself once its sheet is gone. The
/// commit of an edit gives its text back to the editor (`AUTHOR-056`).
fn answers_alone(command: &AppCommand) -> bool {
    matches!(
        command,
        AppCommand::Trame(TrameCommand::CommitCellEdit { .. } | TrameCommand::EndCellEdit { .. })
    )
}
