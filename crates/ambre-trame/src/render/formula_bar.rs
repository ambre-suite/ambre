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
    /// Give the focus back to the grid, and leave an open edit as it is.
    Leave,
}
