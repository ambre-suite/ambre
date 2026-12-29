//! The formula bar as the view sees it for one frame (`trame-cell-editing`).

use super::TrameView;
use crate::render::FormulaAction;
use crate::ui::completion::LiveEdit;
use ambre_core::index::Span;
use ambre_core::text_offset::Byte;
#[cfg(target_arch = "wasm32")]
use leptos::prelude::{GetUntracked, Set};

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
    /// The bytes its caret or its selection holds, while it has the focus.
    pub(crate) held: Option<Span<Byte>>,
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
    /// Whether the bar holds something the grid has not read: an action, or a
    /// text the user typed.
    fn owes(&self) -> Owed {
        <Owed as ambre_core::Flag>::from_bool(self.action.is_some() || self.text != self.shown)
    }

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

ambre_core::define_flag! {
    /// Whether the formula bar holds something the grid has not read.
    enum Owed {
        /// The grid read all of it.
        Nothing,
        /// A typed text, a commit or a cancel waits.
        Waiting,
    }
}

impl TrameView {
    /// What the open session holds, for the chrome.
    #[cfg_attr(
        all(not(target_arch = "wasm32"), not(test)),
        expect(dead_code, reason = "the browser frame alone publishes it")
    )]
    pub(crate) fn live_edit(&self) -> LiveEdit {
        match self.editor.as_ref() {
            None => LiveEdit::Closed,
            Some(editor) if editor.text().starts_with('=') => {
                LiveEdit::Formula(self.formula_help())
            }
            Some(_) => LiveEdit::Text,
        }
    }

    /// Copy the bar of the page in, sync it with the grid, and copy the text
    /// and the served action back out.
    pub(super) fn exchange_formula_bar(&mut self) {
        self.read_formula_bar();
        self.sync_formula_bar();
        #[cfg(target_arch = "wasm32")]
        {
            if self.formula_text.get_untracked() != self.formula.text {
                self.formula_text.set(self.formula.text.clone());
            }
            let live = self.live_edit();
            if self.live_edit.get_untracked() != live {
                self.live_edit.set(live);
            }
            if self.formula.action.is_none() && self.formula_action.get_untracked().is_some() {
                self.formula_action.set(None);
            }
        }
    }

    /// Serve what the bar holds before an input the grid is about to handle
    /// (`TRAME-UI-278`), or a command of the chrome (`TRAME-UI-279`). A commit of the cell editor that waits for its paint
    /// flush goes first.
    pub fn serve_formula_bar(&mut self) {
        if self.pending_commit.is_some() {
            return;
        }
        self.read_formula_bar();
        if self.formula.owes() == Owed::Waiting {
            self.exchange_formula_bar();
        }
    }

    /// Copy in what the formula bar of the page holds.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn read_formula_bar(&mut self) {
        self.formula.text = self.formula_text.get_untracked();
        self.formula.action = self.formula_action.get_untracked();
        self.formula.focused =
            <BarFocus as ambre_core::Flag>::from_bool(super::formula_input_focused());
        self.formula.held = super::browser::formula_input_held();
    }

    /// The host build mounts no chrome: a test sets the fields itself.
    #[cfg(not(target_arch = "wasm32"))]
    fn read_formula_bar(&mut self) {}
}
