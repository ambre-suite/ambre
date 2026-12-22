//! The values of import and export: the formats, the export options, and
//! the constructs a conversion report names, with their words
//! (`features/ambre-spec-prose-import-export.md`).

use super::{DroppedElement, MarkdownFlavor, UnsupportedFeature};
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
    /// Markdown text, in the flavour named.
    Markdown(MarkdownFlavor),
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
        UnsupportedFeature::PageFormat => ambre_commands::words!("page format", "format de page"),
        UnsupportedFeature::HeaderAndFooter => {
            ambre_commands::words!("header and footer", "en-t\u{ea}te et pied de page")
        }
        UnsupportedFeature::ParagraphFormatting => {
            ambre_commands::words!("paragraph formatting", "mise en forme de paragraphe")
        }
        UnsupportedFeature::HeadingLevel => ambre_commands::words!(
            "heading level outside 1 to 6",
            "niveau de titre hors de 1 \u{e0} 6"
        ),
        UnsupportedFeature::MergedCells => {
            ambre_commands::words!("merged cells", "cellules fusionn\u{e9}es")
        }
        UnsupportedFeature::Image => ambre_commands::words!("image", "image"),
        UnsupportedFeature::PageBreak => ambre_commands::words!("page break", "saut de page"),
        UnsupportedFeature::TableOfContents => {
            ambre_commands::words!("table of contents", "table des mati\u{e8}res")
        }
        UnsupportedFeature::TodoItem => ambre_commands::words!("to-do item", "t\u{e2}che"),
        UnsupportedFeature::ListNumbering => ambre_commands::words!(
            "list numbering style",
            "style de num\u{e9}rotation de liste"
        ),
        UnsupportedFeature::CellFormatting => {
            ambre_commands::words!("cell formatting", "mise en forme de cellule")
        }
        UnsupportedFeature::Table => ambre_commands::words!("table", "tableau"),
        UnsupportedFeature::ColumnWidths => {
            ambre_commands::words!("column widths", "largeurs de colonne")
        }
        UnsupportedFeature::HeadingInCell => ambre_commands::words!(
            "heading in a table cell",
            "titre dans une cellule de tableau"
        ),
        UnsupportedFeature::ListInCell => {
            ambre_commands::words!("list in a table cell", "liste dans une cellule de tableau")
        }
        UnsupportedFeature::BlockInCell => {
            ambre_commands::words!("block in a table cell", "bloc dans une cellule de tableau")
        }
        UnsupportedFeature::ParagraphsInCell => ambre_commands::words!(
            "several paragraphs in a table cell",
            "plusieurs paragraphes dans une cellule de tableau"
        ),
        UnsupportedFeature::Footnote => ambre_commands::words!("footnote", "note de bas de page"),
        UnsupportedFeature::Underline => ambre_commands::words!("underline", "soulign\u{e9}"),
        UnsupportedFeature::Superscript => ambre_commands::words!("superscript", "exposant"),
        UnsupportedFeature::Subscript => ambre_commands::words!("subscript", "indice"),
        UnsupportedFeature::Strikethrough => ambre_commands::words!("strikethrough", "barr\u{e9}"),
        UnsupportedFeature::Styling => {
            ambre_commands::words!("colour, size or font", "couleur, taille ou police")
        }
        UnsupportedFeature::Comment => ambre_commands::words!("comment", "commentaire"),
        UnsupportedFeature::Suggestion => ambre_commands::words!("suggestion", "suggestion"),
        UnsupportedFeature::CrossReference => ambre_commands::words!("cross reference", "renvoi"),
        UnsupportedFeature::BlockInListItem => ambre_commands::words!(
            "block nested in a list item",
            "bloc imbriqu\u{e9} dans un \u{e9}l\u{e9}ment de liste"
        ),
        UnsupportedFeature::ListDepth => ambre_commands::words!(
            "list nesting deeper than nine levels",
            "imbrication de liste au-del\u{e0} de neuf niveaux"
        ),
        UnsupportedFeature::CodeLanguage => {
            ambre_commands::words!("code block language", "langage d'un bloc de code")
        }
        UnsupportedFeature::HorizontalRule => {
            ambre_commands::words!("horizontal rule", "ligne horizontale")
        }
        UnsupportedFeature::InlineCode => ambre_commands::words!("inline code", "code en ligne"),
        UnsupportedFeature::Endnote => ambre_commands::words!("endnote", "note de fin"),
        UnsupportedFeature::PictureMissing => {
            ambre_commands::words!("picture not available", "image indisponible")
        }
        UnsupportedFeature::PictureCaption => {
            ambre_commands::words!("picture caption", "l\u{e9}gende d'image")
        }
        UnsupportedFeature::PictureWrap => ambre_commands::words!(
            "picture with text wrapped beside it",
            "image avec du texte habill\u{e9} \u{e0} c\u{f4}t\u{e9}"
        ),
        UnsupportedFeature::SuggestionDate => {
            ambre_commands::words!("date of a suggestion", "date d'une suggestion")
        }
        UnsupportedFeature::StyleLink => ambre_commands::words!(
            "link between a paragraph style and a character style",
            "lien entre un style de paragraphe et un style de caract\u{e8}re"
        ),
        UnsupportedFeature::FontFamily => {
            ambre_commands::words!("font family not shipped", "police non fournie")
        }
    }
}
/// The words of an element a reader does not recognise.
const fn element_words(c: DroppedElement) -> ambre_commands::TitleWords {
    match c {
        DroppedElement::Footnote => ambre_commands::words!("footnote", "note de bas de page"),
        DroppedElement::Html => ambre_commands::words!("HTML", "HTML"),
        DroppedElement::Math => ambre_commands::words!("math", "formule math\u{e9}matique"),
        DroppedElement::BlockQuote => ambre_commands::words!("block quote", "citation"),
        DroppedElement::Image => ambre_commands::words!("image", "image"),
        DroppedElement::UnknownBlock => ambre_commands::words!("unknown block", "bloc inconnu"),
        DroppedElement::DeepList => ambre_commands::words!(
            "list nesting deeper than 16",
            "imbrication de liste au-del\u{e0} de 16"
        ),
        DroppedElement::TableOfContents => {
            ambre_commands::words!("table of contents", "table des mati\u{e8}res")
        }
        DroppedElement::UnresolvedImage => ambre_commands::words!(
            "image at an address outside the file, unresolved",
            "image \u{e0} une adresse hors du fichier, non r\u{e9}solue"
        ),
        DroppedElement::Script => ambre_commands::words!("script", "script"),
        DroppedElement::Stylesheet => {
            ambre_commands::words!("stylesheet or font", "feuille de style ou police")
        }
        DroppedElement::EmbeddedContent => {
            ambre_commands::words!("embedded content", "contenu int\u{e9}gr\u{e9}")
        }
        DroppedElement::FormControl => {
            ambre_commands::words!("form control", "contr\u{f4}le de formulaire")
        }
    }
}
/// The words of a block the tree refuses where the file put it.
const fn block_words(c: LiftedBlock) -> ambre_commands::TitleWords {
    match c {
        LiftedBlock::Paragraph => ambre_commands::words!("paragraph", "paragraphe"),
        LiftedBlock::Heading => ambre_commands::words!("heading", "titre"),
        LiftedBlock::ListItem => ambre_commands::words!("list item", "\u{e9}l\u{e9}ment de liste"),
        LiftedBlock::Table => ambre_commands::words!("table", "tableau"),
        LiftedBlock::CodeBlock => ambre_commands::words!("code block", "bloc de code"),
        LiftedBlock::Image => ambre_commands::words!("image", "image"),
        LiftedBlock::PageBreak => ambre_commands::words!("page break", "saut de page"),
        LiftedBlock::Rule => ambre_commands::words!("rule", "r\u{e8}gle"),
        LiftedBlock::TableOfContents => {
            ambre_commands::words!("table of contents", "table des mati\u{e8}res")
        }
    }
}
/// The words of one construct of a Word file.
const fn word_words(c: ambre_prose_form::WordConstruct) -> ambre_commands::TitleWords {
    match c {
        ambre_prose_form::WordConstruct::Comment => {
            ambre_commands::words!("comment", "commentaire")
        }
        ambre_prose_form::WordConstruct::TrackedChange => {
            ambre_commands::words!("tracked change", "modification suivie")
        }
        ambre_prose_form::WordConstruct::TrackedMove => {
            ambre_commands::words!("tracked move", "d\u{e9}placement suivi")
        }
        ambre_prose_form::WordConstruct::FormatChange => ambre_commands::words!(
            "tracked format change",
            "modification de mise en forme suivie"
        ),
        ambre_prose_form::WordConstruct::ParagraphMarkChange => {
            ambre_commands::words!("tracked paragraph mark", "marque de paragraphe suivie")
        }
        ambre_prose_form::WordConstruct::Footnote => {
            ambre_commands::words!("footnote", "note de bas de page")
        }
        ambre_prose_form::WordConstruct::Endnote => {
            ambre_commands::words!("endnote", "note de fin")
        }
        ambre_prose_form::WordConstruct::Table => ambre_commands::words!("table", "tableau"),
        ambre_prose_form::WordConstruct::Picture => ambre_commands::words!("picture", "image"),
        ambre_prose_form::WordConstruct::FloatingPicture => {
            ambre_commands::words!("floating picture", "image flottante")
        }
        ambre_prose_form::WordConstruct::PictureFormat => ambre_commands::words!(
            "picture in an unsupported format",
            "image dans un format non pris en charge"
        ),
        ambre_prose_form::WordConstruct::LinkedPicture => {
            ambre_commands::words!("linked picture", "image li\u{e9}e")
        }
        ambre_prose_form::WordConstruct::Drawing => ambre_commands::words!("drawing", "dessin"),
        ambre_prose_form::WordConstruct::EmbeddedObject => {
            ambre_commands::words!("embedded object", "objet int\u{e9}gr\u{e9}")
        }
        ambre_prose_form::WordConstruct::Equation => {
            ambre_commands::words!("equation", "\u{e9}quation")
        }
        ambre_prose_form::WordConstruct::Field => ambre_commands::words!("field", "champ"),
        ambre_prose_form::WordConstruct::ContentControl => {
            ambre_commands::words!("content control", "contr\u{f4}le de contenu")
        }
        ambre_prose_form::WordConstruct::Section => ambre_commands::words!("section", "section"),
        ambre_prose_form::WordConstruct::PageBand => ambre_commands::words!(
            "first or even page header or footer",
            "en-t\u{ea}te ou pied de premi\u{e8}re page ou de page paire"
        ),
        ambre_prose_form::WordConstruct::Bookmark => ambre_commands::words!("bookmark", "signet"),
        ambre_prose_form::WordConstruct::ListFormat => ambre_commands::words!(
            "list numbering format",
            "format de num\u{e9}rotation de liste"
        ),
        ambre_prose_form::WordConstruct::ImportedChunk => {
            ambre_commands::words!("imported content", "contenu import\u{e9}")
        }
        ambre_prose_form::WordConstruct::Macro => ambre_commands::words!("macro", "macro"),
        ambre_prose_form::WordConstruct::UnknownElement => {
            ambre_commands::words!("unknown element", "\u{e9}l\u{e9}ment inconnu")
        }
        ambre_prose_form::WordConstruct::SmallCaps => {
            ambre_commands::words!("small capitals", "petites majuscules")
        }
        ambre_prose_form::WordConstruct::AllCaps => {
            ambre_commands::words!("all capitals", "majuscules")
        }
        ambre_prose_form::WordConstruct::HiddenText => {
            ambre_commands::words!("hidden text", "texte masqu\u{e9}")
        }
        ambre_prose_form::WordConstruct::DoubleStrike => {
            ambre_commands::words!("double strikethrough", "double barr\u{e9}")
        }
        ambre_prose_form::WordConstruct::LocalDate => {
            ambre_commands::words!("date with no time zone", "date sans fuseau horaire")
        }
        ambre_prose_form::WordConstruct::BorderLine => {
            ambre_commands::words!("border line", "trait de bordure")
        }
    }
}
/// The words of several of one construct of a Word file.
const fn word_plural(c: ambre_prose_form::WordConstruct) -> ambre_commands::TitleWords {
    match c {
        ambre_prose_form::WordConstruct::Comment => {
            ambre_commands::words!("comments", "commentaires")
        }
        ambre_prose_form::WordConstruct::TrackedChange => {
            ambre_commands::words!("tracked changes", "modifications suivies")
        }
        ambre_prose_form::WordConstruct::TrackedMove => {
            ambre_commands::words!("tracked moves", "d\u{e9}placements suivis")
        }
        ambre_prose_form::WordConstruct::FormatChange => ambre_commands::words!(
            "tracked format changes",
            "modifications de mise en forme suivies"
        ),
        ambre_prose_form::WordConstruct::ParagraphMarkChange => {
            ambre_commands::words!("tracked paragraph marks", "marques de paragraphe suivies")
        }
        ambre_prose_form::WordConstruct::Footnote => {
            ambre_commands::words!("footnotes", "notes de bas de page")
        }
        ambre_prose_form::WordConstruct::Endnote => {
            ambre_commands::words!("endnotes", "notes de fin")
        }
        ambre_prose_form::WordConstruct::Table => ambre_commands::words!("tables", "tableaux"),
        ambre_prose_form::WordConstruct::Picture => ambre_commands::words!("pictures", "images"),
        ambre_prose_form::WordConstruct::FloatingPicture => {
            ambre_commands::words!("floating pictures", "images flottantes")
        }
        ambre_prose_form::WordConstruct::PictureFormat => ambre_commands::words!(
            "pictures in an unsupported format",
            "images dans un format non pris en charge"
        ),
        ambre_prose_form::WordConstruct::LinkedPicture => {
            ambre_commands::words!("linked pictures", "images li\u{e9}es")
        }
        ambre_prose_form::WordConstruct::Drawing => ambre_commands::words!("drawings", "dessins"),
        ambre_prose_form::WordConstruct::EmbeddedObject => {
            ambre_commands::words!("embedded objects", "objets int\u{e9}gr\u{e9}s")
        }
        ambre_prose_form::WordConstruct::Equation => {
            ambre_commands::words!("equations", "\u{e9}quations")
        }
        ambre_prose_form::WordConstruct::Field => ambre_commands::words!("fields", "champs"),
        ambre_prose_form::WordConstruct::ContentControl => {
            ambre_commands::words!("content controls", "contr\u{f4}les de contenu")
        }
        ambre_prose_form::WordConstruct::Section => ambre_commands::words!("sections", "sections"),
        ambre_prose_form::WordConstruct::PageBand => ambre_commands::words!(
            "first or even page headers or footers",
            "en-t\u{ea}tes ou pieds de premi\u{e8}re page ou de page paire"
        ),
        ambre_prose_form::WordConstruct::Bookmark => {
            ambre_commands::words!("bookmarks", "signets")
        }
        ambre_prose_form::WordConstruct::ListFormat => ambre_commands::words!(
            "list numbering formats",
            "formats de num\u{e9}rotation de liste"
        ),
        ambre_prose_form::WordConstruct::ImportedChunk => {
            ambre_commands::words!("imported contents", "contenus import\u{e9}s")
        }
        ambre_prose_form::WordConstruct::Macro => ambre_commands::words!("macros", "macros"),
        ambre_prose_form::WordConstruct::UnknownElement => {
            ambre_commands::words!("unknown elements", "\u{e9}l\u{e9}ments inconnus")
        }
        ambre_prose_form::WordConstruct::SmallCaps => {
            ambre_commands::words!("small capitals", "petites majuscules")
        }
        ambre_prose_form::WordConstruct::AllCaps => {
            ambre_commands::words!("all capitals", "majuscules")
        }
        ambre_prose_form::WordConstruct::HiddenText => {
            ambre_commands::words!("hidden texts", "textes masqu\u{e9}s")
        }
        ambre_prose_form::WordConstruct::DoubleStrike => {
            ambre_commands::words!("double strikethroughs", "doubles barr\u{e9}s")
        }
        ambre_prose_form::WordConstruct::LocalDate => {
            ambre_commands::words!("dates with no time zone", "dates sans fuseau horaire")
        }
        ambre_prose_form::WordConstruct::BorderLine => {
            ambre_commands::words!("border lines", "traits de bordure")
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
            Self::Markdown(_) => ambre_bus::interop::FileFormat::Markdown,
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
            Self::Markdown(_) => "text/markdown; charset=utf-8",
            Self::Word(_) => {
                "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
            }
            Self::OpenDocument(_) => "application/vnd.oasis.opendocument.text",
            Self::Html(_) => "text/html; charset=utf-8",
            Self::Pdf(_) => "application/pdf",
        })
    }
}
