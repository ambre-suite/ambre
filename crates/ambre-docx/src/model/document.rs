//! The blocks of a Word document: the document and its page, paragraphs and
//! their roles, lists, tab stops and tables.

use super::{Comment, Inline, ListInstance, Note, RunFormat, WordId};
use crate::word_style::{ParagraphFormat, WordStyle};
use ambre_core::{
    Authored, Bounded, Bounds, Instant, PrintLength, Pt, Redacted, Refusal, Rgb, Saturates,
};
use serde::{Deserialize, Serialize};
use std::fmt;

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
