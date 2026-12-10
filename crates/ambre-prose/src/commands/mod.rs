//! Prose's command registry: one `Command` per affordance the shell offers
//! (`ambre-spec-commands.md`, `UI-THREAD-019`).
//!
//! Only the commands the shell routes live here. The text chords (typing,
//! moving the caret) are decoded by the view from the input pipe, and no
//! table names them. Undo and redo are described here for their menu rows,
//! and the view decodes their chords too: the shell binds none of them.

/// The command ids and categories, the menus and the mark each format control sets.
mod ids;
/// The command table, the file menu and the shell key bindings.
mod table;
/// The title of each command, in every locale.
mod titles;

pub use ids::{
    ACCEPT_SUGGESTION, BAR_MARKS, BOLD, CLEAR_FORMATTING, CODE, COMMENT, COMMENT_SELECTION,
    CONTEXT_MENU, COPY, CUT, EXPORT_HTML, EXPORT_HTML_REVIEWED, EXPORT_MARKDOWN, EXPORT_ODT,
    EXPORT_ODT_REVIEWED, EXPORT_PDF, EXPORT_WORD, EXPORT_WORD_REVIEWED, FIT_WINDOW, FORMAT_BAR,
    IMPORT, IMPORT_HTML, IMPORT_MARKDOWN, IMPORT_ODT, IMPORT_WORD, INSERT_PICTURE,
    INSERT_SEPARATOR, INSERT_TABLE, INSERT_TEXT, ITALIC, LINK, MENU_CLIPBOARD, MENU_GROUP_ENDS,
    PALETTE, PANEL_MARKS, PASTE, PASTE_PLAIN, REDO, REJECT_SUGGESTION, SAVE_FILE, STRIKETHROUGH,
    SUBSCRIPT, SUGGEST_CHANGES, SUPERSCRIPT, UNDERLINE, UNDO, formats_selection, mark_key,
};
pub use table::{COMMANDS, FILE_MENU, bind_keys};

/// The defect checks of the command table.
#[cfg(test)]
mod tests;
