//! What a Word paragraph holds inline: runs and their format, fields, breaks,
//! note calls, tracked changes, links, images and the markers of Word ids.

use super::{Block, Paragraph, WordDate};
use ambre_core::{
    FontSize, LinkUrl, Payload, PayloadKind, PrintLength, Pt, Redacted, Rgb, Slant, Strikethrough,
    Underline, Weight,
};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::marker::PhantomData;

/// One piece of a paragraph.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Inline {
    Run(Run),
    Break(BreakKind),
    Tab,
    /// The call of a footnote or an endnote.
    NoteCall(NoteKind, WordId<NoteMarker>),
    /// The start of a comment's anchor. The anchor may end in another
    /// paragraph.
    CommentStart(WordId<CommentMarker>),
    /// The end of a comment's anchor.
    CommentEnd(WordId<CommentMarker>),
    Link(Link),
    Image(Image),
    /// A field the model resolves as it draws: the page number or the page
    /// count, set in the format of its result (`ambre-spec-prose-import-export.md section 3`).
    Field(Field),
}

/// A field the model holds, with the value it showed when the file was
/// written: a reader that cannot resolve it draws that value.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Field {
    pub kind: FieldKind,
    pub format: RunFormat,
    pub shown: String,
}

impl fmt::Debug for Field {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Field")
            .field("kind", &self.kind)
            .field("format", &self.format)
            .field("shown", &Redacted::new(&self.shown))
            .finish()
    }
}

/// What a field the model holds shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FieldKind {
    /// The number of the page it is drawn on: `PAGE`.
    Page,
    /// The number of pages of the document: `NUMPAGES`.
    Pages,
}

impl FieldKind {
    /// The field an instruction names, from its first word, or `None` for
    /// one the model does not hold.
    #[must_use]
    pub fn of_instruction(instruction: &str) -> Option<Self> {
        match instruction.split_whitespace().next()? {
            word if word.eq_ignore_ascii_case("PAGE") => Some(Self::Page),
            word if word.eq_ignore_ascii_case("NUMPAGES") => Some(Self::Pages),
            _ => None,
        }
    }

    /// The instruction a writer writes.
    #[must_use]
    pub const fn instruction(self) -> &'static str {
        match self {
            Self::Page => "PAGE",
            Self::Pages => "NUMPAGES",
        }
    }
}

/// What a break ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BreakKind {
    Line,
    Page,
    Column,
}

/// Which kind of note a call names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoteKind {
    Footnote,
    Endnote,
}

/// A run of text with one format and one revision.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Run {
    pub text: String,
    pub format: RunFormat,
    /// The `w:styleId` of the run's character style, as the file names it.
    pub style: Option<Redacted<String>>,
    /// The tracked change the run belongs to.
    pub revision: Option<Revision>,
}

impl Run {
    /// A run of plain text, settled and with no format.
    #[must_use]
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }
}

impl fmt::Debug for Run {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Run")
            .field("text", &Redacted::new(&self.text))
            .field("format", &self.format)
            .field("style", &self.style)
            .field("revision", &self.revision)
            .finish()
    }
}

/// The look of a run.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RunFormat {
    /// Bold, regular, or `None` when the run says nothing and takes the
    /// weight of its style. A regular weight turns off a bold style
    /// (`ambre-spec-prose-import-export.md section 3`).
    pub bold: Option<Weight>,
    pub italic: Slant,
    pub underline: Underline,
    pub strike: Strikethrough,
    /// Capitals drawn over the text as typed: `w:caps`.
    pub casing: ambre_core::Casing,
    pub position: VerticalPosition,
    pub size: Option<FontSize>,
    pub color: Option<Rgb>,
    /// The fill behind the text: a highlight or a shading.
    pub fill: Option<Rgb>,
    /// The family the run names, as the file spells it.
    pub font: Option<String>,
}

impl fmt::Debug for RunFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RunFormat")
            .field("bold", &self.bold)
            .field("italic", &self.italic)
            .field("underline", &self.underline)
            .field("strike", &self.strike)
            .field("casing", &self.casing)
            .field("position", &self.position)
            .field("size", &self.size)
            .field("color", &self.color)
            .field("fill", &self.fill)
            .field("font", &self.font.as_ref().map(Redacted::new))
            .finish()
    }
}

/// Where a run sits against the baseline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VerticalPosition {
    #[default]
    Baseline,
    Superscript,
    Subscript,
}

/// A tracked change: what it does, who made it and when.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Revision {
    pub kind: RevisionKind,
    pub id: WordId<RevisionMarker>,
    /// The author's name, as the file spells it.
    pub author: String,
    pub date: Option<WordDate>,
}

impl fmt::Debug for Revision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Revision")
            .field("kind", &self.kind)
            .field("id", &self.id)
            .field("author", &Redacted::new(&self.author))
            .field("date", &self.date)
            .finish()
    }
}

/// Whether a tracked change adds its runs or removes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RevisionKind {
    Insertion,
    Deletion,
}

/// A hyperlink: its target and the runs it shows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Link {
    pub target: LinkTarget,
    pub runs: Vec<Run>,
}

/// Where a hyperlink leads.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LinkTarget {
    /// An address outside the document. The reader keeps it and fetches
    /// nothing.
    External(LinkUrl),
    /// A bookmark inside the document, by name.
    Anchor(String),
}

impl fmt::Debug for LinkTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::External(url) => f.debug_tuple("External").field(url).finish(),
            Self::Anchor(name) => f.debug_tuple("Anchor").field(&Redacted::new(name)).finish(),
        }
    }
}

/// A picture in the text, with its bytes.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Image {
    /// The alternative text.
    pub description: ambre_core::Validated<ambre_core::AltText>,
    pub width: PrintLength<Pt>,
    pub height: PrintLength<Pt>,
    pub format: ImageFormat,
    pub bytes: Payload<ImageBytes>,
}

impl fmt::Debug for Image {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Image")
            .field("description", &self.description)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("format", &self.format)
            .field("bytes", &self.bytes)
            .finish()
    }
}

/// The bytes of a picture part. `Payload<ImageBytes>`.
pub enum ImageBytes {}

impl PayloadKind for ImageBytes {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ImageBytes");
}

/// A picture a package carries is the plaintext the media flow stores, and
/// the bytes it answers are the picture an export writes back.
impl ambre_core::Becomes<ambre_core::MediaBytes> for ImageBytes {}
impl ambre_core::Becomes<ImageBytes> for ambre_core::MediaBytes {}

/// The encoding of a picture part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImageFormat {
    Png,
    Jpeg,
    Gif,
    Bmp,
    Tiff,
    Svg,
}

impl ImageFormat {
    /// The extension of the part's name.
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpeg",
            Self::Gif => "gif",
            Self::Bmp => "bmp",
            Self::Tiff => "tiff",
            Self::Svg => "svg",
        }
    }

    /// The media type `[Content_Types].xml` gives the extension.
    #[must_use]
    pub const fn media_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Gif => "image/gif",
            Self::Bmp => "image/bmp",
            Self::Tiff => "image/tiff",
            Self::Svg => "image/svg+xml",
        }
    }

    /// The format an extension names, in any case.
    #[must_use]
    pub fn from_extension(extension: &str) -> Option<Self> {
        match extension.to_ascii_lowercase().as_str() {
            "png" => Some(Self::Png),
            "jpg" | "jpeg" | "jpe" => Some(Self::Jpeg),
            "gif" => Some(Self::Gif),
            "bmp" => Some(Self::Bmp),
            "tif" | "tiff" => Some(Self::Tiff),
            "svg" => Some(Self::Svg),
            _ => None,
        }
    }
}

/// A footnote or an endnote body. A call names it by its id.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub id: WordId<NoteMarker>,
    pub blocks: Vec<Block>,
}

/// A comment: who wrote it, when, its body, its parent and its state.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Comment {
    pub id: WordId<CommentMarker>,
    /// The author's name, as the file spells it.
    pub author: String,
    pub date: Option<WordDate>,
    pub paragraphs: Vec<Paragraph>,
    /// The comment this one answers. A comment with none opens a thread.
    pub parent: Option<WordId<CommentMarker>>,
    pub state: CommentState,
}

impl fmt::Debug for Comment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Comment")
            .field("id", &self.id)
            .field("author", &Redacted::new(&self.author))
            .field("date", &self.date)
            .field("paragraphs", &self.paragraphs)
            .field("parent", &self.parent)
            .field("state", &self.state)
            .finish()
    }
}

/// Whether a comment's thread awaits an answer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CommentState {
    #[default]
    Open,
    Resolved,
}

/// A decimal id of WordprocessingML, `ST_DecimalNumber`: the `w:id` that
/// pairs a comment with its markers, a note with its call, and names a
/// tracked change. The marker says which of the four it pairs.
///
/// The file fixes the meaning and the width, so the value is no count and no
/// order: it only matches. The writer numbers every id again, in the order of
/// the model (`WordDocument::renumbered`).
pub struct WordId<K>(u32, PhantomData<fn() -> K>);

impl<K> WordId<K> {
    /// The id the file spells as `value`.
    #[must_use]
    pub const fn new(value: u32) -> Self {
        Self(value, PhantomData)
    }

    /// The number the file spells.
    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }

    /// The same number under the marker `J`. A file numbers its comments
    /// and its tracked changes in one space of ids. So the first id of one
    /// kind can follow the last of the other.
    #[must_use]
    pub const fn shared_with<J>(self) -> WordId<J> {
        WordId::new(self.0)
    }
}

impl<K> Clone for WordId<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for WordId<K> {}

impl<K> PartialEq for WordId<K> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<K> Eq for WordId<K> {}

impl<K> PartialOrd for WordId<K> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl<K> Ord for WordId<K> {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.cmp(&other.0)
    }
}

impl<K> std::hash::Hash for WordId<K> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

impl<K> fmt::Debug for WordId<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "WordId({})", self.0)
    }
}

impl<K> Serialize for WordId<K> {
    fn serialize<S: serde::Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(out)
    }
}

impl<'de, K> Deserialize<'de> for WordId<K> {
    fn deserialize<D: serde::Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        u32::deserialize(input).map(Self::new)
    }
}

/// The marker of a comment's id.
pub enum CommentMarker {}

/// The marker of a footnote's or an endnote's id.
pub enum NoteMarker {}

/// The marker of a tracked change's id.
pub enum RevisionMarker {}

/// The marker of a list's id, the `w:numId` of its paragraphs.
pub enum ListInstance {}
