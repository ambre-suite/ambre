//! What the page tells the chrome of its headers and footers, and what it
//! takes back. The shell tells it the name of the document and the role of
//! the user (`features/ambre-spec-prose-headers-footers.md section 4`).

use ambre_bus::{Authored, Instant as Dated, Outbox};
use ambre_chrome::Writing;
use ambre_core::id::{Document, Id};
use ambre_core::{Flag as _, Name, Point, Px, Validated, View};
use ambre_prose::message::ProseCommand;
use ambre_prose::ui::band::ReadsOnly;
use ambre_prose::ui::input::ProseInput;
use ambre_prose::ui::state::{SendResult, send_edit, send_request};
use leptos::prelude::*;

use super::ProseView;

ambre_core::define_flag! {
    /// Whether this page changed the document since its last stamp.
    pub enum Wrote {
        /// It only showed it.
        Nothing,
        /// It sent at least one write.
        Something,
    }
}

/// What the page told the Logic thread of the document in view.
#[derive(Default)]
pub(super) struct Session {
    /// The name told last, `None` before the first one.
    named: Option<Option<Validated<Name>>>,
    wrote: Wrote,
    /// Where the pointer is over the page, until a key hides the handle of
    /// the block there (`PROSE-UI-724`).
    pub(super) pointed: Option<Point<Px<View>>>,
}

impl Session {
    /// Send a command of the user, and keep that it wrote.
    pub(super) fn send(
        &mut self,
        outbox: &mut Outbox<ProseCommand>,
        document_id: Id<Document>,
        command: ProseCommand,
    ) -> SendResult {
        if command.is_mutating() {
            self.wrote = Wrote::Something;
        }
        send_edit(outbox, document_id, command)
    }
}

impl ProseView {
    /// Take the role of the user and the name of the document. The name goes
    /// to the Logic thread when it differs from the one told last
    /// (`PROSE-FEAT-487`).
    pub(super) fn sync_session(&mut self) {
        let writing = self.annotations.writing.get_untracked();
        self.state
            .set_access(ReadsOnly::from_bool(writing == Writing::ReadOnly));
        let name = self.annotations.name.get_untracked();
        if self.fatal || self.outbox.is_busy() || self.session.named.as_ref() == Some(&name) {
            return;
        }
        let command = self.state.naming(name.clone());
        if send_edit(&mut self.outbox, self.document_id, command).accepted() {
            self.session.named = Some(name);
        }
    }

    /// Date the document once its text rests, when this page wrote it. A
    /// page that only shows the edits of others stamps nothing. The Logic
    /// thread keeps one stamp a day (`PROSE-FEAT-495`).
    pub(super) fn stamp(&mut self) {
        if std::mem::take(&mut self.session.wrote) == Wrote::Nothing {
            return;
        }
        let now = Dated::<Authored>::new(js_sys::Date::now() as u64);
        let command = self.state.stamping(now);
        send_edit(&mut self.outbox, self.document_id, command);
    }

    /// Ask for the recount the state owes, and stamp the document with it.
    /// Then ask for the count of a selection that rests (`PROSE-FEAT-516`).
    pub(super) fn settle_text(&mut self) {
        if let Some(command) = self.state.tick(self.now) {
            send_request(&self.outbox, self.document_id, command);
            self.stamp();
        }
        if let Some(command) = self.state.selection_query(self.now)
            && send_request(&self.outbox, self.document_id, command).accepted()
        {
            self.state.selection_asked();
        }
    }

    /// Act on a control of the bands. One that waits behind a busy outbox
    /// stays in its signal for a later frame.
    pub(super) fn take_band_pick(&mut self) {
        if self.fatal || self.outbox.is_busy() {
            return;
        }
        self.take_code_ask();
        let Some(pick) = self.annotations.band_pick.get_untracked() else {
            return;
        };
        self.annotations.band_pick.set(None);
        self.ask(&ProseInput::Band(pick));
        self.text_input.focus();
        self.dirty = true;
    }

    /// The command of a control of the section. A choice the view keeps for
    /// itself sends none.
    pub(super) fn take_section_pick(&mut self) -> Option<ProseCommand> {
        let pick = self.annotations.section_pick.get_untracked()?;
        self.annotations.section_pick.set(None);
        self.dirty = true;
        self.state.pick_section(pick)
    }

    /// Act on the list of languages: one command, or the keys back to the page
    /// (`PROSE-UI-676`).
    fn take_code_ask(&mut self) {
        let Some(ask) = self.annotations.code_ask.get_untracked() else {
            return;
        };
        self.annotations.code_ask.set(None);
        self.text_input.focus();
        if let Some(command) = ask.command() {
            self.ask(&ProseInput::Command(Box::new(command)));
        }
    }

    /// The menu of the creation bar held the focus: a command that enters a
    /// band gives the keys back to the page.
    pub(super) fn focus_for(&self, id: ambre_core::StaticKey<ambre_core::Commands>) {
        if self.state.enters_band(id) {
            self.text_input.focus();
        }
    }

    /// Publish the band that holds the caret, its frame, the footnotes and the
    /// settings of the bands (`PROSE-UI-605`, `PROSE-UI-608`, `PROSE-UI-616`).
    /// The texts of the selected picture (`PROSE-UI-644`), the names of the
    /// code blocks (`PROSE-UI-678`) and the empty tables of contents
    /// (`PROSE-UI-641`) follow.
    pub(super) fn publish_bands(&self) {
        let shown = &self.annotations;
        let focus = self.state.band_focus();
        if shown.band.get_untracked() != focus {
            shown.band.set(focus);
        }
        let frame = self.state.band_frame();
        if shown.band_frame.get_untracked() != frame {
            shown.band_frame.set(frame);
        }
        let names = self.state.code_names();
        if shown.code_names.with_untracked(|told| *told != names) {
            shown.code_names.set(names);
        }
        let handle = self.state.shown_handle(self.session.pointed);
        if shown.handle.get_untracked() != handle {
            shown.handle.set(handle);
        }
        let ghost = self.state.block_ghost();
        if shown.ghost.with_untracked(|told| *told != ghost) {
            shown.ghost.set(ghost);
        }
        let words = self.state.picture_words();
        if shown.picture_words.with_untracked(|told| *told != words) {
            shown.picture_words.set(words);
        }
        let empty = self.state.empty_contents();
        if shown.empty_contents.with_untracked(|told| *told != empty) {
            shown.empty_contents.set(empty);
        }
        let notes = self.state.notes_shown();
        if shown.notes.with_untracked(|told| *told != notes) {
            shown.notes.set(notes);
        }
        let bands = self.state.bands_here();
        if shown.bands.with_untracked(|told| *told != bands) {
            shown.bands.set(bands);
        }
        let section = self.state.section_shown();
        if shown.section.get_untracked() != section {
            shown.section.set(section);
        }
        let names = self.state.section_names();
        if shown.section_names.with_untracked(|told| *told != names) {
            shown.section_names.set(names);
        }
    }
}
