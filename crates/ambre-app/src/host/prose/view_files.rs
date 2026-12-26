//! The files dragged over the page: the place their pictures take, and the
//! drop (`features/ambre-spec-prose-images.md section 4`).

use leptos::prelude::*;

use super::{ProseInput, ProseView};

impl ProseView {
    /// Follow a drag of files: the line that shows the place, then the
    /// pictures let go (`PROSE-UI-599`). A drag that waits behind a busy
    /// outbox stays in its signal for a later frame.
    pub(super) fn take_file_drag(&mut self) {
        let steps = self.annotations.file_drag;
        if self.fatal || self.outbox.is_busy() || steps.with_untracked(Vec::is_empty) {
            return;
        }
        for step in steps.try_update(std::mem::take).unwrap_or_default() {
            if let Some(command) = self.state.take_file_drag(step) {
                self.ask(&ProseInput::Command(Box::new(command)));
            }
        }
        self.dirty = true;
    }
}
