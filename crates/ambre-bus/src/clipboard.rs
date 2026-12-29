//! The clipboard transport every application shares, and its ownership token
//! (`UI-THREAD-007`).

use ambre_client_core::FileBytes;
use ambre_core::Payload;

/// App-agnostic clipboard transport carried across the host <-> view seam and, serialized,
/// across the OS clipboard. `text` is the `text/plain` mirror for cross-app paste. `ambre`
/// is the opaque, app-specific payload (postcard of the active app's typed clipboard
/// payload) under the private `application/x-ambre` MIME type. Each app (de)serializes its
/// own payload behind these bytes; a cross-app paste falls back to `text` when the bytes
/// fail to decode.
#[derive(Clone, Default, PartialEq)]
pub struct ClipboardBlob {
    pub text: String,
    /// The `text/html` half, for an application that reads formatting but
    /// not Ambre's own bytes. `None` when the active app writes none.
    pub html: Option<String>,
    pub ambre: Option<ambre_core::Payload<ambre_core::ClipboardBytes>>,
    /// [`PasteForm::Plain`] when the user asked for the plain text alone: a
    /// view ignores every richer half, and the copy it kept in memory too.
    ///
    /// [`PasteForm::Plain`]: ambre_core::PasteForm::Plain
    pub form: ambre_core::PasteForm,
}

// The two text halves are the author's: a log carries their length alone.
impl std::fmt::Debug for ClipboardBlob {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClipboardBlob")
            .field("text", &ambre_core::RedactedChars::of(&self.text))
            .field(
                "html",
                &self.html.as_deref().map(ambre_core::RedactedChars::of),
            )
            .field("ambre", &self.ambre)
            .field("form", &self.form)
            .finish()
    }
}

/// Whose copy the clipboard holds when a paste reads it. The ownership token
/// decides, never the text (`UI-THREAD-007`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum PasteSource {
    /// Another tab or another program wrote the clipboard last.
    #[default]
    Foreign,
    /// This tab wrote the clipboard last, so the view's kept copy is the same.
    Own,
}

/// What a view inserts of a paste now.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum PasteIntake {
    /// The richest format the clipboard holds.
    #[default]
    Richest,
    /// The richest format, but for a picture: the grid of a sheet holds none.
    NoPicture,
    /// The text mirror, whatever else the clipboard holds: a text editor is
    /// open.
    TextAlone,
    /// The text mirror, or the files where no text comes with them: the
    /// composer of a message attaches what it is given.
    TextOrFiles,
}

impl ClipboardBlob {
    /// The blob a paste inserts: the copy the view kept in memory, or what
    /// the browser read. A plain paste takes the read, whose richer halves the
    /// host already dropped. Otherwise the kept copy wins only while the
    /// clipboard carries this tab's ownership token. A text match never
    /// decides: two tabs holding the same text are two copies
    /// (`UI-THREAD-007`).
    #[must_use]
    pub fn source<'a>(kept: Option<&'a Self>, read: &'a Self, source: PasteSource) -> &'a Self {
        if read.form == ambre_core::PasteForm::Plain {
            return read;
        }
        match (kept, source) {
            (Some(kept), PasteSource::Own) => kept,
            _ => read,
        }
    }

    /// Prefix `html` with the ownership token, for a browser that refuses the
    /// `web ` types and so keeps no token of its own (`UI-THREAD-057`). A
    /// comment, so another editor renders nothing of it.
    #[must_use]
    pub fn mark_html(html: &str, token: &ClipToken) -> String {
        let token = token.as_str();
        format!("{HTML_TOKEN_OPEN}{token}{HTML_TOKEN_CLOSE}{html}")
    }

    /// The ownership token [`Self::mark_html`] left in `html`, wherever the
    /// browser moved the comment. An empty comment carries none.
    #[must_use]
    pub fn html_token(html: &str) -> Option<ClipToken> {
        let start = html.find(HTML_TOKEN_OPEN)? + HTML_TOKEN_OPEN.len();
        let rest = html.get(start..)?;
        ClipToken::new(rest.get(..rest.find(HTML_TOKEN_CLOSE)?)?.to_owned())
    }
}

/// The family of the token a copy command carries and its answer echoes.
pub enum CopyRequest {}

impl crate::token::TokenKind for CopyRequest {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("CopyRequest");
}

/// The token that names one copy a view asked the Logic thread for.
pub type CopyTicket = crate::token::Token<CopyRequest>;

/// Which answer of one copy the host publishes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CopyTurn {
    /// The first: it replaces whatever the clipboard held.
    #[default]
    First,
    /// A later one, which completes the first (`UI-THREAD-088`).
    Completed,
}

/// Where a picture goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureTarget {
    /// The copy the view asked for. The browser waits for its bytes.
    Clipboard(CopyTicket),
    /// A file of its own.
    File,
}

/// One step of a copy whose picture is still to draw, in the order the host
/// takes them (`UI-THREAD-095`).
#[derive(Clone, Debug)]
pub enum PictureStep {
    /// The user asked. The host opens the clipboard now, inside the gesture.
    Asked(CopyTicket),
    /// The PNG of that copy, or `None` when it cannot be drawn. The view told
    /// the user why.
    Answered(CopyTicket, Option<Payload<FileBytes>>),
}

/// The copies of one view: the last one it asked for, and the last one
/// answered.
///
/// An answer settles the copy that asked for it and no other
/// (`UI-THREAD-087`). An answer that never comes blocks nothing: the next
/// copy has a ticket of its own.
#[derive(Clone, Debug, Default)]
pub struct KeptCopy {
    asked: Option<CopyTicket>,
    /// The last copy, for a full-fidelity paste into the same tab.
    kept: Option<ClipboardBlob>,
    /// The same copy, until the host mirrors it to the system clipboard.
    unpublished: Option<ClipboardBlob>,
    /// The copy of the last blob published, and which answer of it that was.
    published: Option<(CopyTicket, CopyTurn)>,
}

impl KeptCopy {
    /// The ticket the next copy command carries.
    #[must_use]
    pub fn ticket(&self) -> CopyTicket {
        self.asked.map_or(CopyTicket::FIRST, CopyTicket::next)
    }

    /// The copy command of `ticket` left. An answer to an earlier one is
    /// stale from now on.
    pub fn asked(&mut self, ticket: CopyTicket) {
        self.asked = Some(ticket);
    }

    /// Keep the answer to the copy of `ticket`, when it is the last one asked.
    pub fn answered(&mut self, ticket: CopyTicket, blob: ClipboardBlob) {
        if self.asked == Some(ticket) {
            self.kept = Some(blob.clone());
            self.unpublished = Some(blob);
        }
    }

    /// The last copy answered.
    #[must_use]
    pub const fn kept(&self) -> Option<&ClipboardBlob> {
        self.kept.as_ref()
    }

    /// The last copy answered, once, for the host to publish.
    pub fn publish(&mut self) -> Option<ClipboardBlob> {
        let blob = self.unpublished.take()?;
        self.published = self.asked.map(|asked| {
            let again = self.published.is_some_and(|(ticket, _)| ticket == asked);
            let turn = if again {
                CopyTurn::Completed
            } else {
                CopyTurn::First
            };
            (asked, turn)
        });
        Some(blob)
    }

    /// Which answer of its copy the last blob published was.
    #[must_use]
    pub fn turn(&self) -> CopyTurn {
        self.published.map_or(CopyTurn::First, |(_, turn)| turn)
    }
}

/// This tab's clipboard ownership token (`UI-THREAD-007`): written beside a
/// copy, and read back to know a paste is of this tab's own copy. A distinct
/// type, so a text the clipboard carries never stands for it. It is never
/// empty, so an empty read never matches it: a paste compares two tokens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipToken(String);

impl ClipToken {
    /// A token the clipboard carried, or `None` when it is empty.
    #[must_use]
    pub fn new(text: String) -> Option<Self> {
        (!text.is_empty()).then_some(Self(text))
    }

    /// The token a tab draws for one copy, from 128 bits of a secure
    /// source (`UI-THREAD-007`). A page the user pastes into reads it, so a
    /// copy draws a new one and a token read once never matches again.
    #[must_use]
    pub fn draw(random: [u8; 16]) -> Self {
        Self(format!("ambre-{:032x}", u128::from_be_bytes(random)))
    }

    /// The token, as the clipboard carries it.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

const HTML_TOKEN_OPEN: &str = "<!--ambre-token:";
const HTML_TOKEN_CLOSE: &str = "-->";

/// What a `copy`/`cut` on the focused view resolves to synchronously, inside the
/// native clipboard event (`trame-clipboard`). The authoritative payload
/// is built asynchronously on the Logic thread, so the sync event only decides
/// how the host should treat the browser default:
/// - `Nothing` -- nothing selected; let the browser default proceed.
/// - `Text` -- a synchronous in-cell / inline text selection the view already
///   holds; the host `setData`s it and prevents the default.
/// - `Deferred` -- the view emitted the authoritative copy command to Logic. The
///   host prevents the default, so the browser does not clobber the OS clipboard
///   with empty content. One frame later it drains
///   [`poll_clipboard`](crate::ClipboardBlob) into the async clipboard write.
#[derive(Clone, PartialEq)]
pub enum CopyOutcome {
    Nothing,
    Text(String),
    /// The same with its formatting, which the event carries too.
    Rich(Box<ClipboardBlob>),
    Deferred,
}

// The selected text is the author's: a log carries its length alone.
impl std::fmt::Debug for CopyOutcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Nothing => f.write_str("Nothing"),
            Self::Text(text) => f
                .debug_tuple("Text")
                .field(&ambre_core::RedactedChars::of(text))
                .finish(),
            Self::Rich(blob) => f.debug_tuple("Rich").field(blob).finish(),
            Self::Deferred => f.write_str("Deferred"),
        }
    }
}
