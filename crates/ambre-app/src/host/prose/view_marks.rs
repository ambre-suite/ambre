//! The formatting marks of the view: the toggle of the status bar draws
//! them, and the palette and the chord flip them (`PROSE-UI-442`).

use leptos::prelude::*;

use super::ProseView;

impl ProseView {
    /// Draw the formatting marks while the status bar toggle shows them:
    /// view state alone, nothing is sent (`PROSE-UI-442`).
    pub(super) fn sync_formatting_marks(&mut self) {
        let shown = self.annotations.formatting_marks.get_untracked();
        if self.state.formatting_marks != shown {
            self.state.formatting_marks = shown;
            self.dirty = true;
        }
    }

    /// The palette and the chord flip the marks in the view; the toggle of
    /// the band and the account follow it (`PROSE-UI-442`).
    pub(super) fn publish_formatting_marks(&self) {
        let marks = self.state.formatting_marks;
        if self.annotations.formatting_marks.get_untracked() != marks {
            self.annotations.formatting_marks.set(marks);
        }
    }
}
