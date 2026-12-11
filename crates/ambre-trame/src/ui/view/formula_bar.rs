//! The formula bar as the view sees it for one frame (`trame-cell-editing`).

use crate::render::FormulaAction;

/// What the view does with a focused formula bar and no edit session.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum FormulaBarSync {
    /// Nothing moved.
    Idle,
    /// The user typed: open an edit session seeded with what the bar holds.
    OpenSession,
    /// The cell changed under an untouched bar, a collaborator's write: show
    /// the new value, and open nothing.
    Refresh,
}

/// The formula bar as the view sees it for one frame (`trame-cell-editing`).
///
/// The browser copies its signals and its focus in before the sync, and copies
/// the result back out. A host test sets the fields itself.
#[derive(Default)]
pub(crate) struct FormulaBar {
    /// The reference the name box shows: the selected range, whose anchor
    /// is the cell an edit will reach (`TRAME-UI-091`).
    pub(crate) reference: String,
    /// The text the bar holds.
    pub(crate) text: String,
    /// The text the view last wrote. The user typed in the bar exactly when
    /// `text` reads something else (`TRAME-UI-155`).
    pub(crate) shown: String,
    /// A commit or a cancel the bar raised, not served yet.
    pub(crate) action: Option<FormulaAction>,
    /// Whether the bar holds the keyboard focus.
    pub(crate) focused: BarFocus,
}

ambre_core::define_flag! {
    /// Whether the formula bar holds the keyboard focus.
    pub(crate) enum BarFocus {
        /// The focus is elsewhere: the grid, or outside the page.
        Blurred,
        /// The bar holds the focus, so a key types into it.
        Focused,
    }
}

/// The lengths alone: the reference names a sheet, and the texts are cell
/// content.
impl std::fmt::Debug for FormulaBar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let chars = |text: &str| text.chars().count();
        f.debug_struct("FormulaBar")
            .field("reference_chars", &chars(&self.reference))
            .field("text_chars", &chars(&self.text))
            .field("shown_chars", &chars(&self.shown))
            .field("action", &self.action)
            .field("focused", &self.focused)
            .finish()
    }
}

impl FormulaBar {
    /// Decide from the bar's text, the text the view last showed in it, and
    /// the active cell's stored `seed`. Only a text the user typed opens a
    /// session (`TRAME-UI-155`). A stored value that moved under the bar is a
    /// collaborator's. The session it would open is one the user never
    /// started.
    pub(crate) fn sync(&self, seed: &str) -> FormulaBarSync {
        if self.text != self.shown {
            FormulaBarSync::OpenSession
        } else if seed != self.shown {
            FormulaBarSync::Refresh
        } else {
            FormulaBarSync::Idle
        }
    }
}
