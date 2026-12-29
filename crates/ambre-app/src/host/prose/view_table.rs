//! What the context panel reads of a table, published each frame, and the
//! writes its controls ask for (`features/ambre-spec-prose-table-configuration.md
//! section 4`).

use ambre_draw::Consumed;
use ambre_prose::ui::input::ProseInput;
use leptos::prelude::*;

use super::ProseView;

impl ProseView {
    /// A command of the table that moves the view alone and sends nothing. It
    /// is a pick of cells (`PROSE-FEAT-394`), or the palette's table entry,
    /// which opens the size picker under the caret (`PROSE-UI-486`).
    pub(super) fn take_table_command(
        &mut self,
        id: ambre_core::StaticKey<ambre_core::Commands>,
    ) -> bool {
        if self.state.pick_command(id).is_some() || self.state.picker_command(id).is_some() {
            self.dirty = true;
            return true;
        }
        false
    }

    /// Publish what of a table holds the focus and the cells a control would
    /// write over (`PROSE-UI-472` to `PROSE-UI-478`). Where the bar over them
    /// sits and what the sections show of them follow.
    pub(super) fn publish_table(&self) {
        let place = self.state.place();
        if self.annotations.place.get_untracked() != place {
            self.annotations.place.set(place);
        }
        let focus = self.state.table_focus();
        if self.annotations.table_focus.get_untracked() != focus {
            self.annotations.table_focus.set(focus);
        }
        let scope = self.state.cell_scope();
        if self.annotations.cell_scope.get_untracked() != scope {
            self.annotations.cell_scope.set(scope);
        }
        let bar = self.state.cell_bar();
        if self.annotations.cell_bar.get_untracked() != bar {
            self.annotations.cell_bar.set(bar);
        }
        let picker = self.state.table_picker_at();
        if self.annotations.table_picker.get_untracked() != picker {
            self.annotations.table_picker.set(picker);
        }
        self.publish_ref_picker();
        let signs = self.state.sign_picker_at();
        if self.annotations.sign_picker.get_untracked() != signs {
            self.annotations.sign_picker.set(signs);
        }
        let room = self.state.table_room();
        if self.annotations.table_room.get_untracked() != room {
            self.annotations.table_room.set(room);
        }
        let reading = self.state.cell_reading();
        if self.annotations.cell_reading.get_untracked() != reading {
            self.annotations.cell_reading.set(reading);
        }
    }

    /// Act on the write a control of a table section asked for: one
    /// command, one undo item (`PROSE-FEAT-397`). One that waits behind a
    /// busy outbox stays in its signal for a later frame.
    pub(super) fn take_table_write(&mut self) {
        if self.fatal || self.outbox.is_busy() {
            return;
        }
        let Some(command) = self.annotations.take_table_write() else {
            return;
        };
        self.ask(&ProseInput::Command(Box::new(command)));
    }

    /// Act on a press of the size picker: one table after the block of the
    /// caret, or the picker closed (`PROSE-FEAT-437`). A press that waits
    /// behind a busy outbox stays in its signal for a later frame.
    pub(super) fn take_table_pick(&mut self) {
        if self.fatal || self.outbox.is_busy() {
            return;
        }
        let Some(pick) = self.annotations.table_pick.get_untracked() else {
            return;
        };
        self.annotations.table_pick.set(None);
        // A field of the picker may hold the focus, and it goes with it.
        self.text_input.focus();
        self.ask(&ProseInput::TablePick(pick));
    }

    /// Act on a press of the picker of a cross reference: one reference at the
    /// caret, or the picker closed (`PROSE-UI-583`). The keys go back to the
    /// page.
    pub(super) fn take_ref_pick(&mut self) {
        if self.fatal || self.outbox.is_busy() {
            return;
        }
        let Some(pick) = self.annotations.ref_pick.get_untracked() else {
            return;
        };
        self.annotations.ref_pick.set(None);
        self.text_input.focus();
        self.ask(&ProseInput::RefPick(pick));
    }

    /// Act on the presses of the picker of a special character, in order: one
    /// sign each, at the caret (`PROSE-UI-731`). The keys go back to the page
    /// once the picker closes.
    pub(super) fn take_sign_picks(&mut self) {
        let picks = self.annotations.sign_picks;
        if self.fatal || self.outbox.is_busy() || picks.with_untracked(Vec::is_empty) {
            return;
        }
        for pick in picks.try_update(std::mem::take).unwrap_or_default() {
            if pick == ambre_prose::ui::sign_picker::SignPick::Close {
                self.text_input.focus();
            }
            self.ask(&ProseInput::SignPick(pick));
        }
    }

    /// Publish where that picker hangs and what it lists.
    pub(super) fn publish_ref_picker(&self) {
        let shown = &self.annotations;
        let at = self.state.ref_picker_at();
        if shown.ref_picker.get_untracked() != at {
            shown.ref_picker.set(at);
        }
        let targets = self.state.cross_refs.offered();
        if shown
            .ref_targets
            .with_untracked(|told| told.as_ref() != targets)
        {
            shown.ref_targets.set(targets.cloned());
        }
    }

    /// Enter in the page with the size picker drawn: it hands the size the
    /// picker shows, as a press of Insert does (`PROSE-UI-501`).
    pub(in crate::host::prose) fn enter_picks(&self, input: &ProseInput) -> Consumed {
        let ProseInput::Key {
            key: ambre_prose::ui::input::ProseKey::Enter,
            mods,
        } = input
        else {
            return Consumed::No;
        };
        let Some((rows, cols)) = self.annotations.picker_size.get_untracked() else {
            return Consumed::No;
        };
        if !mods.is_empty() {
            return Consumed::No;
        }
        self.annotations
            .table_pick
            .set(Some(ambre_prose::ui::table_picker::TablePick::Size(
                rows, cols,
            )));
        Consumed::Yes
    }
}
