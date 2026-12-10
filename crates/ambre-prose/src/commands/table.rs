//! The command table: one `Command` per affordance the shell offers, the
//! file entries of the Ambre menu, and the key bindings the shell holds
//! (`UI-THREAD-019`).

use super::ids::{
    ACCEPT_SUGGESTION, BOLD, CLEAR_FORMATTING, CLIPBOARD, CODE, COMMENT, COMMENT_SELECTION, COPY,
    CUT, EXPORT_HTML, EXPORT_HTML_REVIEWED, EXPORT_MARKDOWN, EXPORT_ODT, EXPORT_ODT_REVIEWED,
    EXPORT_PDF, EXPORT_WORD, EXPORT_WORD_REVIEWED, FILE, FIT_WINDOW, FORMAT, FORMAT_BAR, GENERAL,
    HISTORY, IMPORT, IMPORT_HTML, IMPORT_MARKDOWN, IMPORT_ODT, IMPORT_WORD, INSERT, INSERT_PICTURE,
    INSERT_SEPARATOR, INSERT_TABLE, INSERT_TEXT, ITALIC, LINK, PALETTE, PASTE, PASTE_PLAIN, REDO,
    REJECT_SUGGESTION, REVIEW, SAVE_FILE, STRIKETHROUGH, SUBSCRIPT, SUGGEST_CHANGES, SUPERSCRIPT,
    UNDERLINE, UNDO, VIEW,
};
use super::titles::{
    ACCEPT_SUGGESTION_TITLE, BOLD_TITLE, CLEAR_FORMATTING_TITLE, CODE_TITLE,
    COMMENT_SELECTION_TITLE, COMMENT_TITLE, COPY_TITLE, CUT_TITLE, EXPORT_HTML_REVIEWED_TITLE,
    EXPORT_HTML_TITLE, EXPORT_MARKDOWN_TITLE, EXPORT_ODT_REVIEWED_TITLE, EXPORT_ODT_TITLE,
    EXPORT_PDF_TITLE, EXPORT_WORD_REVIEWED_TITLE, EXPORT_WORD_TITLE, FIT_WINDOW_TITLE,
    IMPORT_HTML_TITLE, IMPORT_MARKDOWN_TITLE, IMPORT_ODT_TITLE, IMPORT_TITLE, IMPORT_WORD_TITLE,
    INSERT_PICTURE_TITLE, INSERT_SEPARATOR_TITLE, INSERT_TABLE_TITLE, INSERT_TEXT_TITLE,
    ITALIC_TITLE, LINK_TITLE, PALETTE_TITLE, PASTE_PLAIN_TITLE, PASTE_TITLE, REDO_TITLE,
    REJECT_SUGGESTION_TITLE, SAVE_FILE_TITLE, STRIKETHROUGH_TITLE, SUBSCRIPT_TITLE,
    SUGGEST_CHANGES_TITLE, SUPERSCRIPT_TITLE, UNDERLINE_TITLE, UNDO_TITLE,
};
use ambre_commands::{Command, ExportGlyph, Home, KeyBinding, KeyChar, Keymap};
use ambre_core::{Commands, Icons, StaticKey};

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
        keybindings: &[KeyBinding::primary(KeyChar::B)],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: ITALIC,
        title: ITALIC_TITLE,
        icon: Some(StaticKey::<Icons>::new("format-italic")),
        keybindings: &[KeyBinding::primary(KeyChar::I)],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: UNDERLINE,
        title: UNDERLINE_TITLE,
        icon: Some(StaticKey::<Icons>::new("format-underline")),
        keybindings: &[KeyBinding::primary(KeyChar::U)],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: STRIKETHROUGH,
        title: STRIKETHROUGH_TITLE,
        icon: Some(StaticKey::<Icons>::new("format-strikethrough")),
        keybindings: &[KeyBinding::primary_shift(KeyChar::X)],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: CODE,
        title: CODE_TITLE,
        icon: Some(StaticKey::<Icons>::new("code-tags")),
        keybindings: &[KeyBinding::primary(KeyChar::E)],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: SUPERSCRIPT,
        title: SUPERSCRIPT_TITLE,
        icon: Some(StaticKey::<Icons>::new("format-superscript")),
        keybindings: &[],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: SUBSCRIPT,
        title: SUBSCRIPT_TITLE,
        icon: Some(StaticKey::<Icons>::new("format-subscript")),
        keybindings: &[],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: CLEAR_FORMATTING,
        title: CLEAR_FORMATTING_TITLE,
        icon: Some(StaticKey::<Icons>::new("format-clear")),
        keybindings: &[KeyBinding::primary(KeyChar::new('\\'))],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: LINK,
        title: LINK_TITLE,
        icon: Some(StaticKey::<Icons>::new("link")),
        keybindings: &[],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: COMMENT_SELECTION,
        title: COMMENT_SELECTION_TITLE,
        icon: Some(StaticKey::<Icons>::new("comment-outline")),
        keybindings: &[KeyBinding::new(
            ambre_commands::ModifierKeys::PRIMARY_ALT,
            ambre_commands::Key::Char(KeyChar::M),
        )],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: SAVE_FILE,
        title: SAVE_FILE_TITLE,
        icon: Some(StaticKey::<Icons>::new("content-save")),
        keybindings: &[],
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: IMPORT,
        title: IMPORT_TITLE,
        icon: Some(StaticKey::<Icons>::new("file-import-outline")),
        keybindings: ambre_commands::shared::IMPORT_CHORDS,
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: IMPORT_MARKDOWN,
        title: IMPORT_MARKDOWN_TITLE,
        icon: Some(StaticKey::<Icons>::new("file-import-outline")),
        keybindings: &[],
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: EXPORT_MARKDOWN,
        title: EXPORT_MARKDOWN_TITLE,
        icon: Some(StaticKey::<Icons>::new("file-export-outline")),
        keybindings: &[],
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: IMPORT_WORD,
        title: IMPORT_WORD_TITLE,
        icon: Some(StaticKey::<Icons>::new("file-import-outline")),
        keybindings: &[],
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: EXPORT_WORD,
        title: EXPORT_WORD_TITLE,
        icon: Some(StaticKey::<Icons>::new("file-export-outline")),
        keybindings: &[],
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: EXPORT_WORD_REVIEWED,
        title: EXPORT_WORD_REVIEWED_TITLE,
        icon: Some(StaticKey::<Icons>::new("file-export-outline")),
        keybindings: &[],
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: IMPORT_ODT,
        title: IMPORT_ODT_TITLE,
        icon: Some(StaticKey::<Icons>::new("file-import-outline")),
        keybindings: &[],
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: EXPORT_ODT,
        title: EXPORT_ODT_TITLE,
        icon: Some(StaticKey::<Icons>::new("file-export-outline")),
        keybindings: &[],
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: EXPORT_ODT_REVIEWED,
        title: EXPORT_ODT_REVIEWED_TITLE,
        icon: Some(StaticKey::<Icons>::new("file-export-outline")),
        keybindings: &[],
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: IMPORT_HTML,
        title: IMPORT_HTML_TITLE,
        icon: Some(StaticKey::<Icons>::new("file-import-outline")),
        keybindings: &[],
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: EXPORT_HTML,
        title: EXPORT_HTML_TITLE,
        icon: Some(StaticKey::<Icons>::new("file-export-outline")),
        keybindings: &[],
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: EXPORT_HTML_REVIEWED,
        title: EXPORT_HTML_REVIEWED_TITLE,
        icon: Some(StaticKey::<Icons>::new("file-export-outline")),
        keybindings: &[],
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: INSERT_TEXT,
        title: INSERT_TEXT_TITLE,
        icon: Some(StaticKey::<Icons>::new("format-text")),
        keybindings: &[],
        category: INSERT,
        home: Home::CreationBar,
        description: None,
    },
    Command {
        id: INSERT_PICTURE,
        title: INSERT_PICTURE_TITLE,
        icon: Some(StaticKey::<Icons>::new("image-outline")),
        keybindings: &[],
        category: INSERT,
        home: Home::CreationBar,
        description: None,
    },
    Command {
        id: INSERT_TABLE,
        title: INSERT_TABLE_TITLE,
        icon: Some(StaticKey::<Icons>::new("table-plus")),
        keybindings: &[],
        category: INSERT,
        home: Home::CreationBar,
        description: None,
    },
    Command {
        id: INSERT_SEPARATOR,
        title: INSERT_SEPARATOR_TITLE,
        icon: Some(StaticKey::<Icons>::new("separator-horizontal")),
        keybindings: &[],
        category: INSERT,
        home: Home::CreationBar,
        description: None,
    },
    Command {
        id: COMMENT,
        title: COMMENT_TITLE,
        icon: Some(StaticKey::<Icons>::new("comment-outline")),
        keybindings: &[],
        category: INSERT,
        home: Home::CreationBar,
        description: None,
    },
    Command {
        id: EXPORT_PDF,
        title: EXPORT_PDF_TITLE,
        icon: Some(StaticKey::<Icons>::new("file-export-outline")),
        keybindings: &[],
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: CUT,
        title: CUT_TITLE,
        icon: Some(StaticKey::<Icons>::new("content-cut")),
        keybindings: ambre_commands::shared::CUT_CHORDS,
        category: CLIPBOARD,
        home: Home::ContextMenu,
        description: None,
    },
    Command {
        id: COPY,
        title: COPY_TITLE,
        icon: Some(StaticKey::<Icons>::new("content-copy")),
        keybindings: ambre_commands::shared::COPY_CHORDS,
        category: CLIPBOARD,
        home: Home::ContextMenu,
        description: None,
    },
    Command {
        id: PASTE,
        title: PASTE_TITLE,
        icon: Some(StaticKey::<Icons>::new("content-paste")),
        keybindings: ambre_commands::shared::PASTE_CHORDS,
        category: CLIPBOARD,
        home: Home::ContextMenu,
        description: None,
    },
    Command {
        id: PASTE_PLAIN,
        title: PASTE_PLAIN_TITLE,
        icon: Some(StaticKey::<Icons>::new("content-paste")),
        keybindings: ambre_commands::shared::PASTE_PLAIN_CHORDS,
        category: CLIPBOARD,
        home: Home::ContextMenu,
        description: None,
    },
    Command {
        id: ACCEPT_SUGGESTION,
        title: ACCEPT_SUGGESTION_TITLE,
        icon: None,
        keybindings: &[],
        category: REVIEW,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: REJECT_SUGGESTION,
        title: REJECT_SUGGESTION_TITLE,
        icon: None,
        keybindings: &[],
        category: REVIEW,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: SUGGEST_CHANGES,
        title: SUGGEST_CHANGES_TITLE,
        icon: Some(StaticKey::<Icons>::new("file-document-edit-outline")),
        // The chord Word gives the same mode, so a reviewer's hand knows it.
        keybindings: &[KeyBinding::primary_shift(KeyChar::E)],
        category: REVIEW,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: UNDO,
        title: UNDO_TITLE,
        icon: Some(StaticKey::<Icons>::new("undo")),
        keybindings: ambre_commands::shared::UNDO_CHORDS,
        category: HISTORY,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: REDO,
        title: REDO_TITLE,
        icon: Some(StaticKey::<Icons>::new("redo")),
        keybindings: ambre_commands::shared::REDO_CHORDS,
        category: HISTORY,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: FIT_WINDOW,
        title: FIT_WINDOW_TITLE,
        icon: None,
        // The owner ruled `Ctrl+Alt+0` on 2026-12-03. `Shift+1` types `!` on
        // a page, so the board alone takes it (`CHROME-387`).
        keybindings: &[ambre_commands::shared::FIT_CHORD],
        category: VIEW,
        home: Home::StatusBar,
        description: None,
    },
    Command {
        id: PALETTE,
        title: PALETTE_TITLE,
        icon: None,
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
        .chain([PALETTE, SUGGEST_CHANGES])
    {
        if let Some(chord) = ambre_commands::find(COMMANDS, id).and_then(Command::chord) {
            keymap.bind(chord, id);
        }
    }
}
