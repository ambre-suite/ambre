//! What the version history asks of the page (`ambre-spec-versions.md section
//! 5`). It sends the commands to the Logic thread, takes the canvas to an open
//! version and back, copies a version and raises the notices.

use ambre_chrome::commands::tr;
use ambre_chrome::{ToastAction, ToastKind, ToastVoice, Writing};
use ambre_core::id::{Document, Id};
use ambre_logic::app::LogicCommand;
use leptos::prelude::*;

use super::CommandPath;
use crate::version_history_form_state::{Ask, Msg, Said, State};

impl CommandPath {
    /// The document the canvas shows: an open version, or the document of the
    /// page.
    pub(crate) fn on_canvas(&self) -> Option<Id<Document>> {
        self.versions
            .with_untracked(State::view)
            .or_else(|| self.current_doc.get_untracked())
    }

    /// Whether `document_id` is shown by nothing now: the document behind an
    /// open version, or a version left. The canvas gets each one whole as it
    /// comes back to it.
    pub(crate) fn hides(&self, document_id: Id<Document>) -> bool {
        let here = self.current_doc.get_untracked();
        match self.versions.with_untracked(State::view) {
            Some(view) => here == Some(document_id) && view != document_id,
            None => self.left_version.get_value() == Some(document_id),
        }
    }

    /// Tell the history `msg`, and do what it asks.
    pub(crate) fn tell_versions(&self, msg: Msg) {
        let asks = self
            .versions
            .try_update(|state| state.update(msg))
            .unwrap_or_default();
        for ask in asks {
            self.answer_versions(ask);
        }
    }

    fn answer_versions(&self, ask: Ask) {
        let Some(document_id) = self.current_doc.get_untracked() else {
            return;
        };
        match ask {
            Ask::Send(command) => {
                let _ = self.to_logic.send(LogicCommand::Versions {
                    document_id,
                    command,
                });
            }
            Ask::ShowVersion(view) => {
                // The lane refuses each write of the version, as it does for
                // a reader (`BUS-050`).
                self.to_logic.set_role(view, ambre_core::Role::Viewer);
                self.left_version.set_value(Some(view));
                self.point_canvas(view);
            }
            Ask::ShowDocument => self.point_canvas(document_id),
            Ask::Copy(view) => self.copy(document_id, view),
            Ask::Say(said) => self.say_version(said),
        }
        let writing = match self.versions.with_untracked(State::view) {
            Some(_) => Writing::ReadOnly,
            None => self.role.get_untracked(),
        };
        self.access.set(writing);
    }

    fn point_canvas(&self, shown: Id<Document>) {
        if let Some(canvas) = self.canvas.get_value() {
            canvas.set_document(shown);
            canvas.document_opened();
        }
    }

    /// Copy `shown`: the document `document_id`, or an open version of it. The
    /// copy takes the name a copy of the document takes.
    pub(crate) fn copy(&self, document_id: Id<Document>, shown: Id<Document>) {
        let name = self.docs.with_untracked(|docs| {
            let item = docs.iter().find(|doc| doc.document_id == document_id);
            crate::trash::copy_name(item.and_then(|doc| doc.name.as_ref()))
        });
        let ask = crate::trash::Ask::Copy {
            source: shown,
            doc_type: self.handler.kind(),
            name,
        };
        let _ = crate::home::send(self.trash, &self.to_logic, ask);
    }

    fn say_version(&self, said: Said) {
        let undo = |msg: Msg| {
            let path = self.clone();
            // The menu of the version closed with the press, and what is made
            // under it goes with it. The notice stands longer.
            let run = self.page.upgrade()?.with(|| {
                let path = StoredValue::new_local(path);
                Callback::new(move |()| path.with_value(|path| path.tell_versions(msg.clone())))
            });
            Some(ToastAction {
                label: tr!("Undo").to_owned(),
                run,
            })
        };
        let (words, kind, action) = match said {
            Said::Saved => (tr!("Version saved"), ToastKind::Success, None),
            Said::Deleted(version) => (
                tr!("Version deleted"),
                ToastKind::Info,
                undo(Msg::DeleteUndone(version)),
            ),
            Said::Restored => (
                tr!("Version restored"),
                ToastKind::Success,
                undo(Msg::RestoreUndone),
            ),
            Said::NotRestored => (
                tr!("The version was not restored. The document is not changed."),
                ToastKind::Warning,
                None,
            ),
        };
        match action {
            Some(action) => {
                self.toasts.raise_with_action(kind, words, action);
            }
            None => {
                self.toasts.raise(kind, ToastVoice::Announced, words);
            }
        }
    }

    /// Say why a write changed nothing: the page shows an old version, or its
    /// user can only read.
    pub(crate) fn say_read_only(&self) {
        if self.versions.with_untracked(|state| state.view().is_some()) {
            self.toasts.raise_once(
                ToastKind::Info,
                tr!("This is an older version. Restore it to go on from it."),
            );
        } else {
            super::say_read_only(self.chrome_status.get_untracked(), self.toasts);
        }
    }
}

/// The browser-tier tests of the version history.
#[cfg(test)]
#[path = "version_history_tests.rs"]
mod tests;
