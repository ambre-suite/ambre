//! The actions of the HTML formula bar, shared by the UI thread and the
//! Leptos chrome.

use ambre_core::StepDirection;
use ambre_core::index::Pos;

use crate::ui::completion::Offer;

/// Direction the active cell moves after a formula bar commit via Enter or Tab.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CommitDirection {
    Down,
    Right,
    Stay,
}

/// Action emitted by the HTML formula bar input. It commits the edit with
/// the cursor-navigation direction, fills the whole selection with the
/// value (Ctrl/Cmd+Enter), or cancels it without writing.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FormulaAction {
    Commit(CommitDirection),
    /// Ctrl/Cmd+Enter: write the value to every cell of the current selection,
    /// keeping the selection and active cell put.
    CommitFill,
    Cancel,
    /// The `$` button: turn the reference at the caret to its next anchored
    /// form (`TRAME-UI-364`).
    TurnAnchors,
    /// Take the function at a place of the list (`TRAME-UI-372`).
    TakeOffer(Pos<Offer>),
    /// Choose another function of the list.
    StepOffer(StepDirection),
    /// Close the list, and leave the formula open.
    DismissOffers,
    /// Give the focus back to the grid, and leave an open edit as it is.
    Leave,
}

impl FormulaAction {
    /// Whether the action is about the formula as the editor holds it. Any
    /// other one is about the text of the bar.
    #[must_use]
    pub fn is_of_editor(&self) -> bool {
        matches!(
            self,
            Self::TurnAnchors | Self::TakeOffer(_) | Self::StepOffer(_) | Self::DismissOffers
        )
    }
}
