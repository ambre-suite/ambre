//! The chords the shell routes for Prose (`UI-THREAD-019`).

use ambre_commands::{Command, Keymap};

use super::{
    ALIGNMENTS, CHANGE_CASE, COMMANDS, COPY_FORMAT, FIND, FOOTNOTE, FORMAT_BAR, FORMATTING_MARKS,
    HEADING_LEVELS, INSERT_PAGE_BREAK, LINK, LINK_CHORD, MOVE_DOWN, MOVE_UP, PALETTE, PASTE_FORMAT,
    REPLACE, SUGGEST_CHANGES,
};

/// Bind the chords the shell routes for Prose.
pub fn bind_keys(keymap: &mut Keymap) {
    for id in FORMAT_BAR
        .map(|(id, _)| id)
        .into_iter()
        .chain(ALIGNMENTS.map(|(id, _)| id))
        .chain(HEADING_LEVELS.map(|(id, _)| id))
        .chain([
            PALETTE,
            SUGGEST_CHANGES,
            FIND,
            REPLACE,
            FORMATTING_MARKS,
            COPY_FORMAT,
            PASTE_FORMAT,
            CHANGE_CASE,
            FOOTNOTE,
            INSERT_PAGE_BREAK,
            MOVE_UP,
            MOVE_DOWN,
        ])
    {
        if let Some(chord) = ambre_commands::find(COMMANDS, id).and_then(Command::chord) {
            keymap.bind(chord, id);
        }
    }
    // Link takes its second step after the chord of the palette
    // (`CHROME-575`).
    keymap.bind_two_step(LINK_CHORD, LINK);
}
