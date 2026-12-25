//! The copy of a format from one text to another, in the view
//! (`features/ambre-spec-prose-toolbar.md section 1.11`).
//!
//! The view holds the mode alone. The Logic thread holds the format, so no
//! document data stays here (`PROSE-UI-057`).

use crate::message::{FormatStep, ProseCommand};
use crate::ui::caret::Spot;
use crate::ui::commands::COPY_FORMAT;
use crate::ui::panel::PickedSelection;
use crate::ui::state::{ProseUiState, SendResult};
use ambre_core::{Commands, StaticKey};

/// Whether the next selection made with the pointer takes the format copied.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FormatCopy {
    #[default]
    Off,
    /// The next selection takes the format, which ends the mode. It keeps
    /// the selection the format came from, so a second press on it reads as
    /// a double press.
    Once((Spot, Spot)),
    /// Each selection takes the format until Escape or a press.
    Kept,
}

impl FormatCopy {
    #[must_use]
    pub fn is_on(self) -> bool {
        self != Self::Off
    }
}

impl ProseUiState {
    /// Act on one of the two commands of the format copy.
    ///
    /// A press of the take starts the mode, a second one on the same
    /// selection keeps it, and a third ends it (`PROSE-UI-528`). No clock
    /// tells them apart, so two slow taps of a finger count as well. The lay
    /// writes over the selection, or over the word of the caret
    /// (`PROSE-UI-531`).
    pub(crate) fn copy_format(
        &mut self,
        id: StaticKey<Commands>,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) {
        if id != COPY_FORMAT {
            if let Some(PickedSelection { anchor, focus }) = self.picked_selection() {
                self.lay_over((anchor, focus), send);
            }
            return;
        }
        if self.format_copy == FormatCopy::Kept {
            self.format_copy = FormatCopy::Off;
            return;
        }
        // A picture and a selection of cells hold no text format to take.
        if self.picture_selected.is_some() || self.cell_range().is_some() {
            return;
        }
        let Some(source) = self.marks_spots() else {
            return;
        };
        if self.format_copy == FormatCopy::Once(source) {
            self.format_copy = FormatCopy::Kept;
            return;
        }
        let taken = send(ProseCommand::CopyFormat {
            anchor: source.0,
            focus: source.1,
            step: FormatStep::Take,
        });
        if taken.accepted() {
            self.format_copy = FormatCopy::Once(source);
        }
    }

    /// The pointer made a selection: it takes the format while the mode is
    /// on (`PROSE-UI-527`).
    pub(crate) fn lay_on_pointer(&mut self, send: &mut dyn FnMut(ProseCommand) -> SendResult) {
        if self.format_copy.is_on()
            && let Some(selection) = self.selection()
        {
            self.lay_over(selection, send);
        }
    }

    /// Lay the format over `selection`, which ends a mode that serves once.
    /// A selection of cells takes none (`PROSE-UI-532`).
    fn lay_over(
        &mut self,
        (anchor, focus): (Spot, Spot),
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) {
        if self.cell_range().is_some() {
            return;
        }
        let laid = send(ProseCommand::CopyFormat {
            anchor,
            focus,
            step: FormatStep::Lay,
        });
        if laid.accepted() && self.format_copy != FormatCopy::Kept {
            self.format_copy = FormatCopy::Off;
        }
    }

    /// End the mode. Answers whether it was on: an Escape that ends it does
    /// nothing else (`PROSE-UI-530`).
    pub(crate) fn end_format_copy(&mut self) -> bool {
        std::mem::take(&mut self.format_copy).is_on()
    }
}
