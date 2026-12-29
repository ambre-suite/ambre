//! `Ctrl` with an arrow: the jumps to the edge of a block of filled cells
//! (`TRAME-UI-397`), each with its command and its chord.

use ambre_commands::{Key, KeyBinding, ModifierKeys, SelectionMode};
use ambre_core::{Commands, Flags, StaticKey};

use crate::message::Toward;
use crate::ui::commands as cmd;

/// Each jump: its command, the side it goes to, and whether it extends.
pub const BLOCK_JUMPS: [(StaticKey<Commands>, Toward, SelectionMode); 8] = [
    (cmd::JUMP_UP, Toward::Up, SelectionMode::Move),
    (cmd::JUMP_DOWN, Toward::Down, SelectionMode::Move),
    (cmd::JUMP_LEFT, Toward::Left, SelectionMode::Move),
    (cmd::JUMP_RIGHT, Toward::Right, SelectionMode::Move),
    (cmd::SELECT_UP, Toward::Up, SelectionMode::Extend),
    (cmd::SELECT_DOWN, Toward::Down, SelectionMode::Extend),
    (cmd::SELECT_LEFT, Toward::Left, SelectionMode::Extend),
    (cmd::SELECT_RIGHT, Toward::Right, SelectionMode::Extend),
];

/// The jump the command `id` runs.
#[must_use]
pub fn of_command(id: StaticKey<Commands>) -> Option<(Toward, SelectionMode)> {
    BLOCK_JUMPS
        .iter()
        .find(|(command, ..)| *command == id)
        .map(|(_, toward, mode)| (*toward, *mode))
}

/// The jump a chord on the grid runs, read off the command table.
pub(crate) fn of_chord(key: Key, mods: Flags<ModifierKeys>) -> Option<(Toward, SelectionMode)> {
    let chord = KeyBinding::new(mods, key);
    BLOCK_JUMPS
        .iter()
        .find(|(id, ..)| {
            ambre_commands::find(cmd::COMMANDS, *id)
                .is_some_and(|command| command.keybindings.contains(&chord))
        })
        .map(|(_, toward, mode)| (*toward, *mode))
}
