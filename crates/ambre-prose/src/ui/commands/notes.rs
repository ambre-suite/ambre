//! The three commands of a footnote, and the one of a cross reference.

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

/// The words of the slash item, which opens the picker.
pub const REFERENCE_ITEM: ambre_commands::TitleWords = ambre_commands::words!("Cross reference");

/// Refer to a heading, a picture or a note.
pub(super) const REFERENCE_ENTRY: Command = Command {
    id: INSERT_REFERENCE,
    title: REFERENCE_ITEM,
    icon: Some(StaticKey::<Icons>::new("reference")),
    trigger: ambre_commands::Trigger::Slash(REFERENCE_ITEM),
    keybindings: &[],
    category: INSERT,
    home: Home::CreationBar,
    description: None,
};

/// The words of the slash item and of the command, which open the picker.
pub const SIGN_ITEM: ambre_commands::TitleWords = ambre_commands::words!("Special characters");

/// Insert a special character.
pub(super) const SIGN_ENTRY: Command = Command {
    id: INSERT_SIGN,
    title: SIGN_ITEM,
    icon: Some(StaticKey::<Icons>::new("omega")),
    trigger: ambre_commands::Trigger::Slash(SIGN_ITEM),
    keybindings: &[],
    category: INSERT,
    home: Home::CreationBar,
    description: None,
};
