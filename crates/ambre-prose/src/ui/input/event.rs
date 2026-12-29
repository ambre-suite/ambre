//! What the host hands the view: a key, a text, a press or a control.

use crate::message::ProseCommand;
use ambre_commands::{ClipboardWrite, ModifierKeys};
use ambre_core::Flags;
use ambre_core::index::Pos;
use ambre_core::{Instant, PageLoad};
use ambre_core::{Point, Px, View};

use super::ProseKey;

/// One input, as the host hands it over. Points are pixels of the view, from
/// the canvas's corner.
///
/// The text an input carries is the user's, so `Debug` prints its length
/// alone.
#[derive(Clone, PartialEq)]
pub enum ProseInput {
    Key {
        key: ProseKey,
        mods: Flags<ModifierKeys>,
    },
    /// Committed text: typing, dictation, a plain paste.
    Text(String),
    Press {
        at: Point<Px<View>>,
        /// The modifiers held. A press with the primary one on a link follows
        /// the link (`PROSE-UI-71`); one with Shift extends the selection.
        mods: Flags<ModifierKeys>,
        now: Instant<PageLoad>,
    },
    /// A finger tap. A touch screen has no modifier, so the tap places the
    /// caret as a plain press does. On a cross reference or a contents entry
    /// it also shows the Go chip (`PROSE-UI-364`, `PROSE-UI-365`).
    Tap {
        at: Point<Px<View>>,
        now: Instant<PageLoad>,
    },
    Drag {
        at: Point<Px<View>>,
    },
    Release,
    /// Text dropped into the page at a point: one insertion there
    /// (`PROSE-UI-204`).
    Drop {
        at: Point<Px<View>>,
        text: String,
    },
    /// An item of the slash menu picked with the pointer, by its place in
    /// the filtered list.
    SlashPick(Pos<crate::ui::slash::SlashChoice>),
    /// A press of the size picker of a table. It takes the input path, so
    /// the letters typed after it wait for the first cell (`PROSE-UI-500`).
    TablePick(crate::ui::table_picker::TablePick),
    /// A press of the picker of a cross reference. It writes at the caret, so
    /// it waits its turn.
    RefPick(crate::ui::references::RefPick),
    /// A press of the picker of a special character. It writes at the caret,
    /// so it waits its turn.
    SignPick(crate::ui::sign_picker::SignPick),
    /// A formatting id a control, a menu or the palette left. It resolves at
    /// the caret once its turn comes (`PROSE-UI-502`).
    Format(ambre_core::StaticKey<ambre_core::Commands>),
    /// A heading pressed in the headings list. It moves the caret, so it waits
    /// its turn (`PROSE-UI-557`).
    Heading(crate::message::BlockId),
    /// A control of the bands: a side, a field, an alignment or the way back.
    /// It resolves at the caret, so it waits its turn.
    Band(crate::ui::band::BandPick),
    /// A command a control built already, over the scope of its press.
    Command(Box<ProseCommand>),
    /// The input method's text in progress, replacing the previous one. It
    /// is drawn and never sent (`PROSE-UI-142`).
    Compose(String),
    /// The input method committed its text: one insertion at the caret
    /// (`PROSE-UI-29`).
    ComposeEnd(String),
    /// Copy the selection, and delete it after for a cut
    /// (`PROSE-UI-44`).
    Copy(ClipboardWrite),
    /// Paste over the selection or at the caret: this application's own
    /// bytes when there are any, the plain text otherwise (`PROSE-UI-42`).
    Paste {
        text: String,
        html: Option<String>,
        rich: Option<ambre_core::Payload<ambre_core::ClipboardBytes>>,
    },
}

impl std::fmt::Debug for ProseInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use ambre_core::Redacted;
        match self {
            Self::Key { key, mods } => f
                .debug_struct("Key")
                .field("key", key)
                .field("mods", mods)
                .finish(),
            Self::Text(text) => f.debug_tuple("Text").field(&Redacted::new(text)).finish(),
            Self::Press { at, mods, now } => f
                .debug_struct("Press")
                .field("at", at)
                .field("mods", mods)
                .field("now", now)
                .finish(),
            Self::Tap { at, now } => f
                .debug_struct("Tap")
                .field("at", at)
                .field("now", now)
                .finish(),
            Self::Drag { at } => f.debug_struct("Drag").field("at", at).finish(),
            Self::Release => f.write_str("Release"),
            Self::Drop { at, text } => f
                .debug_struct("Drop")
                .field("at", at)
                .field("text", &Redacted::new(text))
                .finish(),
            Self::SlashPick(choice) => f.debug_tuple("SlashPick").field(choice).finish(),
            Self::TablePick(pick) => f.debug_tuple("TablePick").field(pick).finish(),
            Self::RefPick(pick) => f.debug_tuple("RefPick").field(pick).finish(),
            Self::SignPick(pick) => f.debug_tuple("SignPick").field(pick).finish(),
            Self::Format(id) => f.debug_tuple("Format").field(id).finish(),
            Self::Heading(heading) => f.debug_tuple("Heading").field(heading).finish(),
            Self::Band(pick) => f.debug_tuple("Band").field(pick).finish(),
            Self::Command(command) => f.debug_tuple("Command").field(command).finish(),
            Self::Compose(text) => f
                .debug_tuple("Compose")
                .field(&Redacted::new(text))
                .finish(),
            Self::ComposeEnd(text) => f
                .debug_tuple("ComposeEnd")
                .field(&Redacted::new(text))
                .finish(),
            Self::Copy(write) => f.debug_tuple("Copy").field(write).finish(),
            Self::Paste { text, html, rich } => f
                .debug_struct("Paste")
                .field("text", &Redacted::new(text))
                .field("html", &html.as_ref().map(Redacted::new))
                .field("rich", rich)
                .finish(),
        }
    }
}
