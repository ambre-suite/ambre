// ambre-chrome/src/handler.rs
// ============================================================================
// What an application hands the shell for its commands (`ARCH-018`).
//
// The shell resolves a click, a menu entry or a chord to a `StaticKey<Commands>`. What
// that id means belongs to the application that declared it. So the shell asks
// the application's handler, and performs only what the answer names. That is
// a command for the routed document, a shell overlay, the clipboard or a file
// picker. The handler opens its own panels itself, through its own
// signals.
//
// The command type stays generic: this crate depends on no bus crate
// (`SCHEMA-002`). Each application answers in its own command, and the launcher
// maps the answer into the Logic runtime's sum (`BUS-032`).
// ============================================================================

use ambre_commands::{CallVerb, ClipboardWrite, PasteForm};
use ambre_core::{Commands, StaticKey};

/// One thing a command asks of the shell, once its application has decided.
pub enum ShellAction<C> {
    /// Send this command to the routed document. Dropped when no document is
    /// open, since nothing could receive it.
    Send(C),
    /// Open the command palette, the shell's overlay.
    OpenPalette,
    /// Open the passphrase prompt of a sealed `.ambre` file. The prompt is the
    /// shell's, and the handler's `sealed_save` builds the command it ends in
    /// (`DOCFILE-015`).
    OpenSealedSave,
    /// Copy, or cut, the current selection through the browser.
    Copy(ClipboardWrite),
    /// Put this text on the system clipboard: the copy of something the page
    /// paints, which holds no browser selection.
    CopyText(String),
    /// Paste the system clipboard into the routed document, with its
    /// formatting or as plain text.
    Paste(PasteForm),
    /// Ask the server for the documents this user may open again. A chooser
    /// that offers them must not trust an older list.
    RefreshDocuments,
    /// Let the user pick a file, and send the command its bytes become.
    PickFile(FilePick<C>),
    /// Ask the options of an export in the shell's dialog, and send the
    /// command the answers become on Export (`CHROME-303`).
    AskOptions(ambre_commands::options::OptionsAsk<C>),
    /// Join this call of this channel (the Murmure calls spec). The page holds the microphone
    /// and the peer connection of a call, so the shell joins it.
    JoinCall {
        call: ambre_core::id::Id<ambre_core::id::Call>,
        channel: ambre_core::id::Id<ambre_core::id::Channel>,
    },
    /// Perform this verb on the call of the page. The palette reaches it as the icons of the
    /// call controls do, and the page holds the call (the Murmure calls spec).
    Call(CallVerb),
}

impl<C: 'static> ShellAction<C> {
    /// The same action, its command passed through `f`. The launcher embeds an
    /// application's command into the sum the Logic thread takes with it.
    #[must_use]
    pub fn map<D: 'static>(self, f: fn(C) -> D) -> ShellAction<D> {
        match self {
            Self::Send(command) => ShellAction::Send(f(command)),
            Self::OpenPalette => ShellAction::OpenPalette,
            Self::OpenSealedSave => ShellAction::OpenSealedSave,
            Self::Copy(write) => ShellAction::Copy(write),
            Self::CopyText(text) => ShellAction::CopyText(text),
            Self::Paste(form) => ShellAction::Paste(form),
            Self::RefreshDocuments => ShellAction::RefreshDocuments,
            Self::PickFile(pick) => ShellAction::PickFile(pick.map(f)),
            Self::AskOptions(ask) => ShellAction::AskOptions(ask.map(f)),
            Self::JoinCall { call, channel } => ShellAction::JoinCall { call, channel },
            Self::Call(verb) => ShellAction::Call(verb),
        }
    }
}

/// A file picker the shell opens on an application's behalf.
pub struct FilePick<C> {
    /// What the application reads, the picker's `accept` attribute.
    pub accept: FileAccept,
    /// What the user reads when the browser could not read the file.
    pub unreadable: &'static str,
    /// The command the file's bytes become.
    pub read: Box<dyn Fn(ambre_core::Payload<ambre_client_core::FileBytes>) -> C>,
}

impl<C: 'static> FilePick<C> {
    /// The same picker, the command its bytes become passed through `f`.
    #[must_use]
    pub fn map<D: 'static>(self, f: fn(C) -> D) -> FilePick<D> {
        let read = self.read;
        FilePick {
            accept: self.accept,
            unreadable: self.unreadable,
            read: Box::new(move |bytes| f(read(bytes))),
        }
    }
}

/// The kinds of file a picker offers. Each names the extensions and media
/// types the browser filters on, so an application picks a kind and never
/// spells the filter itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileAccept {
    /// A whole `.ambre` container.
    Ambre,
    /// A Markdown text file.
    Markdown,
    /// A comma-separated values file.
    Csv,
    /// A Word document, macro-enabled and template packages included.
    Word,
    /// An Excel workbook.
    Excel,
    /// An OpenDocument spreadsheet.
    OpenDocumentSpreadsheet,
    /// An OpenDocument text.
    OpenDocumentText,
    /// An HTML document.
    Html,
    /// A picture this client decodes: PNG or JPEG.
    Picture,
    /// Every text document Prose reads: Markdown, Word, OpenDocument text and
    /// HTML, for the one picker of Import... (`CHROME-298`).
    TextDocument,
    /// Every sheet Trame reads: CSV, Excel and OpenDocument spreadsheet, for
    /// the one picker of Import... (`CHROME-298`).
    Spreadsheet,
}

impl FileAccept {
    /// The picker's `accept` attribute, for the call into the DOM.
    #[must_use]
    pub const fn as_attr(self) -> &'static str {
        match self {
            Self::Ambre => ".ambre",
            Self::Markdown => ".md,.markdown,text/markdown",
            Self::Csv => ".csv,text/csv",
            Self::Word => {
                ".docx,.docm,.dotx,application/vnd.openxmlformats-officedocument.wordprocessingml.document"
            }
            Self::Excel => {
                ".xlsx,.xlsm,application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
            }
            Self::OpenDocumentSpreadsheet => ".ods,application/vnd.oasis.opendocument.spreadsheet",
            Self::OpenDocumentText => ".odt,application/vnd.oasis.opendocument.text",
            Self::Html => ".html,.htm,text/html",
            Self::Picture => ".png,.jpg,.jpeg,image/png,image/jpeg",
            Self::TextDocument => concat!(
                ".md,.markdown,text/markdown,",
                ".docx,.docm,.dotx,application/vnd.openxmlformats-officedocument.wordprocessingml.document,",
                ".odt,application/vnd.oasis.opendocument.text,",
                ".html,.htm,text/html"
            ),
            Self::Spreadsheet => concat!(
                ".csv,text/csv,",
                ".xlsx,.xlsm,application/vnd.openxmlformats-officedocument.spreadsheetml.sheet,",
                ".ods,application/vnd.oasis.opendocument.spreadsheet"
            ),
        }
    }
}

/// Where a chord's key went: the page's canvas, or a text field that keeps
/// the chords it needs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeyTarget {
    #[default]
    Canvas,
    TextField,
}

/// What a chord resolved in the keymap does.
pub enum KeyRoute<C> {
    /// Leave the key to the focused field: its default stays.
    Yield,
    /// Prevent the key's default, then perform these, possibly none. An empty
    /// list leaves the key to the canvas listener alone.
    Run(Vec<ShellAction<C>>),
}

impl<C: 'static> KeyRoute<C> {
    /// The same route, each action's command passed through `f`.
    #[must_use]
    pub fn map<D: 'static>(self, f: fn(C) -> D) -> KeyRoute<D> {
        match self {
            Self::Yield => KeyRoute::Yield,
            Self::Run(actions) => {
                KeyRoute::Run(actions.into_iter().map(|action| action.map(f)).collect())
            }
        }
    }
}

/// An application's half of the command path (`ARCH-018`). The shell routes
/// every id the application declared here, and never matches on what one
/// means.
pub trait CommandHandler {
    /// The command an application sends its Logic half.
    type Command;

    /// What the command `id` asks of the shell. The handler opens its own
    /// panels before it returns.
    fn on_command(&self, id: StaticKey<Commands>) -> Vec<ShellAction<Self::Command>>;

    /// What a chord resolving to `id` does. `target` says whether the key
    /// went to a text field, which keeps a chord the field needs.
    fn on_key(&self, id: StaticKey<Commands>, target: KeyTarget) -> KeyRoute<Self::Command>;

    /// The command a sealed save ends in, once the prompt holds a passphrase.
    /// `None` for an application with no sealed file.
    fn sealed_save(
        &self,
        passphrase: ambre_core::Confidential<ambre_core::Passphrase>,
    ) -> Option<Self::Command>;
}

#[cfg(test)]
mod tests {
    use super::FileAccept;

    /// The parts of an `accept` attribute, in order.
    fn parts(accept: FileAccept) -> Vec<&'static str> {
        accept.as_attr().split(',').collect()
    }

    /// `CHROME-298`: the one picker of each application offers every format
    /// the application reads, and no other.
    #[test]
    fn the_one_picker_offers_every_format_its_application_reads() {
        let union = |kinds: &[FileAccept]| -> Vec<&'static str> {
            kinds.iter().flat_map(|k| parts(*k)).collect()
        };
        assert_eq!(
            parts(FileAccept::TextDocument),
            union(&[
                FileAccept::Markdown,
                FileAccept::Word,
                FileAccept::OpenDocumentText,
                FileAccept::Html
            ])
        );
        assert_eq!(
            parts(FileAccept::Spreadsheet),
            union(&[
                FileAccept::Csv,
                FileAccept::Excel,
                FileAccept::OpenDocumentSpreadsheet
            ])
        );
    }
}
