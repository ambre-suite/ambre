//! The answers of the Logic thread, as the Prose view takes them. A frame
//! begins with them, and behind a modal they are all that runs
//! (`ambre-spec-frame.md`, section 2).

use super::*;

impl ProseView {
    /// Take the answers of the Logic thread, and publish what the reasons of a
    /// command read. A frame begins with it, and behind a modal nothing else runs
    /// (`CANVAS-119`). So no gesture moves on, no caret blinks and no popover
    /// opens before the modal closes.
    pub fn hear(&mut self) {
        loop {
            match self.from_logic.try_recv() {
                Ok(
                    UiEvent::Viewport { document_id, event }
                    | UiEvent::Presence { document_id, event },
                ) if document_id == self.document_id
                    || ambre_prose::ui::input::outlives_its_document(&event) =>
                {
                    let answer = if ambre_prose::ui::probe::lays_out(&event) {
                        Answer::Layout
                    } else {
                        Answer::Other
                    };
                    self.state.apply_event(&event);
                    self.annotations.show_find(&self.state, &event);
                    let answered =
                        self.probe
                            .answered(crate::host::probe::now(), &self.state.draft, answer);
                    self.timeline.record(answered);
                    self.timeline
                        .count(ProbeName::ConfirmFrames, self.probe.take_counts());
                    if let Some(file) = self.state.take_export() {
                        download(&file.filename, &file.media_type, &file.bytes);
                    }
                    self.dirty = true;
                }
                Ok(UiEvent::FatalError { cause }) => {
                    self.signal_fatal(ambre_chrome::commands::failure::fatal(cause))
                }
                Ok(_) => {}
                Err(ambre_bus::conduit::TryRecvError::Empty) => break,
                Err(ambre_bus::conduit::TryRecvError::Disconnected) => {
                    self.signal_fatal(ambre_chrome::commands::tr!("Logic thread disconnected"));
                    break;
                }
            }
        }
        self.publish_place();
    }

    /// Publish what the reasons of a command read, on a change alone
    /// (`CHROME-727`).
    pub(super) fn publish_place(&self) {
        let place = self.state.place();
        if self.annotations.place.get_untracked() != place {
            self.annotations.place.set(place);
        }
    }
}
