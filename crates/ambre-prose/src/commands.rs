//! Prose's command registry: one `Command` per affordance the shell offers
//! (`ambre-spec-commands.md`, `UI-THREAD-019`).
//!
//! Only the commands the shell routes live here. The text chords (typing,
//! moving the caret) are decoded by the view from the input pipe, and no
//! table names them. Undo and redo are described here for their menu rows,
//! and the view decodes their chords too: the shell binds none of them.

use ambre_commands::{Command, ExportGlyph, Home, KeyBinding, KeyChar, Keymap};
use ambre_core::{Categories, Commands, Icons, StaticKey};

use crate::mark::MarkRoot;

/// Taking the document out as a file.
const FILE: StaticKey<Categories> = ambre_commands::shared::FILE;
/// Inline formatting: the format bar and its chords.
const FORMAT: StaticKey<Categories> = StaticKey::<Categories>::new("format");
/// Moving text through the system clipboard.
const CLIPBOARD: StaticKey<Categories> = StaticKey::<Categories>::new("clipboard");
/// Commands that belong to the application shell rather than the document.
const GENERAL: StaticKey<Categories> = StaticKey::<Categories>::new("general");
/// Stepping through the local history.
const HISTORY: StaticKey<Categories> = StaticKey::<Categories>::new("history");
/// Adding a new object to the page, such as a picture.
const INSERT: StaticKey<Categories> = ambre_commands::shared::INSERT;
/// Paragraph formatting: the alignment of the paragraphs of the selection.
const PARAGRAPH: StaticKey<Categories> = StaticKey::<Categories>::new("paragraph");
/// Ruling on the suggestions of a review.
const REVIEW: StaticKey<Categories> = StaticKey::<Categories>::new("review");

/// Accept the suggestion at the caret (`PROSE-UI-273`).
pub const ACCEPT_SUGGESTION: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.review.accept");
/// Reject the suggestion at the caret (`PROSE-UI-273`).
pub const REJECT_SUGGESTION: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.review.reject");
/// Turn suggestion mode on when it is off, and off when it is on
/// (`PROSE-UI-274`).
pub const SUGGEST_CHANGES: StaticKey<Commands> = StaticKey::<Commands>::new("prose.review.suggest");
/// The chord of suggestion mode, `Ctrl+Alt+Shift+Z` (`PROSE-UI-332`).
pub const SUGGEST_CHANGES_CHORD: KeyBinding = KeyBinding::new(
    ambre_commands::ModifierKeys::PRIMARY_ALT.with(ambre_commands::ModifierKeys::SHIFT),
    ambre_commands::Key::Char(KeyChar::Z),
);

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

/// Showing the document to this user alone: the zoom, the page breaks.
const VIEW: StaticKey<Categories> = StaticKey::<Categories>::new("view");

/// Open the command palette: a UI-only intent the shell intercepts
/// (`CHROME-008`).
pub const PALETTE: StaticKey<Commands> = StaticKey::<Commands>::new("prose.palette.open");

/// Save the document to a native `.ambre` file (`PROSE-IO-028`).
pub const SAVE_FILE: StaticKey<Commands> = StaticKey::<Commands>::new("prose.file.save");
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
pub const CONTEXT_MENU: [StaticKey<Commands>; 8] = [
    CUT,
    COPY,
    PASTE,
    BOLD,
    ITALIC,
    LINK,
    COMMENT_SELECTION,
    CLEAR_FORMATTING,
];

/// The entries of the page's context menu after which a separator falls
/// (`CHROME-214`). The mockup groups the clipboard, then the marks and the
/// link, then the comment and clearing the formatting.
pub const MENU_GROUP_ENDS: [StaticKey<Commands>; 2] = [PASTE, LINK];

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

/// Whether `id` formats the selection: a mark, clearing every mark, or an
/// alignment of its paragraphs. The view drains such an id from the one
/// signal a control, a chord and a menu entry each set (`PROSE-UI-056`,
/// `CHROME-214`, `CHROME-455`).
#[must_use]
pub fn formats_selection(id: StaticKey<Commands>) -> bool {
    id == CLEAR_FORMATTING || mark_key(id).is_some() || paragraph_align(id).is_some()
}

const SUPERSCRIPT_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Superscript",
    fr: "Exposant",
};

const SUBSCRIPT_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Subscript",
    fr: "Indice",
};

const CLEAR_FORMATTING_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Clear formatting",
    fr: "Effacer la mise en forme",
};

const ALIGN_LEFT_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Align left",
    fr: "Aligner \u{e0} gauche",
};

const ALIGN_CENTRE_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Centre",
    fr: "Centrer",
};

const ALIGN_RIGHT_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Align right",
    fr: "Aligner \u{e0} droite",
};

const JUSTIFY_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Justify",
    fr: "Justifier",
};

const LINK_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Link",
    fr: "Lien",
};

const COMMENT_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Add a comment",
    fr: "Ajouter un commentaire",
};

const COMMENT_SELECTION_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Comment",
    fr: "Commenter",
};

const BOLD_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Bold",
    fr: "Gras",
};

const ITALIC_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Italic",
    fr: "Italique",
};

const UNDERLINE_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Underline",
    fr: "Soulign\u{e9}",
};

const STRIKETHROUGH_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Strikethrough",
    fr: "Barr\u{e9}",
};

const CODE_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Inline code",
    fr: "Code en ligne",
};

const CUT_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Cut",
    fr: "Couper",
};

const COPY_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Copy",
    fr: "Copier",
};

const PASTE_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Paste",
    fr: "Coller",
};

const PASTE_PLAIN_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Paste as plain text",
    fr: "Coller en texte brut",
};

const ACCEPT_SUGGESTION_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Accept the suggestion",
    fr: "Accepter la suggestion",
};

const REJECT_SUGGESTION_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Reject the suggestion",
    fr: "Rejeter la suggestion",
};

const SUGGEST_CHANGES_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Suggest changes",
    fr: "Sugg\u{e9}rer des modifications",
};

const UNDO_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Undo",
    fr: "Annuler",
};

const REDO_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Redo",
    fr: "R\u{e9}tablir",
};

const FIT_WINDOW_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Fit to window",
    fr: "Ajuster \u{e0} la fen\u{ea}tre",
};

const ZOOM_TO_SELECTION_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Zoom to selection",
    fr: "Zoomer sur la s\u{e9}lection",
};

const PALETTE_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Command palette",
    fr: "Palette de commandes",
};

const IMPORT_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Import a file...",
    fr: "Importer un fichier...",
};

const IMPORT_MARKDOWN_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Import a Markdown file",
    fr: "Importer un fichier Markdown",
};

const EXPORT_MARKDOWN_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Export to Markdown (.md)",
    fr: "Exporter en Markdown (.md)",
};

const IMPORT_WORD_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Import a Word file",
    fr: "Importer un fichier Word",
};

const EXPORT_WORD_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Export to Word (.docx)",
    fr: "Exporter en Word (.docx)",
};

const EXPORT_WORD_REVIEWED_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Export to Word with comments and suggestions (.docx)",
    fr: "Exporter en Word avec commentaires et suggestions (.docx)",
};

const IMPORT_ODT_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Import an OpenDocument text",
    fr: "Importer un texte OpenDocument",
};

const EXPORT_ODT_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Export to OpenDocument (.odt)",
    fr: "Exporter en OpenDocument (.odt)",
};

const EXPORT_ODT_REVIEWED_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Export to OpenDocument with comments and suggestions (.odt)",
    fr: "Exporter en OpenDocument avec commentaires et suggestions (.odt)",
};

const INSERT_PICTURE_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Insert a picture",
    fr: "Ins\u{e9}rer une image",
};

const INSERT_TEXT_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Insert text",
    fr: "Ins\u{e9}rer du texte",
};

const INSERT_TABLE_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Insert a table",
    fr: "Ins\u{e9}rer un tableau",
};

const INSERT_SEPARATOR_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Insert a separator",
    fr: "Ins\u{e9}rer un s\u{e9}parateur",
};

/// The label of the Table item of the slash menu. It is the slash word of
/// Insert a table too, so the chip reads the word that picks the item
/// (`CHROME-573`).
pub const TABLE_ITEM: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Table",
    fr: "Tableau",
};

/// The label of the Separator item of the slash menu. It is the slash word
/// of Insert a separator too (`CHROME-573`).
pub const SEPARATOR_ITEM: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Separator",
    fr: "S\u{e9}parateur",
};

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

const IMPORT_HTML_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Import an HTML document",
    fr: "Importer un document HTML",
};

const EXPORT_HTML_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Export to HTML (.html)",
    fr: "Exporter en HTML (.html)",
};

const EXPORT_HTML_REVIEWED_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Export to HTML with comments and suggestions (.html)",
    fr: "Exporter en HTML avec commentaires et suggestions (.html)",
};

const EXPORT_PDF_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Export to PDF (.pdf)",
    fr: "Exporter en PDF (.pdf)",
};

// The file is not sealed, and the label says so (`DOCFILE-009`).
const SAVE_FILE_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Save to a file (.ambre, not encrypted)",
    fr: "Enregistrer dans un fichier (.ambre, non chiffr\u{e9})",
};

/// The file entries of the Ambre menu (`CHROME-298`, `CHROME-300`). The
/// first three rows of Export are the formats of the mockup, then each other
/// format Prose writes. The `.ambre` save and the import of one format stay
/// in the palette (`CHROME-307`).
pub const FILE_MENU: ambre_commands::FileMenu = ambre_commands::FileMenu {
    import: IMPORT,
    exports: &[
        export_row(
            EXPORT_PDF,
            ambre_commands::words!("PDF (.pdf)...", "PDF (.pdf)..."),
            ExportGlyph::Print,
        ),
        export_row(
            EXPORT_WORD,
            ambre_commands::words!("Microsoft Word (.docx)", "Microsoft Word (.docx)"),
            ExportGlyph::Download,
        ),
        export_row(
            EXPORT_MARKDOWN,
            ambre_commands::words!("Markdown (.md)", "Markdown (.md)"),
            ExportGlyph::Download,
        ),
        export_row(
            EXPORT_WORD_REVIEWED,
            ambre_commands::words!(
                "Microsoft Word with comments and suggestions (.docx)",
                "Microsoft Word avec commentaires et suggestions (.docx)"
            ),
            ExportGlyph::Download,
        ),
        export_row(
            EXPORT_ODT,
            ambre_commands::words!("OpenDocument text (.odt)", "Texte OpenDocument (.odt)"),
            ExportGlyph::Download,
        ),
        export_row(
            EXPORT_ODT_REVIEWED,
            ambre_commands::words!(
                "OpenDocument text with comments and suggestions (.odt)",
                "Texte OpenDocument avec commentaires et suggestions (.odt)"
            ),
            ExportGlyph::Download,
        ),
        export_row(
            EXPORT_HTML,
            ambre_commands::words!("Web page (.html)", "Page web (.html)"),
            ExportGlyph::Download,
        ),
        export_row(
            EXPORT_HTML_REVIEWED,
            ambre_commands::words!(
                "Web page with comments and suggestions (.html)",
                "Page web avec commentaires et suggestions (.html)"
            ),
            ExportGlyph::Download,
        ),
    ],
    palette_only: &[
        SAVE_FILE,
        IMPORT_MARKDOWN,
        IMPORT_WORD,
        IMPORT_ODT,
        IMPORT_HTML,
    ],
    view_rows: &[],
    setup_rows: &[PAGE_SETUP],
};

/// One row of the Export submenu, its words in each language.
const fn export_row(
    command: StaticKey<Commands>,
    label: ambre_commands::TitleWords,
    glyph: ExportGlyph,
) -> ambre_commands::ExportRow {
    ambre_commands::ExportRow {
        command,
        label,
        glyph,
    }
}

/// Every command Prose contributes, described once.
pub const COMMANDS: &[Command] = &[
    Command {
        id: BOLD,
        title: BOLD_TITLE,
        icon: Some(StaticKey::<Icons>::new("format-bold")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::primary(KeyChar::B)],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: ITALIC,
        title: ITALIC_TITLE,
        icon: Some(StaticKey::<Icons>::new("format-italic")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::primary(KeyChar::I)],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: UNDERLINE,
        title: UNDERLINE_TITLE,
        icon: Some(StaticKey::<Icons>::new("format-underline")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::primary(KeyChar::U)],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: LINK,
        title: LINK_TITLE,
        icon: Some(StaticKey::<Icons>::new("link")),
        trigger: ambre_commands::Trigger::TwoStep(LINK_CHORD),
        keybindings: &[],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: IMPORT,
        title: IMPORT_TITLE,
        icon: Some(StaticKey::<Icons>::new("file-import-outline")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: ambre_commands::shared::IMPORT_CHORDS,
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: PAGE_SETUP,
        title: ambre_commands::words!("Page setup...", "Mise en page..."),
        icon: Some(StaticKey::<Icons>::new("page-setup")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: INSERT_TEXT,
        title: INSERT_TEXT_TITLE,
        icon: Some(StaticKey::<Icons>::new("format-text")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: INSERT,
        home: Home::CreationBar,
        description: None,
    },
    Command {
        id: INSERT_PICTURE,
        title: INSERT_PICTURE_TITLE,
        icon: Some(StaticKey::<Icons>::new("image-outline")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: INSERT,
        home: Home::CreationBar,
        description: None,
    },
    Command {
        id: INSERT_TABLE,
        title: INSERT_TABLE_TITLE,
        icon: Some(StaticKey::<Icons>::new("table-plus")),
        trigger: ambre_commands::Trigger::Slash(TABLE_ITEM),
        keybindings: &[],
        category: INSERT,
        home: Home::CreationBar,
        description: None,
    },
    Command {
        id: INSERT_SEPARATOR,
        title: INSERT_SEPARATOR_TITLE,
        icon: Some(StaticKey::<Icons>::new("separator-horizontal")),
        trigger: ambre_commands::Trigger::Slash(SEPARATOR_ITEM),
        keybindings: &[],
        category: INSERT,
        home: Home::CreationBar,
        description: None,
    },
    Command {
        id: COMMENT,
        title: COMMENT_TITLE,
        icon: Some(StaticKey::<Icons>::new("comment-outline")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: INSERT,
        home: Home::CreationBar,
        description: None,
    },
    Command {
        id: CUT,
        title: CUT_TITLE,
        icon: Some(StaticKey::<Icons>::new("content-cut")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: ambre_commands::shared::CUT_CHORDS,
        category: CLIPBOARD,
        home: Home::ContextMenu,
        description: None,
    },
    Command {
        id: COPY,
        title: COPY_TITLE,
        icon: Some(StaticKey::<Icons>::new("content-copy")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: ambre_commands::shared::COPY_CHORDS,
        category: CLIPBOARD,
        home: Home::ContextMenu,
        description: None,
    },
    Command {
        id: PASTE,
        title: PASTE_TITLE,
        icon: Some(StaticKey::<Icons>::new("content-paste")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: ambre_commands::shared::PASTE_CHORDS,
        category: CLIPBOARD,
        home: Home::ContextMenu,
        description: None,
    },
    Command {
        id: STRIKETHROUGH,
        title: STRIKETHROUGH_TITLE,
        icon: Some(StaticKey::<Icons>::new("format-strikethrough")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::primary_shift(KeyChar::X)],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: CODE,
        title: CODE_TITLE,
        icon: Some(StaticKey::<Icons>::new("code-tags")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::primary(KeyChar::E)],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: SUPERSCRIPT,
        title: SUPERSCRIPT_TITLE,
        icon: Some(StaticKey::<Icons>::new("format-superscript")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: SUBSCRIPT,
        title: SUBSCRIPT_TITLE,
        icon: Some(StaticKey::<Icons>::new("format-subscript")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: CLEAR_FORMATTING,
        title: CLEAR_FORMATTING_TITLE,
        icon: Some(StaticKey::<Icons>::new("format-clear")),
        // `Ctrl+Space`, the chord of Word, announced; `Ctrl+\`, the chord
        // of Docs, where the system takes `Ctrl+Space` (`PROSE-UI-350`).
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[
            KeyBinding::new(
                ambre_commands::ModifierKeys::PRIMARY,
                ambre_commands::Key::Space,
            ),
            KeyBinding::primary(KeyChar::new('\\')),
        ],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: COMMENT_SELECTION,
        title: COMMENT_SELECTION_TITLE,
        icon: Some(StaticKey::<Icons>::new("comment-outline")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::new(
            ambre_commands::ModifierKeys::PRIMARY_ALT,
            ambre_commands::Key::Char(KeyChar::M),
        )],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: ALIGN_LEFT,
        title: ALIGN_LEFT_TITLE,
        icon: Some(StaticKey::<Icons>::new("format-align-left")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::primary_shift(KeyChar::L)],
        category: PARAGRAPH,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: ALIGN_CENTRE,
        title: ALIGN_CENTRE_TITLE,
        icon: Some(StaticKey::<Icons>::new("format-align-center")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::primary_shift(KeyChar::E)],
        category: PARAGRAPH,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: ALIGN_RIGHT,
        title: ALIGN_RIGHT_TITLE,
        // The browser reloads the page on this chord, and the handler takes
        // it back while the document has the focus (`CHROME-456`).
        icon: Some(StaticKey::<Icons>::new("format-align-right")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::primary_shift(KeyChar::R)],
        category: PARAGRAPH,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: JUSTIFY,
        title: JUSTIFY_TITLE,
        // The browser opens a console on this chord, and the handler takes
        // it back while the document has the focus (`CHROME-456`).
        icon: Some(StaticKey::<Icons>::new("format-align-justify")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::primary_shift(KeyChar::J)],
        category: PARAGRAPH,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: SAVE_FILE,
        title: SAVE_FILE_TITLE,
        icon: Some(StaticKey::<Icons>::new("content-save")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: IMPORT_MARKDOWN,
        title: IMPORT_MARKDOWN_TITLE,
        icon: Some(StaticKey::<Icons>::new("file-import-outline")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: EXPORT_MARKDOWN,
        title: EXPORT_MARKDOWN_TITLE,
        icon: Some(StaticKey::<Icons>::new("file-export-outline")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: IMPORT_WORD,
        title: IMPORT_WORD_TITLE,
        icon: Some(StaticKey::<Icons>::new("file-import-outline")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: EXPORT_WORD,
        title: EXPORT_WORD_TITLE,
        icon: Some(StaticKey::<Icons>::new("file-export-outline")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: EXPORT_WORD_REVIEWED,
        title: EXPORT_WORD_REVIEWED_TITLE,
        icon: Some(StaticKey::<Icons>::new("file-export-outline")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: IMPORT_ODT,
        title: IMPORT_ODT_TITLE,
        icon: Some(StaticKey::<Icons>::new("file-import-outline")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: EXPORT_ODT,
        title: EXPORT_ODT_TITLE,
        icon: Some(StaticKey::<Icons>::new("file-export-outline")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: EXPORT_ODT_REVIEWED,
        title: EXPORT_ODT_REVIEWED_TITLE,
        icon: Some(StaticKey::<Icons>::new("file-export-outline")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: IMPORT_HTML,
        title: IMPORT_HTML_TITLE,
        icon: Some(StaticKey::<Icons>::new("file-import-outline")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: EXPORT_HTML,
        title: EXPORT_HTML_TITLE,
        icon: Some(StaticKey::<Icons>::new("file-export-outline")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: EXPORT_HTML_REVIEWED,
        title: EXPORT_HTML_REVIEWED_TITLE,
        icon: Some(StaticKey::<Icons>::new("file-export-outline")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: EXPORT_PDF,
        title: EXPORT_PDF_TITLE,
        icon: Some(StaticKey::<Icons>::new("file-export-outline")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: PASTE_PLAIN,
        title: PASTE_PLAIN_TITLE,
        icon: Some(StaticKey::<Icons>::new("content-paste")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: ambre_commands::shared::PASTE_PLAIN_CHORDS,
        category: CLIPBOARD,
        home: Home::ContextMenu,
        description: None,
    },
    Command {
        id: ACCEPT_SUGGESTION,
        title: ACCEPT_SUGGESTION_TITLE,
        icon: Some(StaticKey::<Icons>::new("suggestion-accept")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: REVIEW,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: REJECT_SUGGESTION,
        title: REJECT_SUGGESTION_TITLE,
        icon: Some(StaticKey::<Icons>::new("suggestion-reject")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: REVIEW,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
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
    },
    Command {
        id: UNDO,
        title: UNDO_TITLE,
        icon: Some(StaticKey::<Icons>::new("undo")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: ambre_commands::shared::UNDO_CHORDS,
        category: HISTORY,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: REDO,
        title: REDO_TITLE,
        icon: Some(StaticKey::<Icons>::new("redo")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: ambre_commands::shared::REDO_CHORDS,
        category: HISTORY,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: FIT_WINDOW,
        title: FIT_WINDOW_TITLE,
        icon: None,
        // `Ctrl+Alt+0`, then `Ctrl+Shift+0`, which AltGr leaves alone.
        // `Shift+1` types `!` on a page, so the board alone takes it
        // (`CHROME-387`).
        trigger: ambre_commands::Trigger::Chords,
        keybindings: ambre_commands::shared::FIT_CHORDS,
        category: VIEW,
        home: Home::StatusBar,
        description: None,
    },
    Command {
        id: ZOOM_TO_SELECTION,
        title: ZOOM_TO_SELECTION_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: VIEW,
        home: Home::StatusBar,
        description: None,
    },
    Command {
        id: PALETTE,
        title: PALETTE_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::primary(KeyChar::K)],
        category: GENERAL,
        home: Home::AmbreMenu,
        description: None,
    },
];

/// Bind the chords the shell routes for Prose.
pub fn bind_keys(keymap: &mut Keymap) {
    for id in FORMAT_BAR
        .map(|(id, _)| id)
        .into_iter()
        .chain(ALIGNMENTS.map(|(id, _)| id))
        .chain([PALETTE, SUGGEST_CHANGES])
    {
        if let Some(chord) = ambre_commands::find(COMMANDS, id).and_then(Command::chord) {
            keymap.bind(chord, id);
        }
    }
    // Link takes its second step after the chord of the palette
    // (`CHROME-575`).
    keymap.bind_two_step(LINK_CHORD, LINK);
}

/// The language a PDF export declares, as its options dialog offers it
/// (`PROSE-IO-130`). The document's own comes first: it is the file the
/// export writes when the person changes nothing (`PROSE-IO-032`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PdfLanguage {
    /// The request names none, so the file takes the document's own.
    Document,
    English,
    French,
}

impl PdfLanguage {
    /// The locale the request carries. A tag that does not parse names
    /// none, so the file falls back to the document's own.
    #[must_use]
    pub fn locale(self) -> ambre_client_core::DocumentLocale {
        ambre_client_core::DocumentLocale::parse(match self {
            Self::Document => return ambre_client_core::DocumentLocale::NONE,
            Self::English => "en",
            Self::French => "fr",
        })
        .unwrap_or(ambre_client_core::DocumentLocale::NONE)
    }
}

/// The languages the options dialog of the PDF export offers, in order.
pub const PDF_LANGUAGES: &[ambre_commands::options::Choice<PdfLanguage>] = &[
    ambre_commands::options::Choice {
        value: PdfLanguage::Document,
        words: ambre_commands::words!("The language of the document", "La langue du document"),
    },
    ambre_commands::options::Choice {
        value: PdfLanguage::English,
        words: ambre_commands::words!("English", "Anglais"),
    },
    ambre_commands::options::Choice {
        value: PdfLanguage::French,
        words: ambre_commands::words!("French", "Fran\u{e7}ais"),
    },
];

/// What the row `PDF (.pdf)...` asks before it writes the file
/// (`CHROME-303`, `PROSE-IO-130`): the language the file declares. The pages
/// are the ones the screen shows, so no question changes them
/// (`PROSE-IO-037`).
#[must_use]
pub fn pdf_options() -> ambre_commands::options::OptionsAsk<crate::message::ProseCommand> {
    use ambre_commands::options::{Choice, OptionsAsk, Question, Questions};
    OptionsAsk {
        title: ambre_commands::words!("Export as PDF", "Exporter en PDF"),
        notes: vec![ambre_commands::words!(
            "The file holds the pages the screen shows, on the paper of the document.",
            "Le fichier contient les pages que l'\u{e9}cran montre, sur le papier du document."
        )],
        questions: [Question::of(
            ambre_commands::words!("Language of the file", "Langue du fichier"),
            PDF_LANGUAGES,
        )]
        .into_iter()
        .collect(),
        build: Box::new(|answers| {
            let language = Choice::chosen(
                PDF_LANGUAGES,
                answers.pick(ambre_core::index::Pos::<Questions>::ZERO),
            )?;
            Some(crate::message::ProseCommand::Interop(
                ambre_bus::interop::InteropRequest::Export(crate::message::ExportFormat::Pdf(
                    crate::message::PdfExport {
                        language: language.locale(),
                    },
                )),
            ))
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `PROSE-UI-366`: the palette lists the table in its order, so the
    /// table opens on the rows of the mockup's palette.
    #[test]
    fn the_palette_opens_on_the_rows_of_the_mockup() {
        let first: Vec<_> = COMMANDS.iter().take(6).map(|c| c.id).collect();
        assert_eq!(first, [BOLD, ITALIC, UNDERLINE, LINK, IMPORT, PAGE_SETUP]);
    }

    /// `PROSE-UI-350`: `Ctrl+Space` and `Ctrl+\` each clear the formatting,
    /// and the command announces `Ctrl+Space`.
    #[test]
    fn ctrl_space_and_ctrl_backslash_clear_the_formatting() {
        let space = KeyBinding::new(
            ambre_commands::ModifierKeys::PRIMARY,
            ambre_commands::Key::Space,
        );
        let backslash = KeyBinding::primary(KeyChar::new('\\'));
        let keymap = Keymap::from_commands([COMMANDS]);
        assert_eq!(keymap.resolve(space), Some(CLEAR_FORMATTING));
        assert_eq!(keymap.resolve(backslash), Some(CLEAR_FORMATTING));
        let shown = ambre_commands::find(COMMANDS, CLEAR_FORMATTING).and_then(Command::chord);
        assert_eq!(shown.map(|c| c.to_string()).as_deref(), Some("Ctrl+Space"));
    }

    /// Each command is described once, with a title in every locale, a
    /// group, no blank icon and no chord another command holds
    /// (`UI-THREAD-019`, `UI-THREAD-037`).
    #[test]
    fn the_table_has_no_defect() {
        assert_eq!(ambre_commands::table_defects(COMMANDS), []);
    }

    /// `CHROME-279`: the zoom to the selection declares no chord, and
    /// `Shift+2` stays a character of the page.
    #[test]
    fn shift_2_stays_a_character_of_the_page() {
        let keymap = ambre_commands::Keymap::from_commands([COMMANDS]);
        let shift_2 = KeyBinding::shift(ambre_commands::Key::Char(KeyChar::new('2')));
        assert_eq!(keymap.resolve(shift_2), None);
        let row = ambre_commands::find(COMMANDS, ZOOM_TO_SELECTION).map(Command::chord);
        assert_eq!(row, Some(None));
    }

    /// `CHROME-387`: Fit to window answers `Ctrl+Alt+0` and `Ctrl+Shift+0`,
    /// and the palette shows the first. `Shift+1` stays a character of the
    /// page, and `Ctrl+0` stays the reset to one.
    #[test]
    fn fit_to_window_answers_ctrl_alt_0_and_ctrl_shift_0() {
        let keymap = ambre_commands::Keymap::from_commands([COMMANDS]);
        let fit = ambre_commands::shared::FIT_CHORD;
        let shifted = ambre_commands::shared::FIT_SHIFT_CHORD;
        assert_eq!(keymap.resolve(fit), Some(FIT_WINDOW));
        assert_eq!(keymap.resolve(shifted), Some(FIT_WINDOW));
        assert_eq!(shifted.to_string(), "Ctrl+Shift+0");
        let shift_1 = KeyBinding::shift(ambre_commands::Key::Char(KeyChar::new('1')));
        assert_eq!(keymap.resolve(shift_1), None);
        let row = ambre_commands::find(COMMANDS, FIT_WINDOW).map(Command::chord);
        assert_eq!(row, Some(Some(fit)));
        assert_eq!(fit.to_string(), "Ctrl+Alt+0");
    }

    /// `PROSE-IO-130`: the row `PDF (.pdf)...` asks the
    /// language of the file, the document's own first, and each choice
    /// reaches the request.
    #[test]
    fn the_pdf_options_offer_the_language_and_send_it() {
        use crate::message::{ExportFormat, PdfExport, ProseCommand};
        use ambre_bus::interop::InteropRequest;
        use ambre_commands::options::Answers;
        use ambre_core::index::Pos;
        let ask = pdf_options();
        assert_eq!(ask.questions.len().get(), 1);
        let labels: Vec<&str> = ask
            .questions
            .iter()
            .flat_map(|q| q.choices.iter().map(|w| w.en))
            .collect();
        assert_eq!(
            labels,
            ["The language of the document", "English", "French"]
        );
        let language = |command: Option<ProseCommand>| match command {
            Some(ProseCommand::Interop(InteropRequest::Export(ExportFormat::Pdf(PdfExport {
                language,
            })))) => Some(language),
            _ => None,
        };
        // Changing nothing names no language: the file takes the document's.
        assert_eq!(
            language(ask.default_command()),
            Some(ambre_client_core::DocumentLocale::NONE)
        );
        let mut answers = Answers::first(&ask.questions);
        answers.set(Pos::ZERO, Pos::new(2));
        assert_eq!(
            language((ask.build)(&answers)),
            ambre_client_core::DocumentLocale::parse("fr").ok()
        );
        answers.set(Pos::ZERO, Pos::new(1));
        assert_eq!(
            language((ask.build)(&answers)),
            ambre_client_core::DocumentLocale::parse("en").ok()
        );
    }

    /// `CHROME-300`, `CHROME-301`, `CHROME-307`: each command on the file
    /// takes one place in the Ambre menu, and Export opens on the formats of
    /// the mockup.
    #[test]
    fn the_file_menu_places_each_command_on_the_file_once() {
        assert_eq!(ambre_commands::file_menu_defects(&FILE_MENU, COMMANDS), []);
        let first: Vec<_> = FILE_MENU
            .exports
            .iter()
            .take(3)
            .map(|r| r.command)
            .collect();
        assert_eq!(first, [EXPORT_PDF, EXPORT_WORD, EXPORT_MARKDOWN]);
    }

    /// `CHROME-180`: the creation bar of the page offers a comment, after
    /// the four blocks it inserts.
    #[test]
    fn the_creation_bar_offers_a_comment_after_the_four_inserts() {
        let ids: Vec<StaticKey<Commands>> = COMMANDS
            .iter()
            .filter(|c| c.home == Home::CreationBar)
            .map(|c| c.id)
            .collect();
        assert_eq!(
            ids,
            [
                INSERT_TEXT,
                INSERT_PICTURE,
                INSERT_TABLE,
                INSERT_SEPARATOR,
                COMMENT
            ]
        );
    }

    /// `PROSE-IO-028`, `PROSE-IO-027`: the save, import and export entries
    /// are declared once each, so the palette lists them.
    #[test]
    fn the_save_entry_is_declared_once() {
        for id in [
            SAVE_FILE,
            IMPORT_MARKDOWN,
            EXPORT_MARKDOWN,
            IMPORT_WORD,
            EXPORT_WORD,
            EXPORT_WORD_REVIEWED,
            IMPORT_ODT,
            EXPORT_ODT,
            EXPORT_ODT_REVIEWED,
            IMPORT_HTML,
            EXPORT_HTML,
            EXPORT_HTML_REVIEWED,
            EXPORT_PDF,
            INSERT_PICTURE,
            INSERT_TEXT,
            INSERT_TABLE,
            INSERT_SEPARATOR,
        ] {
            let declared = COMMANDS.iter().filter(|c| c.id == id).count();
            assert_eq!(declared, 1, "{id:?}");
        }
        let mut keymap = Keymap::new();
        bind_keys(&mut keymap);
        assert_eq!(
            keymap.resolve(KeyBinding::primary(KeyChar::K)),
            Some(PALETTE)
        );
    }

    /// `CHROME-455`: each alignment chord of the mockup resolves to its own
    /// command, and the command to one alignment. The view drains it with
    /// the formatting ids. No other command of the table holds the chord.
    #[test]
    fn each_alignment_chord_resolves_to_its_command() {
        use crate::message::Align;
        let mut keymap = Keymap::new();
        bind_keys(&mut keymap);
        let chords: Vec<KeyBinding> = COMMANDS
            .iter()
            .flat_map(|c| c.keybindings.iter().copied())
            .collect();
        for (id, letter, align, text) in [
            (ALIGN_LEFT, KeyChar::L, Align::Left, "Ctrl+Shift+L"),
            (ALIGN_CENTRE, KeyChar::E, Align::Center, "Ctrl+Shift+E"),
            (ALIGN_RIGHT, KeyChar::R, Align::Right, "Ctrl+Shift+R"),
            (JUSTIFY, KeyChar::J, Align::Justify, "Ctrl+Shift+J"),
        ] {
            let chord = KeyBinding::primary_shift(letter);
            let command = ambre_commands::find(COMMANDS, id).expect("declared");
            assert_eq!(command.chord(), Some(chord), "{id:?}");
            assert_eq!(chord.to_string(), text);
            assert_eq!(keymap.resolve(chord), Some(id));
            assert_eq!(paragraph_align(id), Some(align));
            assert!(formats_selection(id), "{id:?}");
            assert_eq!(chords.iter().filter(|&&c| c == chord).count(), 1, "{id:?}");
        }
        assert_eq!(paragraph_align(BOLD), None);
    }

    /// `PROSE-UI-056`: each control's chord resolves to the control's own
    /// id, and the id to one mark key.
    #[test]
    fn a_control_and_its_chord_resolve_to_one_command_id() {
        let mut keymap = Keymap::new();
        bind_keys(&mut keymap);
        for (id, key) in FORMAT_BAR {
            let command = ambre_commands::find(COMMANDS, id).expect("the control is declared");
            let chord = command.chord().expect("the control has a chord");
            assert_eq!(keymap.resolve(chord), Some(id));
            assert_eq!(mark_key(id), Some(key));
        }
        assert_eq!(mark_key(PALETTE), None);
    }

    /// `PROSE-UI-227`: each entry of the context menu is declared, and the
    /// keymap leaves the clipboard chords to the browser's own events.
    #[test]
    fn the_context_menu_entries_are_declared_and_left_unbound() {
        let mut keymap = Keymap::new();
        bind_keys(&mut keymap);
        for id in CONTEXT_MENU {
            assert!(
                ambre_commands::find(COMMANDS, id).is_some(),
                "{id:?} is declared"
            );
        }
        for id in MENU_CLIPBOARD {
            let command = ambre_commands::find(COMMANDS, id).expect("the entry is declared");
            for chord in command.keybindings {
                assert_eq!(keymap.resolve(*chord), None);
            }
        }
    }
    /// `CHROME-214`: every entry of the context menu past the clipboard
    /// formats the selection, or opens the field of the link or the comment.
    /// So the handler hands it to the view. An entry
    /// that formats nothing would close the menu and change nothing.
    #[test]
    fn every_menu_entry_past_the_clipboard_formats_the_selection() {
        for id in CONTEXT_MENU {
            assert!(
                MENU_CLIPBOARD.contains(&id)
                    || formats_selection(id)
                    || crate::view::toolbar::BarPrompt::of(id).is_some(),
                "{id:?} reaches nothing"
            );
        }
        assert!(!formats_selection(PALETTE));
        assert!(!formats_selection(CUT));
    }

    /// `PROSE-UI-332`: the suggestion-mode command is declared once, and
    /// `Ctrl+Alt+Shift+Z` resolves to it, so the chip, the chord and the
    /// palette run one id. `Ctrl+Shift+E` no longer reaches it.
    #[test]
    fn the_suggestion_mode_command_is_declared_once_and_its_chord_resolves_to_it() {
        let declared = COMMANDS.iter().filter(|c| c.id == SUGGEST_CHANGES).count();
        assert_eq!(declared, 1);
        let mut keymap = Keymap::new();
        bind_keys(&mut keymap);
        assert_eq!(keymap.resolve(SUGGEST_CHANGES_CHORD), Some(SUGGEST_CHANGES));
        assert_ne!(
            keymap.resolve(KeyBinding::primary_shift(KeyChar::E)),
            Some(SUGGEST_CHANGES)
        );
        assert_eq!(SUGGEST_CHANGES_CHORD.to_string(), "Ctrl+Alt+Shift+Z");
        let chords: Vec<KeyBinding> = COMMANDS
            .iter()
            .flat_map(|c| c.keybindings.iter().copied())
            .collect();
        assert_eq!(
            chords
                .iter()
                .filter(|&&c| c == SUGGEST_CHANGES_CHORD)
                .count(),
            1,
            "no other command of the table holds the chord"
        );
        assert!(!formats_selection(SUGGEST_CHANGES));
    }

    /// `CHROME-573`: Insert a table and Insert a separator show the slash
    /// word of their item where a chord sits, in the interface language.
    /// The word picks that item first. Insert a picture has no item yet, so
    /// it shows no chip.
    #[test]
    fn each_insert_of_the_slash_menu_shows_its_word() {
        use ambre_commands::{Locale, show_locale};
        let chip = |id| {
            ambre_commands::find(COMMANDS, id)
                .and_then(Command::chip)
                .map(|c| c.to_string())
        };
        for (locale, table, separator) in [
            (Locale::En, "/table", "/separator"),
            (Locale::Fr, "/tableau", "/s\u{e9}parateur"),
        ] {
            show_locale(locale);
            let words = [chip(INSERT_TABLE), chip(INSERT_SEPARATOR)];
            let picked: Vec<_> = words
                .iter()
                .map(|word| {
                    let query = word.as_deref().and_then(|w| w.strip_prefix('/'));
                    crate::view::slash::filter(query.unwrap_or_default())
                        .first()
                        .map(|item| item.label)
                })
                .collect();
            let none = chip(INSERT_PICTURE);
            show_locale(Locale::En);
            assert_eq!(
                words,
                [Some(table.to_owned()), Some(separator.to_owned())],
                "{locale:?}"
            );
            assert_eq!(
                picked,
                [Some(TABLE_ITEM), Some(SEPARATOR_ITEM)],
                "{locale:?}"
            );
            assert_eq!(none, None, "{locale:?}");
        }
    }

    /// `CHROME-575`: `Ctrl+K` runs the palette and arms the second step, and
    /// `K` then runs Link. Link shows `Ctrl+K K` and names no chord of its
    /// own, so `Ctrl+K` alone stays the palette's.
    #[test]
    fn link_runs_on_ctrl_k_then_k() {
        use ambre_commands::{Armed, Runs};
        let mut keymap = Keymap::new();
        bind_keys(&mut keymap);
        let first = keymap.read(Armed::Idle, LINK_CHORD.first);
        assert_eq!(first.runs, Runs::Chord(PALETTE));
        assert_eq!(first.armed, Armed::After(LINK_CHORD.first));
        assert_eq!(
            keymap.read(first.armed, LINK_CHORD.then).runs,
            Runs::SecondStep(LINK)
        );
        let link = ambre_commands::find(COMMANDS, LINK).expect("Link is declared");
        assert_eq!(link.chord(), None);
        assert_eq!(
            link.chip().map(|c| c.to_string()).as_deref(),
            Some("Ctrl+K K")
        );
    }
}
