//! The actions of the HTML formula bar, shared by the UI thread and the
//! Leptos chrome.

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
    /// Give the focus back to the grid, and leave an open edit as it is.
    Leave,
}

/// What the edit session of the grid holds, as the chrome shows it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LiveEdit {
    /// No cell is edited.
    #[default]
    Closed,
    /// A cell is edited, and its text is no formula.
    Text,
    /// A formula is edited: its references take their colours.
    Formula,
}
