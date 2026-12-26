//! The title of each command, in every locale the shell shows
//! (`ambre-spec-commands.md`).

use ambre_commands::{KeyBinding, KeyChar};

pub(super) const SUPERSCRIPT_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Superscript");

pub(super) const SUBSCRIPT_TITLE: ambre_commands::TitleWords = ambre_commands::words!("Subscript");

pub(super) const CLEAR_FORMATTING_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Clear formatting");

pub(super) const COPY_FORMAT_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Copy formatting");

pub(super) const PASTE_FORMAT_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Paste formatting");

pub(super) const ALIGN_LEFT_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Align left");

pub(super) const ALIGN_CENTRE_TITLE: ambre_commands::TitleWords = ambre_commands::words!("Centre");

pub(super) const ALIGN_RIGHT_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Align right");

pub(super) const DROP_CAP_TITLE: ambre_commands::TitleWords = ambre_commands::words!("Drop cap");
pub(super) const JUSTIFY_TITLE: ambre_commands::TitleWords = ambre_commands::words!("Justify");

pub(super) const LINK_TITLE: ambre_commands::TitleWords = ambre_commands::words!("Link");

pub(super) const COMMENT_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Add a comment");

pub(super) const COMMENT_SELECTION_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!(ctxt = "verb", "Comment");

pub(super) const BOLD_TITLE: ambre_commands::TitleWords = ambre_commands::words!("Bold");

pub(super) const ITALIC_TITLE: ambre_commands::TitleWords = ambre_commands::words!("Italic");

pub(super) const UNDERLINE_TITLE: ambre_commands::TitleWords = ambre_commands::words!("Underline");

pub(super) const STRIKETHROUGH_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Strikethrough");

pub(super) const CODE_TITLE: ambre_commands::TitleWords = ambre_commands::words!("Inline code");

pub(super) const CUT_TITLE: ambre_commands::TitleWords = ambre_commands::words!("Cut");

pub(super) const COPY_TITLE: ambre_commands::TitleWords = ambre_commands::words!("Copy");

pub(super) const PASTE_TITLE: ambre_commands::TitleWords = ambre_commands::words!("Paste");

pub(super) const PASTE_PLAIN_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Paste as plain text");

pub(super) const ACCEPT_SUGGESTION_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Accept the suggestion");

pub(super) const REJECT_SUGGESTION_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Reject the suggestion");

pub(super) const SHOW_REVIEW_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Show the review");

pub(super) const SUGGEST_CHANGES_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Suggest changes");

pub(super) const FIND_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Find and replace...");

pub(super) const REPLACE_TITLE: ambre_commands::TitleWords = ambre_commands::words!("Replace");

pub(super) const UNDO_TITLE: ambre_commands::TitleWords = ambre_commands::words!("Undo");

pub(super) const REDO_TITLE: ambre_commands::TitleWords = ambre_commands::words!("Redo");

pub(super) const FIT_WINDOW_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Fit to window");

pub(super) const FORMATTING_MARKS_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Formatting marks");

pub(super) const HEADINGS_TITLE: ambre_commands::TitleWords = ambre_commands::words!("Headings");

pub(super) const ZOOM_TO_SELECTION_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Zoom to selection");

pub(super) const PALETTE_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Command palette");

pub(super) const IMPORT_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Import a file...");

pub(super) const IMPORT_MARKDOWN_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Import a Markdown file");

pub(super) const EXPORT_MARKDOWN_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Export to Markdown (.md)");

pub(super) const IMPORT_WORD_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Import a Word file");

pub(super) const EXPORT_WORD_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Export to Word (.docx)");

pub(super) const EXPORT_WORD_REVIEWED_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Export to Word with comments and suggestions (.docx)");

pub(super) const IMPORT_ODT_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Import an OpenDocument text");

pub(super) const EXPORT_ODT_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Export to OpenDocument (.odt)");

pub(super) const EXPORT_ODT_REVIEWED_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Export to OpenDocument with comments and suggestions (.odt)");

pub(super) const INSERT_PICTURE_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Insert a picture");

/// The text mode of the creation bar, the default mode, in which the keyboard
/// writes into the page (`PROSE-UI-393`).
pub(super) const INSERT_TEXT_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Write text");

pub(super) const INSERT_TABLE_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Insert a table");

pub(super) const INSERT_SEPARATOR_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Insert a separator");

pub(super) const INSERT_HEADER_TITLE: ambre_commands::TitleWords = ambre_commands::words!("Header");

pub(super) const INSERT_FOOTER_TITLE: ambre_commands::TitleWords = ambre_commands::words!("Footer");

pub(super) const INSERT_PAGE_NUMBER_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Page number");

pub(super) const FOOTNOTE_TITLE: ambre_commands::TitleWords = ambre_commands::words!("Footnote");

pub(super) const FOOTNOTE_CALL_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Go to its number");

pub(super) const DELETE_FOOTNOTE_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Delete footnote");

/// The label of the Table item of the slash menu. It is the slash word of
/// Insert a table too, so the chip reads the word that picks the item
/// (`CHROME-573`).
pub const TABLE_ITEM: ambre_commands::TitleWords = ambre_commands::words!("Table");

/// The label of the Separator item of the slash menu. It is the slash word
/// of Insert a separator too (`CHROME-573`).
pub const SEPARATOR_ITEM: ambre_commands::TitleWords = ambre_commands::words!("Separator");

/// Link answers `Ctrl+K`, then `K`, as the mockup writes it. `Ctrl+K` alone
/// opens the palette, which is what shows while the second step waits
/// (`CHROME-575`).
pub const LINK_CHORD: ambre_commands::TwoStepChord = ambre_commands::TwoStepChord {
    first: KeyBinding::primary(KeyChar::K),
    then: KeyBinding::new(
        ambre_commands::ModifierKeys::NONE,
        ambre_commands::Key::Char(KeyChar::K),
    ),
};

pub(super) const IMPORT_HTML_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Import an HTML document");

pub(super) const EXPORT_HTML_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Export to HTML (.html)");

pub(super) const EXPORT_HTML_REVIEWED_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Export to HTML with comments and suggestions (.html)");

pub(super) const EXPORT_PDF_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Export to PDF (.pdf)");

// The file is not sealed, and the label says so (`DOCFILE-009`).
pub(super) const SAVE_FILE_TITLE: ambre_commands::TitleWords =
    ambre_commands::words!("Save to a file (.ambre, not encrypted)");
