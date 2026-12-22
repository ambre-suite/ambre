//! The entry of the writer: the package, its namespaces and content types,
//! and the core properties and settings parts.

use ambre_core::{Becomes, Payload};

use crate::model::{ImageBytes, NoteKind, WordDocument};
use crate::opc::{self, PackageBytes, PackageWriter, PartBytes, PartName, RelKind, RelTarget};
use crate::write::context::Context;
use crate::write::styles::{numbering, styles};
use crate::write::values::section;
use crate::xml::XmlWriter;
use crate::{DocxError, rel};

const NS_W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

const NS_WP: &str = "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";

const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

const NS_PIC: &str = "http://schemas.openxmlformats.org/drawingml/2006/picture";

const NS_W14: &str = "http://schemas.microsoft.com/office/word/2010/wordml";

const NS_W15: &str = "http://schemas.microsoft.com/office/word/2012/wordml";

const NS_MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";

const NS_W16DU: &str = "http://schemas.microsoft.com/office/word/2023/wordml/word16du";

const TYPE_DOCUMENT: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";

const TYPE_STYLES: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml";

const TYPE_SETTINGS: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml";

const TYPE_NUMBERING: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml";

const TYPE_FOOTNOTES: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.footnotes+xml";

const TYPE_ENDNOTES: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.endnotes+xml";

const TYPE_COMMENTS: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.comments+xml";

const TYPE_COMMENTS_EXTENDED: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.commentsExtended+xml";

const TYPE_HEADER: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml";

const TYPE_FOOTER: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml";

const TYPE_CORE: &str = "application/vnd.openxmlformats-package.core-properties+xml";

// A picture the model holds becomes a part of the package as it is.
impl Becomes<PartBytes> for ImageBytes {}

// A part read becomes a picture of the model as it is.
impl Becomes<ImageBytes> for PartBytes {}

/// The `.docx` package of `document`.
///
/// # Errors
///
/// [`DocxError::Package`] when the ZIP writer fails.
pub fn write(document: &WordDocument) -> Result<Payload<PackageBytes>, DocxError> {
    let document = document.renumbered();
    let mut package = PackageWriter::new();
    let main = part("word/document.xml");
    package.relate(
        &opc::root(),
        RelKind::OFFICE_DOCUMENT,
        RelTarget::Part(main.clone()),
    );
    let core = part("docProps/core.xml");
    package.relate(
        &opc::root(),
        RelKind::CORE_PROPERTIES,
        RelTarget::Part(core.clone()),
    );
    package.part(core, Some(TYPE_CORE), core_properties(&document));

    // A numbered style names a list of its own.
    let (style_lists, lists) = crate::write::style_lists::style_lists(&document);
    let mut context = Context {
        package,
        source: main.clone(),
        images: 0,
        paragraphs: 0,
        lists,
        taken: crate::write::styles::taken_ids(&document),
    };
    context.relate_part(
        rel::STYLES,
        "word/styles.xml",
        TYPE_STYLES,
        styles(&document, &style_lists),
    );
    context.relate_part(
        rel::SETTINGS,
        "word/settings.xml",
        TYPE_SETTINGS,
        settings(&document),
    );

    let header = document
        .header
        .as_ref()
        .map(|blocks| context.band(rel::HEADER, "header1.xml", TYPE_HEADER, blocks));
    let footer = document
        .footer
        .as_ref()
        .map(|blocks| context.band(rel::FOOTER, "footer1.xml", TYPE_FOOTER, blocks));
    if !document.footnotes.is_empty() {
        let bytes = context.notes(NoteKind::Footnote, &document.footnotes);
        context.relate_part(rel::FOOTNOTES, "word/footnotes.xml", TYPE_FOOTNOTES, bytes);
    }
    if !document.endnotes.is_empty() {
        let bytes = context.notes(NoteKind::Endnote, &document.endnotes);
        context.relate_part(rel::ENDNOTES, "word/endnotes.xml", TYPE_ENDNOTES, bytes);
    }
    if !document.comments.is_empty() {
        let (comments, extended) = context.comments(&document.comments);
        context.relate_part(rel::COMMENTS, "word/comments.xml", TYPE_COMMENTS, comments);
        context.relate_part(
            rel::COMMENTS_EXTENDED,
            "word/commentsExtended.xml",
            TYPE_COMMENTS_EXTENDED,
            extended,
        );
    }

    let mut xml = XmlWriter::new();
    xml.open("w:document", &namespaces());
    xml.open("w:body", &[]);
    context.blocks(&mut xml, &document.body);
    // Each band stands close enough to the edge to stay inside its margin,
    // so the margin read back is the one written (`ambre-spec-prose-import-export.md section 3`).
    let heights = (
        document
            .header
            .as_deref()
            .map(|blocks| crate::bands::band_height(&document, blocks)),
        document
            .footer
            .as_deref()
            .map(|blocks| crate::bands::band_height(&document, blocks)),
    );
    section(
        &mut xml,
        document.page.as_ref(),
        (header.as_ref(), footer.as_ref()),
        heights,
    );
    xml.close("w:body");
    xml.close("w:document");
    let body = xml.finish();

    if !context.lists.is_empty() {
        let bytes = numbering(&context.lists);
        context.relate_part(rel::NUMBERING, "word/numbering.xml", TYPE_NUMBERING, bytes);
    }
    let mut package = context.package;
    package.part(main, Some(TYPE_DOCUMENT), body);
    Ok(package.finish()?)
}

pub(super) fn part(name: &str) -> PartName {
    // Every name below is a literal of this module, so none climbs out.
    PartName::new(name).unwrap_or_else(opc::root)
}

/// The namespaces every part of WordprocessingML declares on its root.
pub(super) fn namespaces() -> [(&'static str, &'static str); 10] {
    [
        ("xmlns:w", NS_W),
        ("xmlns:r", NS_R),
        ("xmlns:wp", NS_WP),
        ("xmlns:a", NS_A),
        ("xmlns:pic", NS_PIC),
        ("xmlns:w14", NS_W14),
        ("xmlns:w15", NS_W15),
        ("xmlns:w16du", NS_W16DU),
        ("xmlns:mc", NS_MC),
        ("mc:Ignorable", "w14 w15 w16du"),
    ]
}

fn core_properties(document: &WordDocument) -> Payload<PartBytes> {
    let mut xml = XmlWriter::new();
    xml.open(
        "cp:coreProperties",
        &[
            (
                "xmlns:cp",
                "http://schemas.openxmlformats.org/package/2006/metadata/core-properties",
            ),
            ("xmlns:dc", "http://purl.org/dc/elements/1.1/"),
        ],
    );
    if let Some(title) = &document.title {
        xml.leaf("dc:title", &[], title);
    }
    xml.close("cp:coreProperties");
    xml.finish()
}

fn settings(document: &WordDocument) -> Payload<PartBytes> {
    let mut xml = XmlWriter::new();
    xml.open("w:settings", &namespaces());
    xml.empty("w:defaultTabStop", &[("w:val", "708")]);
    if !document.footnotes.is_empty() {
        xml.open("w:footnotePr", &[]);
        xml.empty("w:footnote", &[("w:id", "-1")]);
        xml.empty("w:footnote", &[("w:id", "0")]);
        xml.close("w:footnotePr");
    }
    if !document.endnotes.is_empty() {
        xml.open("w:endnotePr", &[]);
        xml.empty("w:endnote", &[("w:id", "-1")]);
        xml.empty("w:endnote", &[("w:id", "0")]);
        xml.close("w:endnotePr");
    }
    xml.empty("w:compat", &[]);
    xml.close("w:settings");
    xml.finish()
}
