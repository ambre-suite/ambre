//! The model of a Word document, as the format holds it
//! (`ambre-spec-prose-import-export.md section 3`).
//!
//! The model names the constructs of WordprocessingML that the codec reads
//! and writes, and nothing of Prose. A Word comment anchors on two markers
//! that may sit in two paragraphs, so the model keeps the two markers. A
//! tracked change wraps runs, so a run carries its revision. The mapping to
//! an application's form lives with that application.
//!
//! Every text a person wrote is content. So `Debug` prints its length alone,
//! through `Redacted`, and a log carries none of it (`INTEROP-004`).

use std::fmt;

use ambre_core::{
    Authored, Bounded, Bounds, FontSize, Instant, LinkUrl, Payload, PayloadKind, PrintLength, Pt,
    Redacted, Refusal, Rgb, Saturates, Slant, Strikethrough, Underline, Weight,
};
use serde::{Deserialize, Serialize};

pub use crate::word_id::{CommentMarker, ListInstance, NoteMarker, RevisionMarker, WordId};
pub use crate::word_style::{
    KeepLines, KeepNext, LineSpacing, ParagraphFormat, WidowControl, WordStyle, WordStyleKind,
};
pub use crate::word_table::{
    CellBorder, GridSpan, RowRole, RowSplit, Table, TableCell, TableRow, TableRules, VerticalMerge,
};

/// The date of a comment or a tracked change. Word writes `w:date` as the
/// author's wall time with a `Z` it does not mean, so that text alone names
/// no instant. Word since 2023 writes the true instant beside it, in
/// `w16du:dateUtc`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WordDate {
    /// `w:date` alone: a wall time with no zone known, held as if it were
    /// UTC. A reader turns it into an instant with a zone of its choosing.
    Floating(Instant<Authored>),
    /// The true instant of `w16du:dateUtc`, and the wall time `w:date` spells.
    Zoned {
        utc: Instant<Authored>,
        wall: Instant<Authored>,
    },
}

/// A whole Word document: its body, its notes, its comments and its page.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WordDocument {
    /// The title of `docProps/core.xml`.
    pub title: Option<String>,
    /// The page of the first section. A later section is approximated as the
    /// first one, and the reader reports it.
    pub page: Option<PageSetup>,
    pub body: Vec<Block>,
    /// The default header of the first section.
    pub header: Option<Vec<Block>>,
    /// The default footer of the first section.
    pub footer: Option<Vec<Block>>,
    pub footnotes: Vec<Note>,
    pub endnotes: Vec<Note>,
    /// Every comment, a reply included. A reply names its parent.
    pub comments: Vec<Comment>,
    /// The paragraph and character styles of `styles.xml`, in the order of
    /// the file. A table or a numbering style is left out.
    pub styles: Vec<WordStyle>,
    /// The run format of `w:docDefaults`, which every run starts from.
    pub default_run: RunFormat,
    /// The paragraph format of `w:docDefaults`.
    pub default_paragraph: ParagraphFormat,
}

impl fmt::Debug for WordDocument {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WordDocument")
            .field("title", &self.title.as_ref().map(Redacted::new))
            .field("page", &self.page)
            .field("body", &self.body)
            .field("header", &self.header)
            .field("footer", &self.footer)
            .field("footnotes", &self.footnotes)
            .field("endnotes", &self.endnotes)
            .field("comments", &self.comments)
            .field("styles", &self.styles)
            .field("default_run", &self.default_run)
            .field("default_paragraph", &self.default_paragraph)
            .finish()
    }
}

/// The size, the margins and the orientation of a page.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PageSetup {
    pub width: PrintLength<Pt>,
    pub height: PrintLength<Pt>,
    pub margins: Margins,
    pub orientation: Orientation,
}

/// The four margins of a page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Margins {
    pub top: PrintLength<Pt>,
    pub bottom: PrintLength<Pt>,
    pub left: PrintLength<Pt>,
    pub right: PrintLength<Pt>,
}

/// Which way a page turns.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Orientation {
    #[default]
    Portrait,
    Landscape,
}

/// One block of a body, a cell, a note, a band or a comment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Block {
    Paragraph(Paragraph),
    Table(Table),
}

/// One paragraph: its role, its list, its alignment and its content.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Paragraph {
    pub role: ParagraphRole,
    /// The `w:styleId` of the paragraph's style, as the file names it.
    pub style: Option<Redacted<String>>,
    pub list: Option<ListMembership>,
    pub align: Option<Alignment>,
    /// The properties the paragraph's own `w:pPr` sets, its style's left out.
    pub format: ParagraphFormat,
    /// The look of the paragraph mark, `w:pPr/w:rPr`. Word sizes the line of
    /// an empty paragraph by it.
    pub mark: RunFormat,
    /// The tab stops of the paragraph, by position, its style's merged in.
    pub tabs: Vec<TabStop>,
    /// Whether the paragraph stands in a text frame, `w:framePr`.
    pub placement: Placement,
    /// The drop cap of the paragraph (`features/ambre-spec-prose-drop-caps.md
    /// section 3`). In a framed paragraph it is `w:framePr/@w:dropCap`, and
    /// the paragraph holds the letter alone, ahead of the text it starts. In
    /// the flow, the paragraph draws its own first letter, and the Word
    /// writer frames it ([`crate::drop_cap`]).
    pub drop_cap: Option<DropCap>,
    pub inlines: Vec<Inline>,
}

ambre_core::define_flag! {
    /// Whether a paragraph stands in the flow of its part or in a text frame
    /// (`w:framePr`). Word places a frame apart, and the text around it
    /// flows past.
    pub enum Placement {
        /// The paragraph stands in the flow.
        InFlow,
        /// The paragraph stands in a frame, out of the flow.
        Framed,
    }
}

/// Where the letter of a drop cap stands: `w:dropCap` `drop` or `margin`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DropCapPosition {
    /// In the text, the lines beside it wrapping around it.
    Dropped,
    /// In the margin, left of the text.
    InMargin,
}

/// The lines a drop cap spans: 2 to 5
/// (`features/ambre-spec-prose-drop-caps.md section 3`).
pub enum DropCapLines {}

impl Bounds for DropCapLines {
    type Repr = u8;
    const MIN: u8 = 2;
    const MAX: u8 = 5;
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("DropCapLines");
    const REFUSAL: Refusal = Refusal::new("a drop cap of ", " lines is outside 2 to 5");
}

/// The widest distance between a drop cap and its text: 72 points, an inch
/// (`features/ambre-spec-prose-drop-caps.md section 3`).
pub const MAX_DROP_CAP_DISTANCE: PrintLength<Pt> = PrintLength::<Pt>::new(72.0);

/// A drop cap: the first letter of a paragraph drawn across its first lines
/// (`features/ambre-spec-prose-drop-caps.md section 3`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DropCap {
    pub position: DropCapPosition,
    pub lines: Bounded<DropCapLines>,
    /// The family of the letter. `None` sets it in the paragraph's family.
    pub font: Option<ambre_core::FontFamily>,
    /// The room between the letter and the text, 0 to
    /// [`MAX_DROP_CAP_DISTANCE`].
    pub distance: PrintLength<Pt>,
}

impl DropCap {
    /// The drop cap a new one starts from: dropped, over three lines, in the
    /// paragraph's family, flush against the text.
    #[must_use]
    pub fn dropped() -> Self {
        Self {
            position: DropCapPosition::Dropped,
            lines: Bounded::<DropCapLines>::of_u8::<3>(),
            font: None,
            distance: PrintLength::<Pt>::ZERO,
        }
    }

    /// Whether `distance` is a distance a drop cap keeps: finite, 0 to
    /// [`MAX_DROP_CAP_DISTANCE`].
    #[must_use]
    pub fn admits(distance: PrintLength<Pt>) -> bool {
        distance.is_finite()
            && distance >= PrintLength::<Pt>::ZERO
            && distance <= MAX_DROP_CAP_DISTANCE
    }
}

/// What a paragraph is, as its style says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParagraphRole {
    #[default]
    Body,
    /// A heading, at the outline level its style gives.
    Heading(Bounded<HeadingDepth>),
    /// The title of the document.
    Title,
    /// A quotation.
    Quote,
    /// Preformatted source code.
    Code,
}

impl ParagraphRole {
    /// The role a style's name gives, in lower case: a heading of its
    /// level, the title, a quotation or source code. Word names its built-in
    /// styles in English whatever the language of its interface, and
    /// LibreOffice names its own the same way in both formats. The Word and
    /// the OpenDocument readers share this one list, so a name cannot read
    /// as two roles.
    #[must_use]
    pub fn from_style_name(name: &str) -> Option<Self> {
        let compact: String = name.chars().filter(|c| !c.is_whitespace()).collect();
        if let Some(level) = compact.strip_prefix("heading") {
            let level: u8 = level.parse().ok()?;
            return Bounded::<HeadingDepth>::new(level).map(Self::Heading);
        }
        match compact.as_str() {
            "title" => Some(Self::Title),
            "quote" | "intensequote" | "quotation" | "quotations" | "blockquotation"
            | "blocktext" => Some(Self::Quote),
            "sourcecode" | "code" | "htmlpreformatted" | "preformattedtext" | "macrotext" => {
                Some(Self::Code)
            }
            _ => None,
        }
    }
}

/// The outline level of a heading: 1 to 9, as Word numbers its built-in
/// heading styles.
pub enum HeadingDepth {}

impl Bounds for HeadingDepth {
    type Repr = u8;
    const MIN: u8 = 1;
    const MAX: u8 = 9;
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("HeadingDepth");
    const REFUSAL: Refusal = Refusal::new("heading level ", " is outside 1 to 9");
}

/// The paragraph's place in a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListMembership {
    /// The list the paragraph belongs to. Two paragraphs of one list count
    /// on together, and a new list starts its count again.
    pub list: WordId<ListInstance>,
    /// The nesting, 0 for the outermost.
    pub level: Bounded<ListDepth>,
    pub kind: ListKind,
    /// The text around the number, or the bullet, the level draws. `None`
    /// for the plain marker: a number and a full stop, or a round bullet.
    pub marker: Option<MarkerText>,
}

/// The text a list level draws: the character before its number and the
/// one after, as `(%1)` or `%1-` spell them. A bullet is its one character,
/// in `before`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MarkerText {
    pub before: Option<char>,
    pub after: Option<char>,
}

impl MarkerText {
    /// The marker a Word `w:lvlText` spells for a numbered level: one
    /// placeholder, at most one character on each side. `None` for any
    /// other text, as `%1.%2.`.
    #[must_use]
    pub fn of_numbered(text: &str) -> Option<Self> {
        Self::spelled_numbered(text)
    }

    /// The marker a writer gives a list of `kind` that names none: a round
    /// bullet, or a number and a full stop.
    #[must_use]
    pub const fn plain(kind: ListKind) -> Self {
        match kind {
            ListKind::Bullet => Self {
                before: Some('\u{2022}'),
                after: None,
            },
            ListKind::Numbered(_) => Self {
                before: None,
                after: Some('.'),
            },
        }
    }

    /// `marker`, or `None` when it is the plain marker of `kind`, which a
    /// list of no marker of its own draws.
    #[must_use]
    pub fn own(marker: Option<Self>, kind: ListKind) -> Option<Self> {
        marker.filter(|marker| *marker != Self::plain(kind))
    }

    fn spelled_numbered(text: &str) -> Option<Self> {
        let mut chars = text.chars().peekable();
        let mut before = None;
        if chars.peek().is_some_and(|c| *c != '%') {
            before = chars.next();
        }
        if chars.next()? != '%' || !chars.next()?.is_ascii_digit() {
            return None;
        }
        let after = chars.next();
        if chars.next().is_some() {
            return None;
        }
        Some(Self { before, after })
    }

    /// The marker a Word `w:lvlText` spells for a bullet level. A symbol
    /// font's private code reads as the bullet it draws.
    #[must_use]
    pub fn of_bullet(text: &str) -> Option<Self> {
        let mut chars = text.chars();
        let glyph = chars.next()?;
        if chars.next().is_some() {
            return None;
        }
        let glyph = match u32::from(glyph) {
            0xF0B7 | 0xF06C => '\u{2022}',
            0xF0A7 | 0xF06E => '\u{25AA}',
            0xF0D8 => '\u{27A2}',
            0xF0FC => '\u{2713}',
            0xF076 => '\u{2756}',
            0xF0E0 => '\u{2794}',
            0xF02D | 0xF0BE => '\u{2013}',
            0xF000..=0xF0FF => '\u{2022}',
            _ if glyph == 'o' => '\u{25E6}',
            _ => glyph,
        };
        Some(Self {
            before: Some(glyph),
            after: None,
        })
    }

    /// The Word `w:lvlText` of the marker at level `level`, zero-based.
    #[must_use]
    pub fn level_text(self, kind: ListKind, level: Bounded<ListDepth>) -> String {
        match kind {
            ListKind::Bullet => self.before.unwrap_or('\u{2022}').to_string(),
            ListKind::Numbered(_) => {
                let mut text = String::new();
                text.extend(self.before);
                text.push('%');
                text.push_str(&(level.get() + 1).to_string());
                text.extend(self.after);
                text
            }
        }
    }
}

/// The nesting of a list paragraph: 0 to 8, the nine levels of a Word list.
pub enum ListDepth {}

impl Bounds for ListDepth {
    type Repr = u8;
    const MIN: u8 = 0;
    const MAX: u8 = 8;
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ListDepth");
    const REFUSAL: Refusal = Refusal::new("list level ", " is outside 0 to 8");
}

// A level past the ninth reads as the ninth, as Word clamps it.
impl Saturates for ListDepth {}

/// What a list paragraph shows before its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ListKind {
    Bullet,
    Numbered(NumberFormat),
}

/// How a numbered list counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NumberFormat {
    Decimal,
    LowerLetter,
    UpperLetter,
    LowerRoman,
    UpperRoman,
}

/// Where the lines of a paragraph sit between its margins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Alignment {
    Start,
    Center,
    End,
    Justified,
}

/// One tab stop: where a tab sends the text after it, how that text lines
/// up there, and what fills the gap the tab leaves.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TabStop {
    /// The distance from the left edge of the text column.
    pub position: PrintLength<Pt>,
    pub alignment: TabAlignment,
    pub leader: TabLeader,
}

/// The most tab stops one paragraph holds: what Word allows, and the bound
/// a reader of a hostile file holds a paragraph to.
pub const MAX_TAB_STOPS: usize = 64;

impl TabStop {
    /// The stop's position in twentieths of a point, rounded: two stops
    /// with one key are one stop.
    #[must_use]
    pub fn key(&self) -> i64 {
        Self::key_of(self.position)
    }

    /// The key of a position, in twentieths of a point, rounded.
    #[must_use]
    pub fn key_of(position: PrintLength<Pt>) -> i64 {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a page position in twentieths of a point fits an i64"
        )]
        let key = (position.get() * 20.0).round() as i64;
        key
    }
}

/// How the text after a tab lines up on its stop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TabAlignment {
    /// The text starts on the stop.
    #[default]
    Left,
    /// The text is centred on the stop.
    Center,
    /// The text ends on the stop.
    Right,
    /// The first decimal separator of the text sits on the stop.
    Decimal,
}

/// What fills the gap a tab leaves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TabLeader {
    /// Nothing: the gap stays blank.
    #[default]
    None,
    /// A row of dots.
    Dotted,
    /// A row of dashes.
    Dashed,
    /// A line on the baseline.
    Line,
}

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
