// ambre-prose/src/chrome/handler.rs
// ============================================================================
// Prose's command handler (`ARCH-018`): what each Prose `StaticKey<Commands>` means.
//
// The file commands each become one typed command: the native save, the
// imports and exports of each format, and the PDF export (`PROSE-IO-020`,
// `PROSE-IO-027`, `PROSE-IO-033`). A formatting
// chord lands where the format bar's controls leave their id, and the view
// drains both the same way (`PROSE-UI-056`).
// ============================================================================

use crate::message::{
    ExportFormat, ImportFormat, ProseCommand, ProseImport, ReviewExport, WordExport,
};
use ambre_bus::interop::InteropRequest;
use ambre_chrome::{CommandHandler, FileAccept, FilePick, KeyRoute, ShellAction};
use ambre_commands::{ClipboardWrite, PasteForm};
use ambre_core::{Commands, StaticKey};
use leptos::prelude::*;

use crate::ui::annotate::{AnnotationIntent, HoveredSuggestion, review_intent};
use crate::ui::commands::{
    CONTENTS_DELETE, CONTENTS_LEVELS, CONTENTS_NUMBERS, COPY, CUT, EXPORT_HTML,
    EXPORT_HTML_REVIEWED, EXPORT_MARKDOWN, EXPORT_ODT, EXPORT_ODT_REVIEWED, EXPORT_PDF,
    EXPORT_WORD, EXPORT_WORD_REVIEWED, FIT_WINDOW, IMPORT, IMPORT_HTML, IMPORT_MARKDOWN,
    IMPORT_ODT, IMPORT_WORD, INSERT_PICTURE, PALETTE, PASTE, PASTE_PLAIN, PICTURE_ALT,
    PICTURE_BESIDE, PICTURE_CAPTION, PICTURE_DELETE, REDO, SAVE_FILE, UNDO, format_step,
    formats_selection, heading_level, mark_key, paragraph_align,
};
use crate::ui::panel;
use crate::ui::review::{ReviewMsg, ReviewState};

/// The rows the find panel opens with under the command `id`.
fn find_mode(id: StaticKey<Commands>) -> Option<ambre_chrome::FindMode> {
    match id {
        crate::ui::commands::FIND => Some(ambre_chrome::FindMode::Find),
        crate::ui::commands::REPLACE => Some(ambre_chrome::FindMode::Replace),
        _ => None,
    }
}

/// The signal Prose's chords act through. `Copy`, so the handler is too.
#[derive(Clone, Copy)]
pub struct ProseHandler {
    /// The find panel of the page.
    pub find: ambre_chrome::FindPort,
    /// The selected text the find panel opens on (`PROSE-UI-594`).
    pub selected_text: RwSignal<Option<String>>,
    /// The formatting or insert id the view drains, shared with the format
    /// bar and the creation bar.
    pub format: RwSignal<Option<StaticKey<Commands>>>,
    /// The suggestion at the caret, as the view last published it.
    pub at_caret: RwSignal<Option<HoveredSuggestion>>,
    /// Where the palette leaves an accept or a reject, which the view
    /// drains as the popover's own (`PROSE-UI-273`).
    pub intent: RwSignal<Option<AnnotationIntent>>,
    /// Whether Page setup... shows the page in the panel (`PROSE-UI-323`).
    pub page_setup: RwSignal<crate::ui::panel::PageSetup>,
    /// Where the palette leaves a style command, which the panel resolves
    /// (`PROSE-STYLE-023`).
    pub style_ask: RwSignal<Option<StaticKey<Commands>>>,
    /// Whether the headings list shows (`PROSE-UI-561`).
    pub headings_list: RwSignal<crate::ui::headings::HeadingsList>,
    /// The Review view, which the panel shows in place of its sections
    /// (`PROSE-UI-663`).
    pub review: RwSignal<ReviewState>,
    /// The page's clock: an import dates a reply the file leaves undated at
    /// the moment the user chose the file.
    pub now: fn() -> ambre_core::Instant<ambre_core::Authored>,
    /// The session's time zone, by its IANA name. A Word import reads a
    /// wall time under its rules, and a Word export writes one under them.
    /// The reader and the writer never guess it from the machine.
    pub zone: fn() -> crate::message::TimeZone,
}

impl ProseHandler {
    /// The handler that acts through `signals`, on the clock `now` and in the
    /// time zone `zone`.
    #[must_use]
    pub fn new(
        signals: super::ProseSignals,
        now: fn() -> ambre_core::Instant<ambre_core::Authored>,
        zone: fn() -> crate::message::TimeZone,
    ) -> Self {
        Self {
            find: signals.find,
            selected_text: signals.selected_text,
            format: signals.format,
            at_caret: signals.at_caret,
            intent: signals.intent,
            page_setup: signals.page_setup,
            style_ask: signals.style_ask,
            headings_list: signals.headings_list,
            review: signals.review,
            now,
            zone,
        }
    }
}

impl ProseHandler {
    /// Show the review, or close it for a command whose answer is in the
    /// sections the review covers. Neither sends anything.
    fn show_review(&self, msg: ReviewMsg) {
        self.review.update(|state| {
            state.update(msg);
        });
    }
}

impl CommandHandler for ProseHandler {
    type Command = ProseCommand;

    fn on_command(&self, id: StaticKey<Commands>) -> Vec<ShellAction<ProseCommand>> {
        let export = |format| ProseCommand::Interop(InteropRequest::Export(format));
        let now = self.now;
        let zone = self.zone;
        let word = |review| {
            export(ExportFormat::Word(WordExport {
                review,
                zone: zone(),
            }))
        };
        let odt = |review| {
            export(ExportFormat::OpenDocument(WordExport {
                review,
                zone: zone(),
            }))
        };
        let pick = |format, accept, unreadable| {
            ShellAction::PickFile(FilePick {
                accept,
                unreadable,
                read: Box::new(move |data| {
                    ProseCommand::Interop(InteropRequest::Import(ProseImport {
                        format,
                        data,
                        now: now(),
                        zone: zone(),
                    }))
                }),
            })
        };
        // A menu entry that formats lands where a control or a chord
        // leaves its id; the view drains it (`CHROME-214`).
        // A command of the creation bar that inserts a block lands there
        // too, and the view resolves it at the caret (`CHROME-254`). The
        // comment of the bar lands there as well, and the view opens its
        // field over a selection alone (`CHROME-180`, `PROSE-UI-282`).
        // Undo and Redo move the caret, so the view holds the typing that
        // follows them (`PROSE-UI-502`).
        // Fit to window and the zoom to the selection from the palette land
        // where their zoom rows leave them (`PROSE-UI-298`, `CHROME-278`).
        if formats_selection(id)
            || crate::ui::table_write::table_command(id).is_some()
            || id == FIT_WINDOW
            || id == crate::ui::commands::FORMATTING_MARKS
            || id == crate::ui::commands::ZOOM_TO_SELECTION
            || crate::ui::slash::inserted(id).is_some()
            || crate::ui::commands::BAND_MENU.contains(&id)
            || crate::ui::commands::BREAK_MENU.contains(&id)
            || matches!(
                id,
                CONTENTS_NUMBERS | CONTENTS_DELETE | PICTURE_BESIDE | PICTURE_DELETE
            )
            || crate::ui::commands::NOTE_MENU.contains(&id)
            || id == crate::ui::commands::FOOTNOTE
            || matches!(
                id,
                crate::ui::commands::INSERT_REFERENCE | crate::ui::commands::INSERT_SIGN
            )
            || crate::ui::toolbar::BarPrompt::of(id).is_some()
            || matches!(id, UNDO | REDO)
        {
            self.format.set(Some(id));
            return Vec::new();
        }
        // Page setup... shows the page in the panel, opened first, and moves
        // no caret, writes nothing and opens no dialog (`PROSE-UI-323`,
        // `PROSE-UI-326`).
        // Export... opens the Ambre menu on its Export submenu, which lists
        // each format (`CHROME-629`).
        if id == crate::ui::commands::EXPORT_MENU {
            ambre_chrome::show_export();
            return Vec::new();
        }
        // A style command opens the panel, which resolves it against the
        // selection and the style it shows (`PROSE-STYLE-023`).
        if crate::ui::commands::STYLE_COMMANDS.contains(&id) {
            self.style_ask.set(Some(id));
            self.show_review(ReviewMsg::Close);
            ambre_chrome::show_section(panel::PARAGRAPH_STYLE);
            return Vec::new();
        }
        // The entry of a block menu goes to its control in the panel
        // (`PROSE-UI-640`, `PROSE-UI-645`).
        let control = match id {
            CONTENTS_LEVELS => Some((panel::CONTENTS, panel::CONTENTS_DEPTH)),
            PICTURE_ALT => Some((panel::PICTURE, panel::PICTURE_ALT)),
            PICTURE_CAPTION => Some((panel::PICTURE, panel::PICTURE_CAPTION)),
            _ => None,
        };
        if let Some((section, property)) = control {
            super::panel_focus::show_control(section, property);
            return Vec::new();
        }
        if let Some(mode) = find_mode(id) {
            self.find.open(mode, self.selected_text.get_untracked());
            return Vec::new();
        }
        // The palette opens the headings list, or goes back into an open one,
        // with the keyboard focus in it (`PROSE-UI-561`).
        if id == crate::ui::commands::HEADINGS {
            self.headings_list
                .set(crate::ui::headings::HeadingsList::Entered);
            return Vec::new();
        }
        if id == crate::ui::commands::PAGE_SETUP {
            self.page_setup.set(crate::ui::panel::PageSetup::Shown);
            self.show_review(ReviewMsg::Close);
            ambre_chrome::show_panel();
            return Vec::new();
        }
        if id == crate::ui::commands::SHOW_REVIEW {
            self.show_review(ReviewMsg::Show);
            ambre_chrome::show_panel();
            return Vec::new();
        }
        // A row of the spelling group hands its pick to the view, which knows
        // the word the menu names (`PROSE-UI-466`).
        if let Some(pick) = crate::ui::commands::SpellingPick::of(id) {
            self.intent.set(Some(AnnotationIntent::Spelling(pick)));
            return Vec::new();
        }
        // The palette rules on the suggestion at the caret, through the path
        // the popover and the panel take. With none, it does nothing.
        if let Some(intent) = review_intent(id, self.at_caret.get_untracked()) {
            self.intent.set(Some(intent));
            return Vec::new();
        }
        let action = match id {
            PALETTE => ShellAction::OpenPalette,
            SAVE_FILE => ShellAction::Send(export(ExportFormat::Ambre)),
            EXPORT_MARKDOWN => ShellAction::Send(export(ExportFormat::Markdown)),
            // The bytes are converted on the client (`PROSE-IO-001`).
            IMPORT_MARKDOWN => pick(
                ImportFormat::Markdown,
                FileAccept::Markdown,
                ambre_commands::tr!("Could not read the Markdown file"),
            ),
            // One picker takes every format, and the bytes name theirs
            // (`CHROME-298`, `CHROME-299`).
            IMPORT => ShellAction::PickFile(FilePick {
                accept: FileAccept::TextDocument,
                unreadable: ambre_commands::tr!("Could not read the file"),
                read: Box::new(move |data| {
                    ProseCommand::Interop(InteropRequest::Import(ProseImport {
                        format: ImportFormat::of(ambre_client_core::interop::sniff(&data)),
                        data,
                        now: now(),
                        zone: zone(),
                    }))
                }),
            }),
            EXPORT_WORD => ShellAction::Send(word(ReviewExport::Omitted)),
            // Publishing the review is an act of its own (`PROSE-IO-081`).
            EXPORT_WORD_REVIEWED => ShellAction::Send(word(ReviewExport::Included)),
            IMPORT_WORD => pick(
                ImportFormat::Word,
                FileAccept::Word,
                ambre_commands::tr!("Could not read the Word file"),
            ),
            EXPORT_ODT => ShellAction::Send(odt(ReviewExport::Omitted)),
            EXPORT_ODT_REVIEWED => ShellAction::Send(odt(ReviewExport::Included)),
            IMPORT_ODT => pick(
                ImportFormat::OpenDocument,
                FileAccept::OpenDocumentText,
                ambre_commands::tr!("Could not read the OpenDocument file"),
            ),
            EXPORT_HTML => ShellAction::Send(export(ExportFormat::Html(ReviewExport::Omitted))),
            EXPORT_HTML_REVIEWED => {
                ShellAction::Send(export(ExportFormat::Html(ReviewExport::Included)))
            }
            // The row asks the language of the file first (`CHROME-303`,
            // `PROSE-IO-130`).
            EXPORT_PDF => ShellAction::AskOptions(crate::ui::commands::pdf_options()),
            IMPORT_HTML => pick(
                ImportFormat::Html,
                FileAccept::Html,
                ambre_commands::tr!("Could not read the HTML document"),
            ),
            // The picture lands after the block the caret sits in, which
            // the Logic thread knows from the caret samples
            // (`PROSE-FEAT-485`).
            INSERT_PICTURE => ShellAction::PickFile(FilePick {
                accept: FileAccept::Picture,
                unreadable: ambre_commands::tr!("Could not read the picture"),
                read: Box::new(|data| ProseCommand::InsertImageFile {
                    parent_id: None,
                    after_id: None,
                    data,
                    alt: ambre_core::Validated::default(),
                }),
            }),
            COPY => ShellAction::Copy(ClipboardWrite::Copy),
            CUT => ShellAction::Copy(ClipboardWrite::Cut),
            PASTE => ShellAction::Paste(PasteForm::Rich),
            PASTE_PLAIN => ShellAction::Paste(PasteForm::Plain),
            _ => return Vec::new(),
        };
        vec![action]
    }

    fn on_key(
        &self,
        id: StaticKey<Commands>,
        target: ambre_chrome::KeyTarget,
    ) -> KeyRoute<ProseCommand> {
        if id == PALETTE {
            return KeyRoute::Run(vec![ShellAction::OpenPalette]);
        }
        // Both find chords open the panel from a field too: the browser would
        // open its own search on `Ctrl+F` (`FIND-020`).
        if let Some(mode) = find_mode(id) {
            self.find.open(mode, self.selected_text.get_untracked());
            return KeyRoute::Run(Vec::new());
        }
        // The second step of Link lands where the control leaves its id.
        // It lands there from a field too, so the palette field the first
        // step focused types no K (`CHROME-575`).
        if id == crate::ui::commands::LINK {
            self.format.set(Some(id));
            return KeyRoute::Run(Vec::new());
        }
        // The chord of Import... opens its picker, as the entry does
        // (`CHROME-304`).
        if id == IMPORT {
            return KeyRoute::Run(self.on_command(id));
        }
        // The chord of Fit to window holds Ctrl, so no text field types it
        // (`CHROME-387`).
        // So does the chord of the formatting marks (`PROSE-UI-440`).
        if id == FIT_WINDOW || id == crate::ui::commands::FORMATTING_MARKS {
            self.format.set(Some(id));
            return KeyRoute::Run(Vec::new());
        }
        // The suggestion-mode chord takes the path of its control and of
        // the palette (`PROSE-UI-276`).
        if let Some(intent) = review_intent(id, self.at_caret.get_untracked()) {
            self.intent.set(Some(intent));
            return KeyRoute::Run(Vec::new());
        }
        // An alignment chord takes the key from the browser wherever the
        // focus sits in the document, a chrome field included. The browser
        // reloads the page on `Ctrl+Shift+R` and opens a console on
        // `Ctrl+Shift+J`. A chrome field has no paragraph, so it aligns
        // nothing (`CHROME-455`, `CHROME-456`).
        // The chords of the format copy, a heading level, a break, a
        // footnote, a move and the case take the key the same way.
        if paragraph_align(id).is_some()
            || format_step(id).is_some()
            || heading_level(id).is_some()
            || crate::ui::commands::move_step(id).is_some()
            || crate::ui::commands::case_step(id).is_some()
            || crate::ui::commands::break_kind(id).is_some()
            || id == crate::ui::commands::FOOTNOTE
        {
            if target == ambre_chrome::KeyTarget::Canvas {
                self.format.set(Some(id));
            }
            return KeyRoute::Run(Vec::new());
        }
        // A chrome text field keeps its own formatting chords.
        if mark_key(id).is_some() {
            if target == ambre_chrome::KeyTarget::TextField {
                return KeyRoute::Yield;
            }
            self.format.set(Some(id));
        }
        KeyRoute::Run(Vec::new())
    }

    fn find(&self) -> Option<ambre_chrome::FindPort> {
        Some(self.find)
    }

    fn on_find(&self, ask: ambre_chrome::FindAsk) -> Option<ProseCommand> {
        if ask == ambre_chrome::FindAsk::Close {
            self.intent.set(Some(AnnotationIntent::CloseFind));
        }
        super::find::command(ask)
    }

    fn sealed_save(
        &self,
        _passphrase: ambre_core::Confidential<ambre_core::Passphrase>,
    ) -> Option<ProseCommand> {
        // Prose declares no sealed save.
        None
    }
}
