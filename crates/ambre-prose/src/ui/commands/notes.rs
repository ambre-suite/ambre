//! The three commands of a footnote.

use super::ids::*;
use super::titles::*;
use ambre_commands::{Command, Home, KeyBinding, KeyChar};
use ambre_core::{Categories, Icons, StaticKey};

/// Going round a footnote, and removing it.
const NOTE: StaticKey<Categories> = StaticKey::<Categories>::new("note");

/// Add a footnote at the caret.
pub(super) const FOOTNOTE_ENTRY: Command = Command {
    id: FOOTNOTE,
    title: FOOTNOTE_TITLE,
    icon: Some(StaticKey::<Icons>::new("footnote")),
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[KeyBinding::new(
        ambre_commands::ModifierKeys::PRIMARY_ALT,
        ambre_commands::Key::Char(KeyChar::new('f')),
    )],
    category: INSERT,
    home: Home::CreationBar,
    description: None,
};

/// Go from a note to its number.
pub(super) const FOOTNOTE_CALL_ENTRY: Command = Command {
    id: FOOTNOTE_CALL,
    title: FOOTNOTE_CALL_TITLE,
    icon: Some(StaticKey::<Icons>::new("footnote")),
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[],
    category: NOTE,
    home: Home::ContextMenu,
    description: None,
};

/// Remove a note and its number.
pub(super) const DELETE_FOOTNOTE_ENTRY: Command = Command {
    id: DELETE_FOOTNOTE,
    title: DELETE_FOOTNOTE_TITLE,
    icon: Some(StaticKey::<Icons>::new("note-delete")),
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[],
    category: NOTE,
    home: Home::ContextMenu,
    description: None,
};
