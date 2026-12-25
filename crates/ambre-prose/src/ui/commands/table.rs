//! The command table: one `Command` per affordance the shell offers, the
//! file entries of the Ambre menu, and the key bindings the shell holds
//! (`UI-THREAD-019`).

use super::cells::*;
use super::ids::*;
use super::titles::*;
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
            ambre_commands::words!("PDF (.pdf)..."),
            ExportGlyph::Print,
        ),
        export_row(
            EXPORT_WORD,
            ambre_commands::words!("Microsoft Word (.docx)"),
            ExportGlyph::Download,
        ),
        export_row(
            EXPORT_MARKDOWN,
            ambre_commands::words!("Markdown (.md)"),
            ExportGlyph::Download,
        ),
        export_row(
            EXPORT_WORD_REVIEWED,
            ambre_commands::words!("Microsoft Word with comments and suggestions (.docx)"),
            ExportGlyph::Download,
        ),
        export_row(
            EXPORT_ODT,
            ambre_commands::words!("OpenDocument text (.odt)"),
            ExportGlyph::Download,
        ),
        export_row(
            EXPORT_ODT_REVIEWED,
            ambre_commands::words!("OpenDocument text with comments and suggestions (.odt)"),
            ExportGlyph::Download,
        ),
        export_row(
            EXPORT_HTML,
            ambre_commands::words!("Web page (.html)"),
            ExportGlyph::Download,
        ),
        export_row(
            EXPORT_HTML_REVIEWED,
            ambre_commands::words!("Web page with comments and suggestions (.html)"),
            ExportGlyph::Download,
        ),
    ],
    palette_only: &[
        EXPORT_MENU,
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
        id: EXPORT_MENU,
        title: ambre_commands::words!("Export..."),
        icon: Some(StaticKey::<Icons>::new("file-export-outline")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: FILE,
        home: Home::AmbreMenu,
        description: None,
    },
    Command {
        id: PAGE_SETUP,
        title: ambre_commands::words!("Page setup..."),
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
        id: COPY_FORMAT,
        title: COPY_FORMAT_TITLE,
        icon: Some(StaticKey::<Icons>::new("format-paint")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::new(
            ambre_commands::ModifierKeys::PRIMARY_ALT,
            ambre_commands::Key::Char(KeyChar::new('c')),
        )],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: PASTE_FORMAT,
        title: PASTE_FORMAT_TITLE,
        icon: Some(StaticKey::<Icons>::new("format-paint-lay")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[KeyBinding::new(
            ambre_commands::ModifierKeys::PRIMARY_ALT,
            ambre_commands::Key::Char(KeyChar::new('v')),
        )],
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
        id: DROP_CAP,
        title: DROP_CAP_TITLE,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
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
        id: FORMATTING_MARKS,
        title: FORMATTING_MARKS_TITLE,
        icon: Some(StaticKey::<Icons>::new("pilcrow")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[FORMATTING_MARKS_CHORD],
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
    Command {
        id: NEW_STYLE,
        title: ambre_commands::words!("New style from selection"),
        icon: Some(StaticKey::<Icons>::new("style-new")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: UPDATE_STYLE,
        title: ambre_commands::words!("Update style to match selection"),
        icon: Some(StaticKey::<Icons>::new("style-update")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: SHOW_FORMAT_SOURCE,
        title: ambre_commands::words!("Show the format source"),
        icon: Some(StaticKey::<Icons>::new("style-source")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: EDIT_STYLE,
        title: ambre_commands::words!("Edit style"),
        icon: Some(StaticKey::<Icons>::new("style-edit")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: RENAME_STYLE,
        title: ambre_commands::words!("Rename style"),
        icon: Some(StaticKey::<Icons>::new("style-rename")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    Command {
        id: DELETE_STYLE,
        title: ambre_commands::words!("Delete style"),
        icon: Some(StaticKey::<Icons>::new("style-delete")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    },
    INSERT_ABOVE_ENTRY,
    INSERT_BELOW_ENTRY,
    INSERT_LEFT_ENTRY,
    INSERT_RIGHT_ENTRY,
    DELETE_ROWS_ENTRY,
    DELETE_COLS_ENTRY,
    MERGE_ENTRY,
    MERGE_ACROSS_ENTRY,
    MERGE_DOWN_ENTRY,
    UNMERGE_ENTRY,
    SELECT_ROW_ENTRY,
    SELECT_COL_ENTRY,
    SELECT_TABLE_ENTRY,
    DISTRIBUTE_ENTRY,
    REPEAT_HEADER_ENTRY,
    DELETE_ENTRY,
];

/// Bind the chords the shell routes for Prose.
pub fn bind_keys(keymap: &mut Keymap) {
    for id in FORMAT_BAR
        .map(|(id, _)| id)
        .into_iter()
        .chain(ALIGNMENTS.map(|(id, _)| id))
        .chain([
            PALETTE,
            SUGGEST_CHANGES,
            FORMATTING_MARKS,
            COPY_FORMAT,
            PASTE_FORMAT,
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
        words: ambre_commands::words!("The language of the document"),
    },
    ambre_commands::options::Choice {
        value: PdfLanguage::English,
        words: ambre_commands::words!("English"),
    },
    ambre_commands::options::Choice {
        value: PdfLanguage::French,
        words: ambre_commands::words!("French"),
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
        title: ambre_commands::words!("Export as PDF"),
        notes: vec![ambre_commands::words!(
            "The file holds the pages the screen shows, on the paper of the document."
        )],
        questions: [Question::of(
            ambre_commands::words!("Language of the file"),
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
