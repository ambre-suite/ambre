//! The title of each command, in every locale the shell shows
//! (`ambre-spec-commands.md`).

use ambre_commands::{KeyBinding, KeyChar};

pub(super) const SUPERSCRIPT_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Superscript",
    fr: "Exposant",
};

pub(super) const SUBSCRIPT_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Subscript",
    fr: "Indice",
};

pub(super) const CLEAR_FORMATTING_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Clear formatting",
    fr: "Effacer la mise en forme",
};

pub(super) const ALIGN_LEFT_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Align left",
    fr: "Aligner \u{e0} gauche",
};

pub(super) const ALIGN_CENTRE_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Centre",
    fr: "Centrer",
};

pub(super) const ALIGN_RIGHT_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Align right",
    fr: "Aligner \u{e0} droite",
};

pub(super) const DROP_CAP_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Drop cap",
    fr: "Lettrine",
};
pub(super) const JUSTIFY_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Justify",
    fr: "Justifier",
};

pub(super) const LINK_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Link",
    fr: "Lien",
};

pub(super) const COMMENT_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Add a comment",
    fr: "Ajouter un commentaire",
};

pub(super) const COMMENT_SELECTION_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Comment",
    fr: "Commenter",
};

pub(super) const BOLD_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Bold",
    fr: "Gras",
};

pub(super) const ITALIC_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Italic",
    fr: "Italique",
};

pub(super) const UNDERLINE_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Underline",
    fr: "Soulign\u{e9}",
};

pub(super) const STRIKETHROUGH_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Strikethrough",
    fr: "Barr\u{e9}",
};

pub(super) const CODE_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Inline code",
    fr: "Code en ligne",
};

pub(super) const CUT_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Cut",
    fr: "Couper",
};

pub(super) const COPY_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Copy",
    fr: "Copier",
};

pub(super) const PASTE_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Paste",
    fr: "Coller",
};

pub(super) const PASTE_PLAIN_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Paste as plain text",
    fr: "Coller en texte brut",
};

pub(super) const ACCEPT_SUGGESTION_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Accept the suggestion",
    fr: "Accepter la suggestion",
};

pub(super) const REJECT_SUGGESTION_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Reject the suggestion",
    fr: "Rejeter la suggestion",
};

pub(super) const SUGGEST_CHANGES_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Suggest changes",
    fr: "Sugg\u{e9}rer des modifications",
};

pub(super) const UNDO_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Undo",
    fr: "Annuler",
};

pub(super) const REDO_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Redo",
    fr: "R\u{e9}tablir",
};

pub(super) const FIT_WINDOW_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Fit to window",
    fr: "Ajuster \u{e0} la fen\u{ea}tre",
};

pub(super) const FORMATTING_MARKS_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Formatting marks",
    fr: "Marques de mise en forme",
};

pub(super) const ZOOM_TO_SELECTION_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Zoom to selection",
    fr: "Zoomer sur la s\u{e9}lection",
};

pub(super) const PALETTE_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Command palette",
    fr: "Palette de commandes",
};

pub(super) const IMPORT_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Import a file...",
    fr: "Importer un fichier...",
};

pub(super) const IMPORT_MARKDOWN_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Import a Markdown file",
    fr: "Importer un fichier Markdown",
};

pub(super) const EXPORT_MARKDOWN_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Export to Markdown (.md)",
    fr: "Exporter en Markdown (.md)",
};

pub(super) const IMPORT_WORD_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Import a Word file",
    fr: "Importer un fichier Word",
};

pub(super) const EXPORT_WORD_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Export to Word (.docx)",
    fr: "Exporter en Word (.docx)",
};

pub(super) const EXPORT_WORD_REVIEWED_TITLE: ambre_commands::TitleWords =
    ambre_commands::TitleWords {
        en: "Export to Word with comments and suggestions (.docx)",
        fr: "Exporter en Word avec commentaires et suggestions (.docx)",
    };

pub(super) const IMPORT_ODT_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Import an OpenDocument text",
    fr: "Importer un texte OpenDocument",
};

pub(super) const EXPORT_ODT_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Export to OpenDocument (.odt)",
    fr: "Exporter en OpenDocument (.odt)",
};

pub(super) const EXPORT_ODT_REVIEWED_TITLE: ambre_commands::TitleWords =
    ambre_commands::TitleWords {
        en: "Export to OpenDocument with comments and suggestions (.odt)",
        fr: "Exporter en OpenDocument avec commentaires et suggestions (.odt)",
    };

pub(super) const INSERT_PICTURE_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Insert a picture",
    fr: "Ins\u{e9}rer une image",
};

/// The text mode of the creation bar, the default mode, in which the keyboard
/// writes into the page (`PROSE-UI-393`).
pub(super) const INSERT_TEXT_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Write text",
    fr: "\u{c9}crire du texte",
};

pub(super) const INSERT_TABLE_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Insert a table",
    fr: "Ins\u{e9}rer un tableau",
};

pub(super) const INSERT_SEPARATOR_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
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

pub(super) const IMPORT_HTML_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Import an HTML document",
    fr: "Importer un document HTML",
};

pub(super) const EXPORT_HTML_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Export to HTML (.html)",
    fr: "Exporter en HTML (.html)",
};

pub(super) const EXPORT_HTML_REVIEWED_TITLE: ambre_commands::TitleWords =
    ambre_commands::TitleWords {
        en: "Export to HTML with comments and suggestions (.html)",
        fr: "Exporter en HTML avec commentaires et suggestions (.html)",
    };

pub(super) const EXPORT_PDF_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Export to PDF (.pdf)",
    fr: "Exporter en PDF (.pdf)",
};

// The file is not sealed, and the label says so (`DOCFILE-009`).
pub(super) const SAVE_FILE_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Save to a file (.ambre, not encrypted)",
    fr: "Enregistrer dans un fichier (.ambre, non chiffr\u{e9})",
};
