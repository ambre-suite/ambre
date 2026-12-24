//! What the context panel reads of a table, published each frame, and the
//! writes its controls ask for (`features/ambre-spec-prose-table-configuration.md
//! section 4`).

use ambre_canvas::BusyLevel;
use ambre_draw::Consumed;
use ambre_prose::ui::input::ProseInput;
use ambre_prose::ui::state::send_edit;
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
        send_edit(&mut self.outbox, self.document_id, command);
        self.busy_pub
            .publish(BusyLevel::from_busy(self.outbox.is_busy()));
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
        let (outbox, document_id) = (&mut self.outbox, self.document_id);
        let mut send = |command| send_edit(outbox, document_id, command);
        self.dirty |= self
            .state
            .handle_input(&ProseInput::TablePick(pick), &mut send)
            .is_yes();
        self.busy_pub
            .publish(BusyLevel::from_busy(self.outbox.is_busy()));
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

    /// Act on a pick of the slash menu or of the size picker that waits for
    /// the next frame. The host calls it before each input, so a letter typed
    /// right after a press of Insert comes after the table (`PROSE-UI-500`).
    pub(in crate::host::prose) fn take_picks(&mut self) {
        self.take_table_pick();
        self.take_slash_pick();
    }
}
