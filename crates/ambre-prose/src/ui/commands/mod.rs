//! Prose's command registry: one `Command` per affordance the shell offers
//! (`ambre-spec-commands.md`, `UI-THREAD-019`).
//!
//! Only the commands the shell routes live here. The text chords (typing,
//! moving the caret) are decoded by the view from the input pipe, and no
//! table names them. Undo and redo are described here for their menu rows,
//! and the view decodes their chords too: the shell binds none of them.

/// The commands of the block that holds the focus.
mod blocks;
/// The page break and the section break.
mod breaks;
/// The commands of the case of the letters.
mod cases;
/// The commands of a table: its lines, its merge, its selects and its delete.
mod cells;
/// The commands of the six heading levels and their chords.
mod headings;
/// The command ids and categories, the menus and the mark each format control sets.
mod ids;
/// The key bindings the shell holds.
mod keys;
/// The commands of a footnote.
mod notes;
/// The question of the PDF export.
mod pdf;
/// The commands of a review.
mod review;
/// The rows of the spelling group of the page menu.
mod spelling;
/// The command table and the file menu.
mod table;
/// The title of each command, in every locale.
mod titles;

pub use blocks::{
    BLOCK_MENU, CONTENTS_DELETE, CONTENTS_LEVELS, CONTENTS_MENU, CONTENTS_NUMBERS, DELETE_BLOCK,
    MOVE_DOWN, MOVE_UP, PICTURE_ALT, PICTURE_BESIDE, PICTURE_CAPTION, PICTURE_DELETE, PICTURE_MENU,
    move_step,
};
pub use breaks::{
    BREAK_MENU, INSERT_PAGE_BREAK, INSERT_SECTION_BREAK, PAGE_BREAK_ITEM, SECTION_BREAK_ITEM,
    break_kind,
};
pub use cases::{
    CAPITAL_PER_WORD, CASE_MENU, CHANGE_CASE, LOWER_CASE, SENTENCE_CASE, UPPER_CASE, case_step,
};
pub use cells::{
    TABLE_CONTEXT_MENU, TABLE_DELETE, TABLE_DELETE_COLS, TABLE_DELETE_ROWS, TABLE_DISTRIBUTE,
    TABLE_INSERT_ABOVE, TABLE_INSERT_BELOW, TABLE_INSERT_LEFT, TABLE_INSERT_RIGHT, TABLE_MENU,
    TABLE_MERGE, TABLE_MERGE_ACROSS, TABLE_MERGE_DOWN, TABLE_REPEAT_HEADER, TABLE_SELECT_COL,
    TABLE_SELECT_ROW, TABLE_SELECT_TABLE, TABLE_UNMERGE,
};
pub use headings::{HEADING_LEVELS, heading_level, kind_chord};
pub use ids::{
    ACCEPT_SUGGESTION, ALIGN_CENTRE, ALIGN_LEFT, ALIGN_RIGHT, ALIGNMENTS, BAND_MENU, BAR_MARKS,
    BOLD, CLEAR_FORMATTING, CODE, COMMENT, COMMENT_SELECTION, CONTEXT_MENU, COPY, COPY_FORMAT, CUT,
    DELETE_FOOTNOTE, DELETE_STYLE, DROP_CAP, EDIT_STYLE, EXPORT_HTML, EXPORT_HTML_REVIEWED,
    EXPORT_MARKDOWN, EXPORT_MENU, EXPORT_ODT, EXPORT_ODT_REVIEWED, EXPORT_PDF, EXPORT_WORD,
    EXPORT_WORD_REVIEWED, FIND, FIT_WINDOW, FOOTNOTE, FOOTNOTE_CALL, FORMAT_BAR, FORMATTING_MARKS,
    FORMATTING_MARKS_CHORD, HEADINGS, IMPORT, IMPORT_HTML, IMPORT_MARKDOWN, IMPORT_ODT,
    IMPORT_WORD, INSERT_FOOTER, INSERT_HEADER, INSERT_PAGE_NUMBER, INSERT_PICTURE,
    INSERT_REFERENCE, INSERT_SEPARATOR, INSERT_SIGN, INSERT_TABLE, INSERT_TEXT, ITALIC, JUSTIFY,
    LINK, MENU_CLIPBOARD, MENU_GROUP_ENDS, NEW_STYLE, NOTE_MENU, PAGE_SETUP, PALETTE, PANEL_MARKS,
    PASTE, PASTE_FORMAT, PASTE_PLAIN, READS, REDO, REJECT_SUGGESTION, RENAME_STYLE, REPLACE,
    SAVE_FILE, SHOW_FORMAT_SOURCE, SHOW_REVIEW, STRIKETHROUGH, STYLE_COMMANDS, SUBSCRIPT,
    SUGGEST_CHANGES, SUGGEST_CHANGES_CHORD, SUPERSCRIPT, UNDERLINE, UNDO, UPDATE_STYLE,
    ZOOM_TO_SELECTION, band_side, format_step, formats_selection, mark_key, paragraph_align,
};
pub use keys::bind_keys;
pub use notes::{REFERENCE_ITEM, SIGN_ITEM};
pub use pdf::{PDF_LANGUAGES, PdfLanguage, pdf_options};
pub use spelling::{
    SPELL_ADD, SPELL_IGNORE_ALL, SPELL_NONE, SPELL_PICKS, SPELL_WAITING, SPELLING_COMMANDS,
    SpellingPick, SpellingRow, SuggestionRow, spelling_rows,
};
pub use table::{COMMANDS, FILE_MENU, UNTAGGED};
pub use titles::{LINK_CHORD, SEPARATOR_ITEM, TABLE_ITEM};

/// The defect checks of the command table.
#[cfg(test)]
mod tests;
