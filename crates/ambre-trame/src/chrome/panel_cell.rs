//! What one edit of a shared cell control does to the sheet.

use ambre_chrome::cell::{CellEdit, MergeGesture};
use ambre_core::{Commands, StaticKey};

use crate::message::{BorderEdit, StylePatch};
use crate::ui::commands as registry;

/// What the sheet does with one neutral edit of a shared cell control
/// (`CHROME-648`): one style patch, or one command of its registry.
#[derive(Debug, Clone, PartialEq)]
pub enum CellAction {
    /// A style patch that names the one property its control names
    /// (`CHROME-649`).
    Style(StylePatch),
    /// A command of the sheet: the merges live in its merge map, not in a
    /// cell style.
    Command(StaticKey<Commands>),
}

/// The one action the sheet takes for `edit` (`CHROME-648`, `CHROME-649`).
#[must_use]
pub fn cell_action(edit: CellEdit) -> CellAction {
    let style = CellAction::Style;
    match edit {
        CellEdit::Fill(bg) => style(StylePatch {
            bg: Some(bg),
            ..Default::default()
        }),
        CellEdit::Borders { preset, pen } => style(StylePatch {
            border: Some(BorderEdit { preset, pen }),
            ..Default::default()
        }),
        CellEdit::HAlign(h_align) => style(StylePatch {
            h_align: Some(h_align),
            ..Default::default()
        }),
        CellEdit::VAlign(v_align) => style(StylePatch {
            v_align: Some(v_align),
            ..Default::default()
        }),
        CellEdit::Merge(gesture) => CellAction::Command(match gesture {
            MergeGesture::Merge => registry::MERGE,
            MergeGesture::Across => registry::MERGE_ACROSS,
            MergeGesture::Down => registry::MERGE_DOWN,
            MergeGesture::Unmerge => registry::UNMERGE,
        }),
    }
}
