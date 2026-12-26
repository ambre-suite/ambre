//! The commands of a review: the view of the panel, the suggestion at the
//! caret and the suggestion mode.

use super::ids::*;
use super::titles::*;
use ambre_commands::{Command, Home};
use ambre_core::{Icons, StaticKey};

/// Show the review in the context panel.
pub(super) const SHOW_REVIEW_ENTRY: Command = Command {
    id: SHOW_REVIEW,
    title: SHOW_REVIEW_TITLE,
    icon: Some(StaticKey::<Icons>::new("comment-outline")),
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[],
    category: REVIEW,
    home: Home::ContextPanel,
    description: None,
};

/// Accept the suggestion at the caret.
pub(super) const ACCEPT_SUGGESTION_ENTRY: Command = Command {
    id: ACCEPT_SUGGESTION,
    title: ACCEPT_SUGGESTION_TITLE,
    icon: Some(StaticKey::<Icons>::new("suggestion-accept")),
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[],
    category: REVIEW,
    home: Home::ContextPanel,
    description: None,
};

/// Reject the suggestion at the caret.
pub(super) const REJECT_SUGGESTION_ENTRY: Command = Command {
    id: REJECT_SUGGESTION,
    title: REJECT_SUGGESTION_TITLE,
    icon: Some(StaticKey::<Icons>::new("suggestion-reject")),
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[],
    category: REVIEW,
    home: Home::ContextPanel,
    description: None,
};

/// Turn suggestion mode on or off.
pub(super) const SUGGEST_CHANGES_ENTRY: Command = Command {
    id: SUGGEST_CHANGES,
    title: SUGGEST_CHANGES_TITLE,
    icon: Some(StaticKey::<Icons>::new("file-document-edit-outline")),
    // `Ctrl+Shift+E` centres a paragraph, as in Google Docs, so the
    // mode takes the chord Docs gives it.
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[SUGGEST_CHANGES_CHORD],
    category: REVIEW,
    home: Home::StatusBar,
    description: None,
};
