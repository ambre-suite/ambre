//! The handle beside a block: its drag and its menu
//! (`features/ambre-spec-prose-block-moves.md section 4`).

use ambre_prose::chrome::MenuKind;
use ambre_prose::ui::block_handle::HandleStep;
use leptos::prelude::*;

use super::{ProseInput, ProseView};

impl ProseView {
    /// Follow the pointer on the handle: the line that shows the place, then
    /// the move, or the menu of the block. A step that waits behind a busy
    /// outbox stays in its signal for a later frame.
    pub(super) fn take_handle(&mut self) {
        let steps = self.annotations.handle_steps;
        if self.fatal || self.outbox.is_busy() || steps.with_untracked(Vec::is_empty) {
            return;
        }
        for step in steps.try_update(std::mem::take).unwrap_or_default() {
            // Escape and the letters that follow reach the page.
            if matches!(step, HandleStep::Grab(_) | HandleStep::Menu(..)) {
                self.text_input.focus();
            }
            if let Some(command) = self.state.take_handle(step) {
                self.ask(&ProseInput::Command(Box::new(command)));
            }
        }
        if let Some(at) = self.state.menu_at.take() {
            self.annotations.menu_kind.set(MenuKind::Block);
            self.annotations.menu.set(Some(at));
        }
        self.publish_toolbar();
        self.dirty = true;
    }
}
