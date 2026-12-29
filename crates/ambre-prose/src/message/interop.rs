//! The values of import and export: the formats, the export options, and
//! the constructs a conversion report names, with their words
//! (`features/ambre-spec-prose-import-export.md`).

use super::{DroppedElement, UnsupportedFeature};
use ambre_core::{Authored, Instant};
use std::fmt;

/// The formats a file enters the editor in
/// (`features/ambre-spec-prose-import-export.md section 3`). A reader adds its
/// variant on the day it lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportFormat {
    Markdown,
    /// A Word package, read in the Office converter module.
    Word,
    /// An OpenDocument text, read in the Office converter module onto the
    /// Word model, so it lands as the same text from Word would.
    OpenDocument,
    /// An HTML document, read in the markup converter module by the walk a
    /// rich paste runs (`PROSE-IO-025`).
    Html,
}

impl ImportFormat {
    /// The reader for a file whose bytes carry `sniffed`, for the one picker
    /// of Import... (`CHROME-299`). Bytes of no known package read as
    /// Markdown, the plain text format of Prose.
    #[must_use]
    pub const fn of(sniffed: Option<ambre_client_core::interop::FileFormat>) -> Self {
        use ambre_client_core::interop::FileFormat;
        match sniffed {
            Some(FileFormat::Docx) => Self::Word,
            Some(FileFormat::Odt) => Self::OpenDocument,
            Some(FileFormat::Html) => Self::Html,
            _ => Self::Markdown,
        }
    }
}

/// The formats a document leaves the editor in
/// (`features/ambre-spec-prose-import-export.md section 3`). A writer adds its
/// variant on the day it lands, so the view never offers a format no code
/// writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    /// The native file: the shared header over the document's own snapshot.
    Ambre,
    /// Markdown text, as GitHub reads it.
    Markdown,
    /// A Word package, written in the Office converter module.
    Word(WordExport),
    /// An OpenDocument text, written in the Office converter module from
    /// the model a Word export writes. It reads the same options.
    OpenDocument(WordExport),
    /// A standalone HTML document, written in the markup converter module.
    /// It carries the review only when the user asks (`PROSE-IO-022`).
    Html(ReviewExport),
    /// A PDF file of the pages the engine laid out, written in the PDF
    /// converter module (`features/ambre-spec-prose-pdf-export.md`).
    Pdf(PdfExport),
}

/// What a PDF export reads beside the document.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PdfExport {
    /// The language the file declares. A request that names none takes the
    /// document's own, and a document with none gives a file with none
    /// (`PROSE-IO-032`, `PROSE-IO-035`, `LOCALE-011`).
    pub language: ambre_client_core::DocumentLocale,
}

/// What a Word export reads beside the document. It says whether the file
/// carries the review, and the zone each date's wall time is written in
/// (`PROSE-IO-081`, `PROSE-IO-085`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WordExport {
    pub review: ReviewExport,
    pub zone: ambre_prose_form::TimeZone,
}

/// Whether an export carries the review: the comment threads and the
/// suggestions. The review is internal by default, so publishing it takes an
/// act of its own (`PROSE-IO-081`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReviewExport {
    /// No thread and no suggestion: the text as it stood before the review.
    #[default]
    Omitted,
    /// Every thread a mark anchors, and every pending suggestion.
    Included,
}

/// What a finished Prose conversion carried and lost (`INTEROP-003`).
pub type ConversionReport = ambre_bus::interop::ConversionReport<ProseConstruct>;

/// A construct a Prose conversion carries or loses, as its report names it.
/// Three families have their own outcome. What a format lacks is dropped, and
/// so is what a reader does not know. What the tree refuses is moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProseConstruct {
    /// A construct the format has no syntax for (`PROSE-IO-004`).
    Feature(UnsupportedFeature),
    /// An element the reader does not recognise, its text kept where it has
    /// any (`PROSE-IO-005`).
    Element(DroppedElement),
    /// A block the tree refuses where the file put it (`PROSE-IO-026`).
    Block(LiftedBlock),
    /// A construct of a Word file, in the words of the Word reader, which
    /// names what it carried and what it lost (`PROSE-IO-074`).
    Word(ambre_prose_form::WordConstruct),
}

impl ambre_bus::interop::Construct for ProseConstruct {}

/// The words a person reads for a construct of a Prose report, in the
/// interface language (`PROSE-IO-004`, `SETTINGS-047`).
impl ambre_commands::interop::ConstructWords for ProseConstruct {
    fn words(self) -> ambre_commands::TitleWords {
        match self {
            Self::Feature(feature) => feature_words(feature),
            Self::Element(element) => element_words(element),
            Self::Block(block) => block_words(block),
            Self::Word(construct) => word_words(construct),
        }
    }

    fn plural_words(self) -> ambre_commands::TitleWords {
        match self {
            Self::Word(construct) => word_plural(construct),
            other => other.words(),
        }
    }
}

/// The words of a construct a format has no syntax for.
const fn feature_words(c: UnsupportedFeature) -> ambre_commands::TitleWords {
    match c {
        UnsupportedFeature::PageFormat => ambre_commands::words!("page format"),
        UnsupportedFeature::HeaderAndFooter => {
            ambre_commands::words!("header and footer")
        }
        UnsupportedFeature::ParagraphFormatting => {
            ambre_commands::words!("paragraph formatting")
        }
        UnsupportedFeature::HeadingLevel => ambre_commands::words!("heading level outside 1 to 6"),
        UnsupportedFeature::MergedCells => {
            ambre_commands::words!("merged cells")
        }
        UnsupportedFeature::Image => ambre_commands::words!("image"),
        UnsupportedFeature::PageBreak => ambre_commands::words!("page break"),
        UnsupportedFeature::TableOfContents => {
            ambre_commands::words!("table of contents")
        }
        UnsupportedFeature::TodoItem => ambre_commands::words!("to-do item"),
        UnsupportedFeature::ListNumbering => ambre_commands::words!("list numbering style"),
        UnsupportedFeature::CellFormatting => {
            ambre_commands::words!("cell formatting")
        }
        UnsupportedFeature::Table => ambre_commands::words!("table"),
        UnsupportedFeature::ColumnWidths => {
            ambre_commands::words!("column widths")
        }
        UnsupportedFeature::HeadingInCell => ambre_commands::words!("heading in a table cell"),
        UnsupportedFeature::ListInCell => {
            ambre_commands::words!("list in a table cell")
        }
        UnsupportedFeature::BlockInCell => {
            ambre_commands::words!("block in a table cell")
        }
        UnsupportedFeature::ParagraphsInCell => {
            ambre_commands::words!("several paragraphs in a table cell")
        }
        UnsupportedFeature::Underline => ambre_commands::words!("underline"),
        UnsupportedFeature::Superscript => ambre_commands::words!("superscript"),
        UnsupportedFeature::Subscript => ambre_commands::words!("subscript"),
        UnsupportedFeature::Styling => {
            ambre_commands::words!("colour, size or font")
        }
        UnsupportedFeature::Comment => ambre_commands::words!("comment"),
        UnsupportedFeature::Suggestion => ambre_commands::words!("suggestion"),
        UnsupportedFeature::CrossReference => ambre_commands::words!("cross reference"),
        UnsupportedFeature::BlockInListItem => {
            ambre_commands::words!("block nested in a list item")
        }
        UnsupportedFeature::ListDepth => {
            ambre_commands::words!("list nesting deeper than nine levels")
        }
        UnsupportedFeature::CodeLanguage => {
            ambre_commands::words!("code block language")
        }
        UnsupportedFeature::HorizontalRule => {
            ambre_commands::words!("horizontal rule")
        }
        UnsupportedFeature::InlineCode => ambre_commands::words!("inline code"),
        UnsupportedFeature::Endnote => ambre_commands::words!("endnote"),
        UnsupportedFeature::PictureMissing => {
            ambre_commands::words!("picture not available")
        }
        UnsupportedFeature::PictureCaption => {
            ambre_commands::words!("picture caption")
        }
        UnsupportedFeature::TextBeside => {
            ambre_commands::words!("text beside a picture")
        }
        UnsupportedFeature::SuggestionDate => {
            ambre_commands::words!("date of a suggestion")
        }
        UnsupportedFeature::StyleLink => {
            ambre_commands::words!("link between a paragraph style and a character style")
        }
        UnsupportedFeature::FontFamily => {
            ambre_commands::words!("font family not shipped")
        }
        UnsupportedFeature::Section => ambre_commands::words!("format of a section"),
    }
}
/// The words of an element a reader does not recognise.
const fn element_words(c: DroppedElement) -> ambre_commands::TitleWords {
    match c {
        DroppedElement::Footnote => ambre_commands::words!("footnote"),
        DroppedElement::Html => ambre_commands::words!("HTML"),
        DroppedElement::Math => ambre_commands::words!("math"),
        DroppedElement::BlockQuote => ambre_commands::words!("block quote"),
        DroppedElement::Image => ambre_commands::words!("image"),
        DroppedElement::UnknownBlock => ambre_commands::words!("unknown block"),
        DroppedElement::DeepList => ambre_commands::words!("list nesting deeper than 16"),
        DroppedElement::TableOfContents => {
            ambre_commands::words!("table of contents")
        }
        DroppedElement::UnresolvedImage => {
            ambre_commands::words!("image at an address outside the file, unresolved")
        }
        DroppedElement::Script => ambre_commands::words!("script"),
        DroppedElement::Stylesheet => {
            ambre_commands::words!("stylesheet or font")
        }
        DroppedElement::EmbeddedContent => {
            ambre_commands::words!("embedded content")
        }
        DroppedElement::FormControl => {
            ambre_commands::words!("form control")
        }
    }
}
/// The words of a block the tree refuses where the file put it.
const fn block_words(c: LiftedBlock) -> ambre_commands::TitleWords {
    match c {
        LiftedBlock::Paragraph => ambre_commands::words!("paragraph"),
        LiftedBlock::Heading => ambre_commands::words!("heading"),
        LiftedBlock::ListItem => ambre_commands::words!("list item"),
        LiftedBlock::Table => ambre_commands::words!("table"),
        LiftedBlock::CodeBlock => ambre_commands::words!("code block"),
        LiftedBlock::Image => ambre_commands::words!("image"),
        LiftedBlock::PageBreak => ambre_commands::words!("page break"),
        LiftedBlock::SectionBreak => ambre_commands::words!("section break"),
        LiftedBlock::Rule => ambre_commands::words!("rule"),
        LiftedBlock::TableOfContents => {
            ambre_commands::words!("table of contents")
        }
    }
}
/// The words of one construct of a Word file.
const fn word_words(c: ambre_prose_form::WordConstruct) -> ambre_commands::TitleWords {
    match c {
        ambre_prose_form::WordConstruct::Comment => {
            ambre_commands::words!("comment")
        }
        ambre_prose_form::WordConstruct::TrackedChange => {
            ambre_commands::words!("tracked change")
        }
        ambre_prose_form::WordConstruct::TrackedMove => {
            ambre_commands::words!("tracked move")
        }
        ambre_prose_form::WordConstruct::FormatChange => {
            ambre_commands::words!("tracked format change")
        }
        ambre_prose_form::WordConstruct::ParagraphMarkChange => {
            ambre_commands::words!("tracked paragraph mark")
        }
        ambre_prose_form::WordConstruct::Footnote => {
            ambre_commands::words!("footnote")
        }
        ambre_prose_form::WordConstruct::Endnote => {
            ambre_commands::words!("endnote")
        }
        ambre_prose_form::WordConstruct::Table => ambre_commands::words!("table"),
        ambre_prose_form::WordConstruct::Picture => ambre_commands::words!("picture"),
        ambre_prose_form::WordConstruct::FloatingPicture => {
            ambre_commands::words!("floating picture")
        }
        ambre_prose_form::WordConstruct::PictureFormat => {
            ambre_commands::words!("picture in an unsupported format")
        }
        ambre_prose_form::WordConstruct::LinkedPicture => {
            ambre_commands::words!("linked picture")
        }
        ambre_prose_form::WordConstruct::Drawing => ambre_commands::words!("drawing"),
        ambre_prose_form::WordConstruct::EmbeddedObject => {
            ambre_commands::words!("embedded object")
        }
        ambre_prose_form::WordConstruct::Equation => {
            ambre_commands::words!("equation")
        }
        ambre_prose_form::WordConstruct::Field => ambre_commands::words!("field"),
        ambre_prose_form::WordConstruct::ContentControl => {
            ambre_commands::words!("content control")
        }
        ambre_prose_form::WordConstruct::Section => ambre_commands::words!("section"),
        ambre_prose_form::WordConstruct::PageBand => {
            ambre_commands::words!("first or even page header or footer")
        }
        ambre_prose_form::WordConstruct::Bookmark => ambre_commands::words!("bookmark"),
        ambre_prose_form::WordConstruct::ListFormat => {
            ambre_commands::words!("list numbering format")
        }
        ambre_prose_form::WordConstruct::ImportedChunk => {
            ambre_commands::words!("imported content")
        }
        ambre_prose_form::WordConstruct::Macro => ambre_commands::words!("macro"),
        ambre_prose_form::WordConstruct::UnknownElement => {
            ambre_commands::words!("unknown element")
        }
        ambre_prose_form::WordConstruct::SmallCaps => {
            ambre_commands::words!("small capitals")
        }
        ambre_prose_form::WordConstruct::AllCaps => {
            ambre_commands::words!("all capitals")
        }
        ambre_prose_form::WordConstruct::HiddenText => {
            ambre_commands::words!("hidden text")
        }
        ambre_prose_form::WordConstruct::DoubleStrike => {
            ambre_commands::words!("double strikethrough")
        }
        ambre_prose_form::WordConstruct::LocalDate => {
            ambre_commands::words!("date with no time zone")
        }
        ambre_prose_form::WordConstruct::BorderLine => ambre_commands::words!("border line"),
        ambre_prose_form::WordConstruct::DropCap => ambre_commands::words!("drop cap"),
    }
}
/// The words of several of one construct of a Word file.
const fn word_plural(c: ambre_prose_form::WordConstruct) -> ambre_commands::TitleWords {
    match c {
        ambre_prose_form::WordConstruct::Comment => {
            ambre_commands::words!("comments")
        }
        ambre_prose_form::WordConstruct::TrackedChange => {
            ambre_commands::words!("tracked changes")
        }
        ambre_prose_form::WordConstruct::TrackedMove => {
            ambre_commands::words!("tracked moves")
        }
        ambre_prose_form::WordConstruct::FormatChange => {
            ambre_commands::words!("tracked format changes")
        }
        ambre_prose_form::WordConstruct::ParagraphMarkChange => {
            ambre_commands::words!("tracked paragraph marks")
        }
        ambre_prose_form::WordConstruct::Footnote => {
            ambre_commands::words!("footnotes")
        }
        ambre_prose_form::WordConstruct::Endnote => {
            ambre_commands::words!("endnotes")
        }
        ambre_prose_form::WordConstruct::Table => ambre_commands::words!("tables"),
        ambre_prose_form::WordConstruct::Picture => ambre_commands::words!("pictures"),
        ambre_prose_form::WordConstruct::FloatingPicture => {
            ambre_commands::words!("floating pictures")
        }
        ambre_prose_form::WordConstruct::PictureFormat => {
            ambre_commands::words!("pictures in an unsupported format")
        }
        ambre_prose_form::WordConstruct::LinkedPicture => {
            ambre_commands::words!("linked pictures")
        }
        ambre_prose_form::WordConstruct::Drawing => ambre_commands::words!("drawings"),
        ambre_prose_form::WordConstruct::EmbeddedObject => {
            ambre_commands::words!("embedded objects")
        }
        ambre_prose_form::WordConstruct::Equation => {
            ambre_commands::words!("equations")
        }
        ambre_prose_form::WordConstruct::Field => ambre_commands::words!("fields"),
        ambre_prose_form::WordConstruct::ContentControl => {
            ambre_commands::words!("content controls")
        }
        ambre_prose_form::WordConstruct::Section => ambre_commands::words!("sections"),
        ambre_prose_form::WordConstruct::PageBand => {
            ambre_commands::words!("first or even page headers or footers")
        }
        ambre_prose_form::WordConstruct::Bookmark => {
            ambre_commands::words!("bookmarks")
        }
        ambre_prose_form::WordConstruct::ListFormat => {
            ambre_commands::words!("list numbering formats")
        }
        ambre_prose_form::WordConstruct::ImportedChunk => {
            ambre_commands::words!("imported contents")
        }
        ambre_prose_form::WordConstruct::Macro => ambre_commands::words!("macros"),
        ambre_prose_form::WordConstruct::UnknownElement => {
            ambre_commands::words!("unknown elements")
        }
        ambre_prose_form::WordConstruct::SmallCaps => {
            ambre_commands::words!("small capitals")
        }
        ambre_prose_form::WordConstruct::AllCaps => {
            ambre_commands::words!("all capitals")
        }
        ambre_prose_form::WordConstruct::HiddenText => {
            ambre_commands::words!("hidden texts")
        }
        ambre_prose_form::WordConstruct::DoubleStrike => {
            ambre_commands::words!("double strikethroughs")
        }
        ambre_prose_form::WordConstruct::LocalDate => {
            ambre_commands::words!("dates with no time zone")
        }
        ambre_prose_form::WordConstruct::DropCap => {
            ambre_commands::words!("drop caps")
        }
        ambre_prose_form::WordConstruct::BorderLine => {
            ambre_commands::words!("border lines")
        }
    }
}

/// The kind of block a [`ProseConstruct::Block`] names. The three table types read as one table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LiftedBlock {
    Paragraph,
    Heading,
    ListItem,
    Table,
    CodeBlock,
    Image,
    PageBreak,
    SectionBreak,
    Rule,
    TableOfContents,
}

impl LiftedBlock {
    /// The words the user reads for it.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Paragraph => "paragraph",
            Self::Heading => "heading",
            Self::ListItem => "list item",
            Self::Table => "table",
            Self::CodeBlock => "code block",
            Self::Image => "image",
            Self::PageBreak => "page break",
            Self::SectionBreak => "section break",
            Self::Rule => "rule",
            Self::TableOfContents => "table of contents",
        }
    }
}

impl fmt::Display for LiftedBlock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

impl ExportFormat {
    /// The format a report of this writer names.
    #[must_use]
    pub const fn file_format(&self) -> ambre_bus::interop::FileFormat {
        match self {
            Self::Ambre => ambre_bus::interop::FileFormat::Ambre,
            Self::Markdown => ambre_bus::interop::FileFormat::Markdown,
            Self::Word(_) => ambre_bus::interop::FileFormat::Docx,
            Self::OpenDocument(_) => ambre_bus::interop::FileFormat::Odt,
            Self::Html(_) => ambre_bus::interop::FileFormat::Html,
            Self::Pdf(_) => ambre_bus::interop::FileFormat::Pdf,
        }
    }

    /// The media type of the bytes this format writes (`PROSE-IO-020`).
    #[must_use]
    pub fn media_type(&self) -> ambre_core::MediaType {
        ambre_core::MediaType::from(match self {
            Self::Ambre => "application/octet-stream",
            Self::Markdown => "text/markdown; charset=utf-8",
            Self::Word(_) => {
                "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
            }
            Self::OpenDocument(_) => "application/vnd.oasis.opendocument.text",
            Self::Html(_) => "text/html; charset=utf-8",
            Self::Pdf(_) => "application/pdf",
        })
    }
}

/// The shared import and export command, over the formats Prose reads and
/// writes (`INTEROP-001`).
pub type ProseInterop = ambre_bus::interop::InteropRequest<ProseImport, ExportFormat>;

/// A file to bring into the document, and the format to read it as.
#[derive(Clone, Debug, PartialEq)]
pub struct ProseImport {
    pub format: ImportFormat,
    pub data: ambre_core::Payload<ambre_client_core::FileBytes>,
    /// When the user chose the file: the date a reply the file leaves
    /// undated lands at.
    pub now: Instant<Authored>,
    /// The session's zone, which a date the file wrote as a wall time
    /// alone is read in (`PROSE-IO-084`).
    pub zone: ambre_prose_form::TimeZone,
}
