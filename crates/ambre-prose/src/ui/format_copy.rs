//! The copy of a format from one text to another, in the view
//! (`features/ambre-spec-prose-toolbar.md section 1.11`).
//!
//! The view holds the mode alone. The Logic thread holds the format, so no
//! document data stays here (`PROSE-UI-057`).

use crate::message::{FormatStep, ProseCommand};
use crate::ui::caret::Spot;
use crate::ui::panel::PickedSelection;
use crate::ui::state::{ProseUiState, SendResult};
use ambre_draw::Consumed;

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

impl ProseUiState {
    /// Act on one of the two commands of the format copy.
    ///
    /// A press of the take starts the mode, a second one on the same
    /// selection keeps it, and a third ends it (`PROSE-UI-534`). No clock
    /// tells them apart, so two slow taps of a finger count as well. The lay
    /// writes over the selection, or over the word of the caret
    /// (`PROSE-UI-537`).
    pub(crate) fn copy_format(
        &mut self,
        step: FormatStep,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) {
        if step == FormatStep::Lay {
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
            step,
        });
        if taken.accepted() {
            self.format_copy = FormatCopy::Once(source);
            self.format_taken = crate::ui::why_off::FormatTaken::Yes;
        }
    }

    /// The pointer made a selection: it takes the format while the mode is
    /// on (`PROSE-UI-533`).
    pub(crate) fn lay_on_pointer(&mut self, send: &mut dyn FnMut(ProseCommand) -> SendResult) {
        if self.format_copy != FormatCopy::Off
            && let Some(selection) = self.selection()
        {
            self.lay_over(selection, send);
        }
    }

    /// Lay the format over `selection`, which ends a mode that serves once.
    /// A selection of cells takes none (`PROSE-UI-538`).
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

    /// End the mode. An Escape that ends it is consumed, and does nothing
    /// else (`PROSE-UI-536`).
    pub(crate) fn end_format_copy(&mut self) -> Consumed {
        Consumed::yes_if(std::mem::take(&mut self.format_copy) != FormatCopy::Off)
    }
}
