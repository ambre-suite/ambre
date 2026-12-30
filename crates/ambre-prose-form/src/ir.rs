//! The tree a reader builds and a writer walks: each block, the threads
//! and changes it points at, and the pictures it holds.

use crate::{CodeLang, FootnoteCall, IrRun, StoredLevel, SuggestionKind, TabStop, TodoMark};
use ambre_core::index::Axis;
use ambre_core::{Authored, DisplayName, Instant, Ordinal, Payload, Validated};
use serde::{Deserialize, Serialize};

ambre_core::define_flag! {
    /// Whether a paragraph, a cell or a run carries a look of its own that
    /// a format may not keep.
    pub enum OwnStyle {
        /// It carries no look of its own.
        Plain,
        /// It carries a look of its own.
        Styled,
    }

    /// Whether a table merges two or more cells into one.
    pub enum Merging {
        /// Every cell stands alone.
        Unmerged,
        /// Two or more cells are one.
        Merged,
    }

    /// Whether a document is laid out on pages.
    pub enum Paging {
        /// The text flows with no page format.
        Flow,
        /// The document has a page format.
        Paged,
    }

    /// Whether a document draws a header or a footer.
    pub enum Banding {
        /// Neither band is on.
        Bare,
        /// A header or a footer is on.
        Banded,
    }

    /// Whether a run is a cross reference.
    pub enum Referencing {
        /// The run is text.
        Text,
        /// The run shows a cross reference.
        Reference,
    }
}

/// Where a picture sits across its line, as the form carries it. The four
/// alignments of the document, so a round trip keeps the one it was given
/// (`PROSE-FEAT-209`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum IrImageAlign {
    #[default]
    Block,
    Left,
    Right,
    Center,
}

/// The text beside a picture, as the form carries it. The alignment names the
/// side the picture stands on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum IrImageWrap {
    /// The picture stands alone on its lines.
    #[default]
    Alone,
    /// The text runs beside it, at this distance.
    Beside(ambre_core::PrintLength<ambre_core::Pt>),
    /// A word a newer build wrote, which this one reads as alone.
    Unknown,
}

/// A picture in the form.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct IrImage {
    pub alt: Validated<ambre_core::AltText>,
    pub caption: Validated<ambre_core::Caption>,
    pub align: IrImageAlign,
    pub wrap: IrImageWrap,
    /// The display size, in points. Zero when the file gave none.
    pub width: ambre_core::PrintLength<ambre_core::Pt>,
    pub height: ambre_core::PrintLength<ambre_core::Pt>,
    /// The address the document holds, once the media flow gave one.
    pub address: Option<Validated<ambre_core::ContentHash>>,
    /// The bytes a file carried, or the bytes an export embeds.
    pub bytes: Option<IrImageBytes>,
    /// How far from the margin the picture starts: the first line of the
    /// paragraph it stood in.
    pub indent: ambre_core::PrintLength<ambre_core::Pt>,
    /// The room the line of the paragraph it stood in sets above it. Word
    /// draws a picture's line at its height times the line spacing
    /// (`PROSE-IO-163`).
    pub room: ambre_core::PrintLength<ambre_core::Pt>,
}

impl std::fmt::Debug for IrImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IrImage")
            .field("alt", &self.alt)
            .field("caption", &self.caption)
            .field("align", &self.align)
            .field("wrap", &self.wrap)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("address", &self.address)
            .field("bytes", &self.bytes)
            .field("indent", &self.indent)
            .field("room", &self.room)
            .finish()
    }
}

/// The encoded bytes of a picture, and the format they are in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IrImageBytes {
    pub format: ambre_docx::model::ImageFormat,
    pub data: Payload<ambre_docx::model::ImageBytes>,
}

/// A document in flight between a format and the block tree. Held for the
/// length of one conversion and never serialized.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ProseIr {
    pub meta: IrMeta,
    pub blocks: Vec<IrBlock>,
    /// The footnote bodies, in the order of their ordinals.
    pub footnotes: Vec<IrFootnote>,
    /// The comment threads, out of band from the blocks: a run names the
    /// threads it lies under by their place here.
    pub comments: Vec<IrComment>,
    /// The suggestions, out of band from the blocks: a run names the one it
    /// proposes by its place here.
    pub suggestions: Vec<IrSuggestion>,
    /// The named styles the file defines, and its defaults.
    pub styles: IrStyles,
}

/// The named styles a file defines and the defaults of its text, as the
/// Word model holds them (`features/ambre-spec-prose-inline-styles.md
/// section 3`). A format with no styles leaves it empty.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct IrStyles {
    /// Each paragraph and character style, sorted by its id.
    pub named: Vec<ambre_docx::model::WordStyle>,
    /// The character format of the text that sets none.
    pub default_run: ambre_docx::model::RunFormat,
    /// The paragraph format of a paragraph that sets none.
    pub default_paragraph: ambre_docx::model::ParagraphFormat,
}

impl IrStyles {
    /// Whether the file defines no style and no default.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

impl ProseIr {
    /// The same form without the named styles a file brought: no style, and
    /// no block or run that names one. A format with no named styles reads
    /// as this form of the same source.
    #[must_use]
    pub fn without_styles(mut self) -> Self {
        self.styles = IrStyles::default();
        let unstyle = |runs: &mut Vec<IrRun>| runs.iter_mut().for_each(|run| run.style = None);
        let mut stack: Vec<&mut IrBlock> = self.blocks.iter_mut().collect();
        while let Some(block) = stack.pop() {
            match block {
                IrBlock::Paragraph { style, runs, .. } | IrBlock::Heading { style, runs, .. } => {
                    *style = None;
                    unstyle(runs);
                }
                IrBlock::ListItem {
                    paragraph_style,
                    runs,
                    children,
                    ..
                } => {
                    *paragraph_style = None;
                    unstyle(runs);
                    stack.extend(children.iter_mut());
                }
                IrBlock::Table { rows, .. } => stack.extend(
                    rows.iter_mut()
                        .flat_map(|row| row.cells.iter_mut())
                        .flat_map(|cell| cell.blocks.iter_mut()),
                ),
                IrBlock::CodeBlock { .. }
                | IrBlock::Image(_)
                | IrBlock::PageBreak
                | IrBlock::SectionBreak(_)
                | IrBlock::HRule
                | IrBlock::Toc => {}
            }
        }
        // The format of a note is the one its style gives, resolved
        // (`PROSE-IO-169`): a form without styles holds none.
        for note in &mut self.footnotes {
            unstyle(&mut note.runs);
            note.format = ambre_docx::model::ParagraphFormat::default();
        }
        self
    }

    /// The same form without its review: no thread and no suggestion. Each
    /// run keeps the text as it stood before the review. A suggested
    /// insertion is left out, and a suggested deletion stays as plain text
    /// (`PROSE-IO-081`).
    #[must_use]
    pub fn without_review(mut self) -> Self {
        self.comments.clear();
        self.suggestions.clear();
        // A walk over the blocks with its own stack: a list nests.
        let mut stack: Vec<&mut IrBlock> = self.blocks.iter_mut().collect();
        while let Some(block) = stack.pop() {
            match block {
                IrBlock::Paragraph { runs, .. } | IrBlock::Heading { runs, .. } => {
                    settle(runs);
                }
                IrBlock::ListItem { runs, children, .. } => {
                    settle(runs);
                    stack.extend(children.iter_mut());
                }
                IrBlock::Table { rows, .. } => stack.extend(
                    rows.iter_mut()
                        .flat_map(|row| row.cells.iter_mut())
                        .flat_map(|cell| cell.blocks.iter_mut()),
                ),
                IrBlock::CodeBlock { .. }
                | IrBlock::Image(_)
                | IrBlock::PageBreak
                | IrBlock::SectionBreak(_)
                | IrBlock::HRule
                | IrBlock::Toc => {}
            }
        }
        for note in &mut self.footnotes {
            settle(&mut note.runs);
        }
        self
    }
}

/// The runs as they stood before the review: no thread, no insertion, and
/// every deletion back as text.
fn settle(runs: &mut Vec<IrRun>) {
    runs.retain(|run| run.insertion.is_none());
    for run in runs {
        run.comments.clear();
        run.deletion = None;
    }
}

/// The places of [`ProseIr::comments`]: a [`Pos<IrThread>`](ambre_core::index::Pos) names a thread
/// of one form, never one of the document. The builder mints the
/// document's id of each.
#[derive(PartialEq, Eq)]
pub enum IrThread {}

impl Axis for IrThread {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("IrThread");
}

/// The places of [`ProseIr::suggestions`], as [`IrThread`] is for threads.
#[derive(PartialEq, Eq)]
pub enum IrChange {}

impl Axis for IrChange {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("IrChange");
}

/// A comment thread. The commented range is the runs that name it, never a
/// field here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrComment {
    pub resolved: ambre_core::ThreadState,
    /// The opening body first, then the replies.
    pub replies: Vec<IrReply>,
}

/// One body of a thread. The author is the name the file gives, and the
/// text is content, so `Debug` prints its length alone.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrReply {
    pub author: Option<Validated<DisplayName>>,
    /// The time the file gives, or `None` when it gives none. The builder
    /// then dates the reply at the import, and the form keeps that the date
    /// is unknown.
    pub created_at: Option<Instant<Authored>>,
    pub text: String,
}

impl std::fmt::Debug for IrReply {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IrReply")
            .field("author", &self.author)
            .field("created_at", &self.created_at)
            .field("text", &ambre_core::Redacted::new(&self.text))
            .finish()
    }
}

/// A suggestion: the edit it proposes and who proposed it. The text it
/// covers is the runs that name it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrSuggestion {
    pub kind: SuggestionKind,
    pub author: Option<Validated<DisplayName>>,
    /// The time the file gives. Prose stores none, so an export writes none.
    pub date: Option<Instant<Authored>>,
}

/// What the document carries beside its blocks. The title is content, so
/// `Debug` prints its length alone.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct IrMeta {
    pub title: Option<String>,
    /// The document has a page format. Every Prose document has one, and a
    /// format without pages reports it (`PROSE-IO-018`).
    pub paged: Paging,
    /// The document has a header or a footer.
    pub bands: Banding,
    /// The size and the margins of the page, when the file gives them.
    pub page: Option<ambre_docx::model::PageSetup>,
    /// The text of the header and of the footer drawn on every page, when
    /// the format carries it (`PROSE-IO-165`).
    pub header: Option<IrBand>,
    pub footer: Option<IrBand>,
}

impl std::fmt::Debug for IrMeta {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IrMeta")
            .field("title", &self.title.as_ref().map(ambre_core::Redacted::new))
            .field("paged", &self.paged)
            .field("bands", &self.bands)
            .field("page", &self.page)
            .field("header", &self.header)
            .field("footer", &self.footer)
            .finish()
    }
}

/// The text of a header or a footer: one line, its alignment, and the
/// fields it shows among its text (`PROSE-IO-165`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct IrBand {
    /// Where the line stands: `None` for the start.
    pub align: Option<ambre_docx::model::Alignment>,
    pub parts: Vec<IrBandPart>,
    /// How tall the line stands where Prose draws it. A Prose band stands
    /// inside the margins and a Word band in them. A Word export adds the
    /// height to the margin, as an import takes it off (`PROSE-IO-166`). A reader
    /// leaves it zero: Prose measures the line it lands as.
    pub height: ambre_core::PrintLength<ambre_core::Pt>,
}

/// A piece of the line of a band: text, or a field drawn as its value on
/// each page.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub enum IrBandPart {
    Text(String),
    Field(ambre_docx::model::FieldKind),
}

// The text of a band is content: `Debug` prints its length alone.
impl std::fmt::Debug for IrBandPart {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Text(text) => f
                .debug_tuple("Text")
                .field(&ambre_core::Redacted::new(text))
                .finish(),
            Self::Field(kind) => f.debug_tuple("Field").field(kind).finish(),
        }
    }
}

/// One block. Depth is the nesting, never a number. The text of a code block
/// and the alternative text of an image are content. So `Debug` prints their
/// length alone, and a run prints its own the same way.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub enum IrBlock {
    Paragraph {
        /// The paragraph carries a named style, or alignment, indents or
        /// spacing of its own.
        styled: OwnStyle,
        /// The id of the named style the paragraph carries, as the file
        /// spells it: a key of [`IrStyles::named`].
        style: Option<ambre_core::Redacted<String>>,
        runs: Vec<IrRun>,
        /// The tab stops of the paragraph, by position
        /// (`features/ambre-spec-prose-tabs.md section 3`).
        tabs: Vec<TabStop>,
        /// The alignment, the indents, the spacing and the line spacing the
        /// paragraph sets of its own, its named style's left out.
        format: ambre_docx::model::ParagraphFormat,
        /// The drop cap the first letter of the paragraph draws
        /// (`features/ambre-spec-prose-drop-caps.md section 3`).
        drop_cap: Option<crate::DropCap>,
    },
    /// The level is the stored one, unclamped (`PROSE-FEAT-091`).
    Heading {
        level: StoredLevel,
        /// The id of the named style the heading carries, as the file spells
        /// it: a key of [`IrStyles::named`].
        style: Option<ambre_core::Redacted<String>>,
        runs: Vec<IrRun>,
        /// The alignment, the indents, the spacing and the line spacing the
        /// heading sets of its own, as [`Self::Paragraph`] carries them
        /// (`PROSE-IO-162`).
        format: ambre_docx::model::ParagraphFormat,
    },
    ListItem {
        style: IrListStyle,
        runs: Vec<IrRun>,
        children: Vec<IrBlock>,
        /// The spacing and the line spacing the item's paragraph sets of its
        /// own, as [`Self::Paragraph`] carries them.
        format: ambre_docx::model::ParagraphFormat,
        /// The text around the item's number, or its bullet. `None` for the
        /// plain marker.
        marker: Option<ambre_docx::model::MarkerText>,
        /// The id of the named style the item's paragraph carries, as the
        /// file spells it: a key of [`IrStyles::named`] (`PROSE-STYLE-082`).
        #[serde(default)]
        paragraph_style: Option<ambre_core::Redacted<String>>,
    },
    Table {
        /// Two or more cells are merged into one.
        merged: Merging,
        rows: Vec<IrTableRow>,
        /// The width of each column, fitted to the text width of the page.
        /// Empty when the source gives none.
        columns: Vec<ambre_core::PrintLength<ambre_core::Pt>>,
        /// Whether the table draws lines between its cells.
        rules: ambre_docx::model::TableRules,
        /// Where the table sits between the margins (`PROSE-IO-183`).
        #[serde(default)]
        place: ambre_docx::model::TablePlace,
    },
    CodeBlock {
        lang: Option<Validated<CodeLang>>,
        text: String,
    },
    /// A picture, with its bytes when a file carried them or an export
    /// embeds them (`features/ambre-spec-prose-images.md section 3`).
    Image(Box<IrImage>),
    PageBreak,
    /// A new section starts: the blocks after it stand on its pages. It
    /// stands at the root of the form alone.
    SectionBreak(Box<IrSection>),
    HRule,
    Toc,
}

/// The settings a section past the first starts on
/// (`features/ambre-spec-prose-sections.md section 3`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct IrSection {
    /// The size and the margins of its pages, when the file gives them.
    pub page: Option<ambre_docx::model::PageSetup>,
    pub bands: IrSectionBands,
    pub numbers: ambre_docx::model::PageNumbering,
}

/// The header and the footer of a section past the first.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum IrSectionBands {
    /// Those of the section before.
    #[default]
    AsBefore,
    /// Its own: the line of each, or none where the section shows none.
    Own {
        header: Option<IrBand>,
        footer: Option<IrBand>,
    },
}

impl std::fmt::Debug for IrBlock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use ambre_core::Redacted;
        match self {
            Self::Paragraph {
                styled,
                style,
                runs,
                tabs,
                format,
                drop_cap,
            } => f
                .debug_struct("Paragraph")
                .field("styled", styled)
                .field("style", style)
                .field("runs", runs)
                .field("tabs", tabs)
                .field("format", format)
                .field("drop_cap", drop_cap)
                .finish(),
            Self::Heading {
                level,
                style,
                runs,
                format,
            } => f
                .debug_struct("Heading")
                .field("level", level)
                .field("style", style)
                .field("runs", runs)
                .field("format", format)
                .finish(),
            Self::ListItem {
                style,
                runs,
                children,
                format,
                marker,
                paragraph_style,
            } => f
                .debug_struct("ListItem")
                .field("style", style)
                .field("runs", runs)
                .field("children", children)
                .field("format", format)
                .field("marker", marker)
                .field("paragraph_style", paragraph_style)
                .finish(),
            Self::Table {
                merged,
                rows,
                columns,
                rules,
                place,
            } => f
                .debug_struct("Table")
                .field("merged", merged)
                .field("rows", rows)
                .field("columns", columns)
                .field("rules", rules)
                .field("place", place)
                .finish(),
            Self::CodeBlock { lang, text } => f
                .debug_struct("CodeBlock")
                .field(
                    "lang",
                    &lang.as_ref().map(|lang| Redacted::new(lang.as_str())),
                )
                .field("text", &Redacted::new(text))
                .finish(),
            Self::Image(image) => f.debug_tuple("Image").field(image).finish(),
            Self::PageBreak => f.write_str("PageBreak"),
            Self::SectionBreak(section) => f.debug_tuple("SectionBreak").field(section).finish(),
            Self::HRule => f.write_str("HRule"),
            Self::Toc => f.write_str("Toc"),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct IrTableRow {
    /// The row repeats at the top of each page the table reaches
    /// (`PROSE-IO-182`).
    #[serde(default)]
    pub role: ambre_docx::model::RowRole,
    /// The height the row keeps at least (`PROSE-IO-171`).
    #[serde(default)]
    pub min_height: Option<ambre_core::PrintLength<ambre_core::Pt>>,
    /// The row moves to the next page whole (`PROSE-IO-172`).
    #[serde(default)]
    pub cant_split: ambre_docx::model::RowSplit,
    pub cells: Vec<IrTableCell>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct IrTableCell {
    /// The cell carries a padding or a vertical alignment, which no other
    /// field carries.
    pub styled: OwnStyle,
    /// The colour the cell is filled with, or none (`PROSE-IO-186`).
    #[serde(default)]
    pub fill: Option<ambre_core::Rgb>,
    /// The four edges of the cell, each with its width, its line and its
    /// colour (`PROSE-IO-180`).
    #[serde(default)]
    pub border: Option<ambre_docx::model::CellBorder>,
    pub blocks: Vec<IrBlock>,
}

/// One footnote body. A run points at it by ordinal.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IrFootnote {
    pub ordinal: Ordinal<FootnoteCall>,
    /// The text of the note. A line break parts two of its paragraphs.
    pub runs: Vec<IrRun>,
    /// The format of the note's first paragraph, its style's below its own
    /// (`PROSE-IO-169`).
    #[serde(default)]
    pub format: ambre_docx::model::ParagraphFormat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum IrListStyle {
    Bullet,
    Ordered(IrOrderedStyle),
    Todo(TodoMark),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum IrOrderedStyle {
    Decimal,
    LowerAlpha,
    UpperAlpha,
    LowerRoman,
    UpperRoman,
}
