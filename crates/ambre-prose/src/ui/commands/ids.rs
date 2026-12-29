//! The command ids and the categories of the table, the menus that list
//! them, and the mark each format control sets (`ambre-spec-commands.md`).

use super::cases::{CAPITAL_PER_WORD, LOWER_CASE, SENTENCE_CASE, UPPER_CASE, case_step};
use crate::logic::document::mark::MarkRoot;
use crate::message::FormatStep;
use ambre_commands::{KeyBinding, KeyChar};
use ambre_core::{Categories, Commands, StaticKey};

/// Taking the document out as a file.
pub(super) const FILE: StaticKey<Categories> = ambre_commands::shared::FILE;
/// Inline formatting: the format bar and its chords.
pub(super) const FORMAT: StaticKey<Categories> = StaticKey::<Categories>::new("format");
/// Moving text through the system clipboard.
pub(super) const CLIPBOARD: StaticKey<Categories> = StaticKey::<Categories>::new("clipboard");
/// Commands that belong to the application shell rather than the document.
pub(super) const GENERAL: StaticKey<Categories> = StaticKey::<Categories>::new("general");
/// Stepping through the local history.
pub(super) const HISTORY: StaticKey<Categories> = StaticKey::<Categories>::new("history");
/// Adding a new object to the page, such as a picture.
pub(super) const INSERT: StaticKey<Categories> = ambre_commands::shared::INSERT;
/// Paragraph formatting: the alignment of the paragraphs of the selection.
pub(super) const PARAGRAPH: StaticKey<Categories> = StaticKey::<Categories>::new("paragraph");
/// Ruling on the suggestions of a review.
pub(super) const REVIEW: StaticKey<Categories> = StaticKey::<Categories>::new("review");

/// Accept the suggestion at the caret (`PROSE-UI-273`).
pub const ACCEPT_SUGGESTION: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.review.accept");
/// Reject the suggestion at the caret (`PROSE-UI-273`).
pub const REJECT_SUGGESTION: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.review.reject");
/// Show the review in the context panel (`PROSE-UI-663`).
pub const SHOW_REVIEW: StaticKey<Commands> = StaticKey::<Commands>::new("prose.review.show");
/// Turn suggestion mode on when it is off, and off when it is on
/// (`PROSE-UI-274`).
pub const SUGGEST_CHANGES: StaticKey<Commands> = StaticKey::<Commands>::new("prose.review.suggest");
/// The chord of suggestion mode, `Ctrl+Alt+Shift+Z` (`PROSE-UI-332`).
pub const SUGGEST_CHANGES_CHORD: KeyBinding = KeyBinding::new(
    ambre_commands::ModifierKeys::PRIMARY_ALT.with(ambre_commands::ModifierKeys::SHIFT),
    ambre_commands::Key::Char(KeyChar::Z),
);

/// Finding a text in the document, and replacing it.
pub(super) const FIND_REPLACE: StaticKey<Categories> = StaticKey::<Categories>::new("find");
/// Open the find panel on its query field (`FIND-020`).
pub const FIND: StaticKey<Commands> = StaticKey::<Commands>::new("prose.find.open");
/// Open the find panel with its replacement field (`FIND-020`).
pub const REPLACE: StaticKey<Commands> = StaticKey::<Commands>::new("prose.find.replace");

/// Undo this peer's last change (`UNDO-001`).
pub const UNDO: StaticKey<Commands> = StaticKey::<Commands>::new("prose.history.undo");
/// Redo the last change undone.
pub const REDO: StaticKey<Commands> = StaticKey::<Commands>::new("prose.history.redo");

/// Zoom so a page fills the width of the canvas: a row of the zoom menu,
/// view state alone (`PROSE-UI-298`). It declares no chord: `Shift 1` types
/// `!` on a page.
pub const FIT_WINDOW: StaticKey<Commands> = StaticKey::<Commands>::new("prose.view.fit_window");

/// Zoom so the selected lines fill the canvas: a row of the zoom menu while
/// text is selected, view state alone (`CHROME-278`). It declares no chord:
/// `Shift 2` types a character on a page (`CHROME-279`).
pub const ZOOM_TO_SELECTION: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.view.zoom_to_selection");

/// Show or hide the formatting marks over the text: view state alone, a
/// setting of the account (`PROSE-UI-440`, `PROSE-UI-442`). Its home is the
/// status bar.
pub const FORMATTING_MARKS: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.view.formatting_marks");
/// The chord of the formatting marks, `Ctrl+Shift+8`, as in Word
/// (`PROSE-UI-440`). The digit is read from the key, so a layout that types
/// another character under it keeps the chord.
pub const FORMATTING_MARKS_CHORD: KeyBinding = KeyBinding::primary_shift(KeyChar::new('8'));

/// Open the headings list with the keyboard focus in it (`PROSE-UI-561`).
/// Its home is the status bar. It declares no chord: `Ctrl+Alt+H` types a
/// character on some keyboards and hides the other applications on a Mac.
pub const HEADINGS: StaticKey<Commands> = StaticKey::<Commands>::new("prose.view.headings");

/// Showing the document to this user alone: the zoom, the page breaks.
pub(super) const VIEW: StaticKey<Categories> = StaticKey::<Categories>::new("view");

/// Open the command palette: a UI-only intent the shell intercepts
/// (`CHROME-008`).
pub const PALETTE: StaticKey<Commands> = StaticKey::<Commands>::new("prose.palette.open");

/// Save the document to a native `.ambre` file (`PROSE-IO-028`).
pub const SAVE_FILE: StaticKey<Commands> = StaticKey::<Commands>::new("prose.file.save");
/// Open the Ambre menu on its Export submenu, from the palette (`CHROME-629`).
pub const EXPORT_MENU: StaticKey<Commands> = StaticKey::<Commands>::new("prose.file.export_menu");
/// Show the page and the default styles in the context panel, with the caret
/// where it is (`PROSE-UI-322` to `PROSE-UI-326`).
pub const PAGE_SETUP: StaticKey<Commands> = StaticKey::<Commands>::new("prose.file.page_setup");

/// Bring a file in after the last block, through one picker that takes every
/// format Prose reads. The bytes name their format (`CHROME-298`,
/// `CHROME-299`).
pub const IMPORT: StaticKey<Commands> = StaticKey::<Commands>::new("prose.file.import");

/// Bring a Markdown file in after the last block (`PROSE-IO-027`).
pub const IMPORT_MARKDOWN: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.file.import_markdown");

/// Take the document out as GFM Markdown.
pub const EXPORT_MARKDOWN: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.file.export_markdown");

/// Bring a Word file in after the last block, through the Office module
/// (`PROSE-IO-060`).
pub const IMPORT_WORD: StaticKey<Commands> = StaticKey::<Commands>::new("prose.file.import_word");

/// Take the document out as a Word package, through the Office module, with
/// no comment and no suggestion (`PROSE-IO-014`, `PROSE-IO-081`).
pub const EXPORT_WORD: StaticKey<Commands> = StaticKey::<Commands>::new("prose.file.export_word");

/// Take the document out as a Word package with its comments and its
/// suggestions: publishing the review is an act of its own (`PROSE-IO-081`).
pub const EXPORT_WORD_REVIEWED: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.file.export_word_reviewed");

/// Bring an OpenDocument text in after the last block, through the Office
/// module, as the same text from Word would land (`PROSE-IO-088`).
pub const IMPORT_ODT: StaticKey<Commands> = StaticKey::<Commands>::new("prose.file.import_odt");

/// Take the document out as an OpenDocument text, with no comment and no
/// suggestion (`PROSE-IO-089`, `PROSE-IO-081`).
pub const EXPORT_ODT: StaticKey<Commands> = StaticKey::<Commands>::new("prose.file.export_odt");

/// Take the document out as an OpenDocument text with its comments and its
/// suggestions (`PROSE-IO-081`).
pub const EXPORT_ODT_REVIEWED: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.file.export_odt_reviewed");

/// Bring an HTML document in after the last block, through the walk a rich
/// paste runs (`PROSE-IO-025`).
pub const IMPORT_HTML: StaticKey<Commands> = StaticKey::<Commands>::new("prose.file.import_html");

/// Take the document out as a standalone HTML document, with no comment and
/// no suggestion (`PROSE-IO-022`).
pub const EXPORT_HTML: StaticKey<Commands> = StaticKey::<Commands>::new("prose.file.export_html");

/// Take the document out as an HTML document with its comments and its
/// suggestions (`PROSE-IO-022`).
pub const EXPORT_HTML_REVIEWED: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.file.export_html_reviewed");

/// Put a picture from a file after the block the caret sits in
/// (`PROSE-FEAT-316`).
pub const INSERT_PICTURE: StaticKey<Commands> = StaticKey::<Commands>::new("prose.insert.picture");

/// Put a paragraph of text after the block the caret sits in (`CHROME-254`).
pub const INSERT_TEXT: StaticKey<Commands> = StaticKey::<Commands>::new("prose.insert.text");
/// Put a table after the block the caret sits in (`CHROME-254`).
pub const INSERT_TABLE: StaticKey<Commands> = StaticKey::<Commands>::new("prose.insert.table");
/// Put a separator after the block the caret sits in (`CHROME-254`).
pub const INSERT_SEPARATOR: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.insert.separator");
/// Put the caret in the header of the page in view, and show the header when
/// it is hidden (`PROSE-UI-602`).
pub const INSERT_HEADER: StaticKey<Commands> = StaticKey::<Commands>::new("prose.insert.header");
/// The same in the footer (`PROSE-UI-602`).
pub const INSERT_FOOTER: StaticKey<Commands> = StaticKey::<Commands>::new("prose.insert.footer");
/// Put the page number in the footer, and the caret after it
/// (`PROSE-FEAT-498`, `PROSE-UI-613`).
pub const INSERT_PAGE_NUMBER: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.insert.page_number");

/// Add a footnote at the caret, and put the caret in it (`PROSE-UI-621`).
pub const FOOTNOTE: StaticKey<Commands> = StaticKey::<Commands>::new("prose.insert.footnote");
/// Go from a note back to the place of its number (`PROSE-UI-631`).
pub const FOOTNOTE_CALL: StaticKey<Commands> = StaticKey::<Commands>::new("prose.footnote.call");
/// Remove the note that holds the caret, and its number (`PROSE-UI-631`).
pub const DELETE_FOOTNOTE: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.footnote.delete");
/// Put a reference to a heading, a picture or a note at the caret, from its
/// picker (`PROSE-UI-583`).
pub const INSERT_REFERENCE: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.insert.reference");
/// Put a special character at the caret, from its picker (`PROSE-UI-708`).
pub const INSERT_SIGN: StaticKey<Commands> = StaticKey::<Commands>::new("prose.insert.sign");
/// The rows the page menu adds in a note.
pub const NOTE_MENU: [StaticKey<Commands>; 2] = [FOOTNOTE_CALL, DELETE_FOOTNOTE];

/// The members of the Header and footer menu of the creation bar, in its
/// order.
pub const BAND_MENU: [StaticKey<Commands>; 3] = [INSERT_HEADER, INSERT_FOOTER, INSERT_PAGE_NUMBER];

/// The side a command puts the caret in, or `None` for any other id.
#[must_use]
pub fn band_side(id: StaticKey<Commands>) -> Option<crate::ui::band::BandSide> {
    match id {
        INSERT_HEADER => Some(crate::ui::band::BandSide::Header),
        INSERT_FOOTER => Some(crate::ui::band::BandSide::Footer),
        _ => None,
    }
}

/// Take the document out as a PDF of the pages the screen shows
/// (`PROSE-IO-033`).
pub const EXPORT_PDF: StaticKey<Commands> = StaticKey::<Commands>::new("prose.file.export_pdf");

/// The clipboard intents carry the shared identities: a cut is one command in
/// every application (`UI-THREAD-011`).
pub const CUT: StaticKey<Commands> = ambre_commands::shared::CUT;
pub const COPY: StaticKey<Commands> = ambre_commands::shared::COPY;
pub const PASTE: StaticKey<Commands> = ambre_commands::shared::PASTE;
/// Paste the text alone, every richer format dropped (`PROSE-UI-227`).
pub const PASTE_PLAIN: StaticKey<Commands> = ambre_commands::shared::PASTE_PLAIN;

/// The clipboard entries of the page's context menu, which it lists first
/// (`CHROME-179`). The paste of plain text keeps its chord and the palette,
/// as the mockup lists the three clipboard rows alone (`CHROME-214`).
pub const MENU_CLIPBOARD: [StaticKey<Commands>; 3] = [CUT, COPY, PASTE];

/// The entries of the page's context menu, in the order it shows them: the
/// clipboard, then the formatting the context panel also holds
/// (`CHROME-182`, `CHROME-209`).
pub const CONTEXT_MENU: [StaticKey<Commands>; 12] = [
    CUT,
    COPY,
    PASTE,
    BOLD,
    ITALIC,
    LINK,
    COMMENT_SELECTION,
    CLEAR_FORMATTING,
    SENTENCE_CASE,
    LOWER_CASE,
    UPPER_CASE,
    CAPITAL_PER_WORD,
];

/// The entries of the page's context menu after which a separator falls
/// (`CHROME-214`). The mockup groups the clipboard, then the marks and the
/// link, then the comment and clearing the formatting. The four cases end it
/// (`PROSE-UI-727`).
pub const MENU_GROUP_ENDS: [StaticKey<Commands>; 3] = [PASTE, LINK, CLEAR_FORMATTING];

/// The five controls of the format bar. A control and its chord invoke the
/// same id, and the id resolves to one mark key (`PROSE-UI-056`).
pub const BOLD: StaticKey<Commands> = StaticKey::<Commands>::new("prose.format.bold");
pub const ITALIC: StaticKey<Commands> = StaticKey::<Commands>::new("prose.format.italic");
pub const UNDERLINE: StaticKey<Commands> = StaticKey::<Commands>::new("prose.format.underline");
pub const STRIKETHROUGH: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.format.strikethrough");
pub const CODE: StaticKey<Commands> = StaticKey::<Commands>::new("prose.format.code");

/// Superscript and subscript, two marks of the context panel
/// (`PROSE-UI-191`).
pub const SUPERSCRIPT: StaticKey<Commands> = StaticKey::<Commands>::new("prose.format.superscript");
pub const SUBSCRIPT: StaticKey<Commands> = StaticKey::<Commands>::new("prose.format.subscript");
/// Remove every formatting mark of the selection (`PROSE-UI-191`,
/// `PROSE-UI-254`).
pub const CLEAR_FORMATTING: StaticKey<Commands> = StaticKey::<Commands>::new("prose.format.clear");
/// Take the format of the selection, for the next one made with the pointer.
/// A second press keeps the mode (`PROSE-UI-533`, `PROSE-UI-534`).
pub const COPY_FORMAT: StaticKey<Commands> = StaticKey::<Commands>::new("prose.format.copy");
/// Lay the format taken last over the selection (`PROSE-UI-537`).
pub const PASTE_FORMAT: StaticKey<Commands> = StaticKey::<Commands>::new("prose.format.paste");
/// Link the selection to an address, or take its link off
/// (`PROSE-UI-188`). The press opens the address field of the bar.
pub const LINK: StaticKey<Commands> = StaticKey::<Commands>::new("prose.format.link");
/// Open a discussion thread over the selection. A thread is a new object,
/// so the creation bar homes it (`CHROME-180`). The press opens the comment
/// field under the format bar, which shows over a selection alone.
pub const COMMENT: StaticKey<Commands> = StaticKey::<Commands>::new("prose.comment.add");
/// Open a discussion thread over the selection, from the context bar, the
/// actions of the context panel and the context menu (`CHROME-214`,
/// `PROSE-UI-290`). The mockup files the thread twice, and so does the
/// table. [`COMMENT`] is a creation of the creation bar. This one is an
/// action on the selection homed in the panel, so the bar may show it
/// (`CHROME-150`). Both open one comment field.
pub const COMMENT_SELECTION: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.comment.selection");

/// The four paragraph alignments, the Google Docs family of chords
/// (`CHROME-455`). Each aligns every paragraph the selection touches, or the
/// paragraph of the caret.
pub const ALIGN_LEFT: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.paragraph.align_left");
pub const ALIGN_CENTRE: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.paragraph.align_centre");
pub const ALIGN_RIGHT: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.paragraph.align_right");
pub const JUSTIFY: StaticKey<Commands> = StaticKey::<Commands>::new("prose.paragraph.justify");

/// Each alignment command, in the order of the mockup, with the alignment it
/// writes.
pub const ALIGNMENTS: [(StaticKey<Commands>, crate::message::Align); 4] = [
    (ALIGN_LEFT, crate::message::Align::Left),
    (ALIGN_CENTRE, crate::message::Align::Center),
    (ALIGN_RIGHT, crate::message::Align::Right),
    (JUSTIFY, crate::message::Align::Justify),
];

/// The alignment an alignment command writes, or `None` for any other id.
#[must_use]
pub fn paragraph_align(id: StaticKey<Commands>) -> Option<crate::message::Align> {
    ALIGNMENTS
        .iter()
        .find(|(command, _)| *command == id)
        .map(|(_, align)| *align)
}

/// Give every paragraph of the selection a dropped letter of three lines,
/// or take it off when the first of them has one (`PROSE-UI-451`).
pub const DROP_CAP: StaticKey<Commands> = StaticKey::<Commands>::new("prose.paragraph.drop_cap");

/// The three marks the floating bar shows, in the mockup's order. The bar
/// adds the link and the paragraph style list after them.
pub const BAR_MARKS: [(StaticKey<Commands>, MarkRoot); 3] = [
    (BOLD, MarkRoot::Bold),
    (ITALIC, MarkRoot::Italic),
    (UNDERLINE, MarkRoot::Underline),
];

/// Each control of the format bar, in the order the bar shows them, with the
/// mark key it applies or removes.
pub const FORMAT_BAR: [(StaticKey<Commands>, MarkRoot); 5] = [
    (BOLD, MarkRoot::Bold),
    (ITALIC, MarkRoot::Italic),
    (UNDERLINE, MarkRoot::Underline),
    (STRIKETHROUGH, MarkRoot::Strike),
    (CODE, MarkRoot::Code),
];

/// Make a style of the selection (`PROSE-STYLE-043`). The press opens the
/// name field of the Style section of the context panel.
pub const NEW_STYLE: StaticKey<Commands> = StaticKey::<Commands>::new("prose.style.new");
/// Give the style of the first block of the selection what that block sets
/// over it (`PROSE-STYLE-057`).
pub const UPDATE_STYLE: StaticKey<Commands> = StaticKey::<Commands>::new("prose.style.update");
/// Open the name of the style at the caret in a field (`PROSE-STYLE-061`).
pub const RENAME_STYLE: StaticKey<Commands> = StaticKey::<Commands>::new("prose.style.rename");
/// Open the edit view of the style at the caret (`PROSE-STYLE-015`).
pub const EDIT_STYLE: StaticKey<Commands> = StaticKey::<Commands>::new("prose.style.edit");
/// Open the Format source section of the panel (`PROSE-STYLE-023`).
pub const SHOW_FORMAT_SOURCE: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.style.source");
/// Delete the style at the caret (`PROSE-STYLE-065`).
pub const DELETE_STYLE: StaticKey<Commands> = StaticKey::<Commands>::new("prose.style.delete");

/// The style commands, each homed in the context panel and reached from the
/// palette (`PROSE-STYLE-023`). The panel resolves each against its state.
pub const STYLE_COMMANDS: [StaticKey<Commands>; 6] = [
    NEW_STYLE,
    UPDATE_STYLE,
    EDIT_STYLE,
    RENAME_STYLE,
    DELETE_STYLE,
    SHOW_FORMAT_SOURCE,
];

/// The two marks the context panel adds to the five of the bar.
pub const PANEL_MARKS: [(StaticKey<Commands>, MarkRoot); 2] = [
    (SUPERSCRIPT, MarkRoot::Superscript),
    (SUBSCRIPT, MarkRoot::Subscript),
];

/// The mark key a formatting command applies, or `None` for any other id.
#[must_use]
pub fn mark_key(id: StaticKey<Commands>) -> Option<MarkRoot> {
    FORMAT_BAR
        .iter()
        .chain(PANEL_MARKS.iter())
        .find(|(bar, _)| *bar == id)
        .map(|(_, key)| *key)
}

/// The step of the format copy a command takes, or `None` for any other id.
#[must_use]
pub fn format_step(id: StaticKey<Commands>) -> Option<FormatStep> {
    match id {
        COPY_FORMAT => Some(FormatStep::Take),
        PASTE_FORMAT => Some(FormatStep::Lay),
        _ => None,
    }
}

/// Whether `id` formats the selection: a mark, clearing every mark, the
/// format copied, or an alignment of its paragraphs. The view drains such an
/// id from the one signal a control, a chord and a menu entry each set
/// (`PROSE-UI-056`, `CHROME-214`, `CHROME-455`).
#[must_use]
pub fn formats_selection(id: StaticKey<Commands>) -> bool {
    id == CLEAR_FORMATTING
        || format_step(id).is_some()
        || id == DROP_CAP
        || case_step(id).is_some()
        || mark_key(id).is_some()
        || paragraph_align(id).is_some()
        || super::headings::heading_level(id).is_some()
        || super::blocks::move_step(id).is_some()
        || id == super::blocks::DELETE_BLOCK
}

/// The commands that change no document: the page of a reader keeps these
/// alone (`CHROME-696`, `CHROME-701`).
pub const READS: &[StaticKey<Commands>] = &[
    SHOW_REVIEW,
    COPY,
    FOOTNOTE_CALL,
    FIND,
    EXPORT_MENU,
    SAVE_FILE,
    EXPORT_MARKDOWN,
    EXPORT_WORD,
    EXPORT_WORD_REVIEWED,
    EXPORT_ODT,
    EXPORT_ODT_REVIEWED,
    EXPORT_HTML,
    EXPORT_HTML_REVIEWED,
    EXPORT_PDF,
    FIT_WINDOW,
    ZOOM_TO_SELECTION,
    FORMATTING_MARKS,
    HEADINGS,
    PALETTE,
];
