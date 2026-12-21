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
use std::marker::PhantomData;

use ambre_core::{
    Authored, Bounded, Bounds, FontSize, Instant, LinkUrl, Payload, PayloadKind, PrintLength, Pt,
    Redacted, Refusal, Rgb, Saturates, Slant, Strikethrough, Underline, Weight,
};
use serde::{Deserialize, Serialize};

pub use crate::word_style::{
    KeepLines, KeepNext, LineSpacing, ParagraphFormat, WidowControl, WordStyle, WordStyleKind,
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
    pub fn level_text(self, kind: ListKind, level: u8) -> String {
        match kind {
            ListKind::Bullet => self.before.unwrap_or('\u{2022}').to_string(),
            ListKind::Numbered(_) => {
                let mut text = String::new();
                text.extend(self.before);
                text.push('%');
                text.push_str(&(level + 1).to_string());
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

/// A table: its column widths and its rows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Table {
    /// The width of each grid column. Empty when the file gives none.
    pub columns: Vec<PrintLength<Pt>>,
    pub rows: Vec<TableRow>,
    /// Whether the table draws lines between its cells.
    pub rules: TableRules,
}

/// Whether a table draws lines between its cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TableRules {
    /// The file gives the table a border, or a style that may draw one.
    #[default]
    Drawn,
    /// The file gives the table no border and no style: Word draws none.
    Hidden,
}

/// One row of a table.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TableRow {
    pub role: RowRole,
    /// The height the row keeps at least, from `w:trHeight`; the text of a
    /// taller cell grows it (`ambre-spec-prose-import-export.md section 3`).
    #[serde(default)]
    pub min_height: Option<PrintLength<Pt>>,
    /// The row moves to the next page whole rather than break across two,
    /// from `w:cantSplit` (`ambre-spec-prose-import-export.md section 3`).
    #[serde(default)]
    pub cant_split: bool,
    pub cells: Vec<TableCell>,
}

/// The line drawn around a cell: the widest of its four edges, and its
/// colour, `None` for the automatic one (`ambre-spec-prose-import-export.md section 3`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CellBorder {
    pub width: PrintLength<Pt>,
    pub color: Option<Rgb>,
}

/// Whether a row repeats as the table's header.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RowRole {
    #[default]
    Body,
    Header,
}

/// One cell of a row.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TableCell {
    /// The grid columns the cell spans, 1 for a plain cell.
    pub span: Bounded<GridSpan>,
    pub merge: VerticalMerge,
    pub fill: Option<Rgb>,
    /// The cell's own border, from `w:tcBorders`.
    #[serde(default)]
    pub border: Option<CellBorder>,
    pub blocks: Vec<Block>,
}

impl Default for TableCell {
    fn default() -> Self {
        Self {
            // The lowest span is one column, a plain cell.
            span: Bounded::<GridSpan>::MIN,
            merge: VerticalMerge::default(),
            fill: None,
            border: None,
            blocks: Vec::new(),
        }
    }
}

/// The grid columns one cell spans: 1 to 63, the columns of a Word table.
pub enum GridSpan {}

impl Bounds for GridSpan {
    type Repr = u8;
    const MIN: u8 = 1;
    const MAX: u8 = 63;
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("GridSpan");
    const REFUSAL: Refusal = Refusal::new("a cell span of ", " is outside 1 to 63");
}

// A span past the grid reads as the widest one, as Word clamps it.
impl Saturates for GridSpan {}

/// How a cell joins the cell above it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VerticalMerge {
    /// The cell stands alone.
    #[default]
    None,
    /// The cell starts a merge the cells below continue.
    Restart,
    /// The cell continues the merge of the cell above.
    Continue,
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
