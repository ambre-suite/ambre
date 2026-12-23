//! The entry of the writer: the parts it writes, their namespaces and the named
//! styles every document carries.

use ambre_core::Payload;
use ambre_docx::model::WordDocument;
use ambre_docx::report::WordReport;
use ambre_opc::PartBytes;

use crate::write::state::Writer;
use crate::write::styles::{default_style, named_styles, page_layout};
use crate::xml::XmlWriter;

/// The namespaces every part declares on its root.
const NAMESPACES: [(&str, &str); 11] = [
    (
        "xmlns:office",
        "urn:oasis:names:tc:opendocument:xmlns:office:1.0",
    ),
    (
        "xmlns:style",
        "urn:oasis:names:tc:opendocument:xmlns:style:1.0",
    ),
    (
        "xmlns:text",
        "urn:oasis:names:tc:opendocument:xmlns:text:1.0",
    ),
    (
        "xmlns:table",
        "urn:oasis:names:tc:opendocument:xmlns:table:1.0",
    ),
    (
        "xmlns:draw",
        "urn:oasis:names:tc:opendocument:xmlns:drawing:1.0",
    ),
    (
        "xmlns:fo",
        "urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0",
    ),
    ("xmlns:xlink", "http://www.w3.org/1999/xlink"),
    ("xmlns:dc", "http://purl.org/dc/elements/1.1/"),
    (
        "xmlns:meta",
        "urn:oasis:names:tc:opendocument:xmlns:meta:1.0",
    ),
    (
        "xmlns:svg",
        "urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0",
    ),
    (
        "xmlns:loext",
        "urn:org:documentfoundation:names:experimental:office:xmlns:loext:1.0",
    ),
];

/// The parts of a text, ready for the package: the three XML parts, then
/// each picture with its path and its media type.
pub struct WrittenParts {
    pub content: Payload<PartBytes>,
    pub styles: Payload<PartBytes>,
    pub meta: Payload<PartBytes>,
    pub pictures: Vec<(String, &'static str, Payload<PartBytes>)>,
    /// What the format holds no place for, written as the nearest thing it
    /// holds.
    pub report: WordReport,
}

/// The parts of `document`. Its ids are numbered again first, so two models
/// that differ in their ids alone write the same parts.
#[must_use]
pub fn write_parts(document: &WordDocument) -> WrittenParts {
    let document = document.renumbered();
    let mut body = Writer::new(&document, "P", "T");
    body.blocks(&document.body);
    body.close_insertion();
    let mut bands = Writer::new(&document, "MP", "MT");
    bands.pictures = std::mem::take(&mut body.pictures);
    bands.report = std::mem::take(&mut body.report);
    bands.next_note = body.next_note;
    let header = document.header.as_ref().map(|blocks| {
        bands.blocks(blocks);
        bands.close_insertion();
        std::mem::take(&mut bands.out)
    });
    let footer = document.footer.as_ref().map(|blocks| {
        bands.blocks(blocks);
        bands.close_insertion();
        std::mem::take(&mut bands.out)
    });

    let mut content = XmlWriter::new();
    content.open("office:document-content", &root_attrs());
    content.open("office:automatic-styles", &[]);
    content.raw(&body.styles.write());
    content.close("office:automatic-styles");
    content.open("office:body", &[]);
    content.open("office:text", &[]);
    if !body.regions.is_empty() {
        content.open("text:tracked-changes", &[]);
        content.raw(&body.regions);
        content.close("text:tracked-changes");
    }
    content.raw(&body.out);
    content.close("office:text");
    content.close("office:body");
    content.close("office:document-content");

    let mut styles = XmlWriter::new();
    styles.open("office:document-styles", &root_attrs());
    styles.open("office:styles", &[]);
    for (name, xml) in NAMED_STYLES {
        if !document
            .styles
            .iter()
            .any(|style| super::styles::odf_name(&style.id) == name)
        {
            styles.raw(xml);
        }
    }
    default_style(&mut styles, &document);
    named_styles(&mut styles, &document);
    styles.close("office:styles");
    styles.open("office:automatic-styles", &[]);
    page_layout(&mut styles, &document);
    styles.raw(&bands.styles.write());
    styles.close("office:automatic-styles");
    styles.open("office:master-styles", &[]);
    styles.open(
        "style:master-page",
        &[
            ("style:name", "Standard"),
            ("style:page-layout-name", "pm1"),
        ],
    );
    for (tag, band) in [("style:header", header), ("style:footer", footer)] {
        if let Some(band) = band {
            styles.open(tag, &[]);
            styles.raw(&band);
            styles.close(tag);
        }
    }
    styles.close("style:master-page");
    styles.close("office:master-styles");
    styles.close("office:document-styles");

    let mut meta = XmlWriter::new();
    meta.open("office:document-meta", &root_attrs());
    meta.open("office:meta", &[]);
    if let Some(title) = &document.title {
        meta.leaf("dc:title", &[], title);
    }
    meta.close("office:meta");
    meta.close("office:document-meta");

    WrittenParts {
        content: content.finish(),
        styles: styles.finish(),
        meta: meta.finish(),
        pictures: bands.pictures,
        report: bands.report,
    }
}

/// The named style of each heading level, 1 to 9.
pub(super) const HEADINGS: [&str; 9] = [
    "Heading_20_1",
    "Heading_20_2",
    "Heading_20_3",
    "Heading_20_4",
    "Heading_20_5",
    "Heading_20_6",
    "Heading_20_7",
    "Heading_20_8",
    "Heading_20_9",
];

fn root_attrs() -> Vec<(&'static str, &'static str)> {
    let mut attrs = NAMESPACES.to_vec();
    attrs.push(("office:version", "1.3"));
    attrs
}

/// The named styles of every text: the body, the nine headings and the
/// three roles the reader reads by name. A text that defines a style of the
/// same name writes its own instead.
const NAMED_STYLES: [(&str, &str); 14] = [
    (
        "Standard",
        "<style:style style:name=\"Standard\" style:family=\"paragraph\" style:class=\"text\"/>",
    ),
    (
        "Heading",
        "<style:style style:name=\"Heading\" style:family=\"paragraph\" style:parent-style-name=\"Standard\" style:class=\"text\"><style:text-properties fo:font-weight=\"bold\"/></style:style>",
    ),
    (
        "Heading_20_1",
        "<style:style style:name=\"Heading_20_1\" style:display-name=\"Heading 1\" style:family=\"paragraph\" style:parent-style-name=\"Heading\" style:default-outline-level=\"1\" style:class=\"text\"><style:text-properties fo:font-size=\"130%\"/></style:style>",
    ),
    (
        "Heading_20_2",
        "<style:style style:name=\"Heading_20_2\" style:display-name=\"Heading 2\" style:family=\"paragraph\" style:parent-style-name=\"Heading\" style:default-outline-level=\"2\" style:class=\"text\"><style:text-properties fo:font-size=\"115%\"/></style:style>",
    ),
    (
        "Heading_20_3",
        "<style:style style:name=\"Heading_20_3\" style:display-name=\"Heading 3\" style:family=\"paragraph\" style:parent-style-name=\"Heading\" style:default-outline-level=\"3\" style:class=\"text\"/>",
    ),
    (
        "Heading_20_4",
        "<style:style style:name=\"Heading_20_4\" style:display-name=\"Heading 4\" style:family=\"paragraph\" style:parent-style-name=\"Heading\" style:default-outline-level=\"4\" style:class=\"text\"/>",
    ),
    (
        "Heading_20_5",
        "<style:style style:name=\"Heading_20_5\" style:display-name=\"Heading 5\" style:family=\"paragraph\" style:parent-style-name=\"Heading\" style:default-outline-level=\"5\" style:class=\"text\"/>",
    ),
    (
        "Heading_20_6",
        "<style:style style:name=\"Heading_20_6\" style:display-name=\"Heading 6\" style:family=\"paragraph\" style:parent-style-name=\"Heading\" style:default-outline-level=\"6\" style:class=\"text\"/>",
    ),
    (
        "Heading_20_7",
        "<style:style style:name=\"Heading_20_7\" style:display-name=\"Heading 7\" style:family=\"paragraph\" style:parent-style-name=\"Heading\" style:default-outline-level=\"7\" style:class=\"text\"/>",
    ),
    (
        "Heading_20_8",
        "<style:style style:name=\"Heading_20_8\" style:display-name=\"Heading 8\" style:family=\"paragraph\" style:parent-style-name=\"Heading\" style:default-outline-level=\"8\" style:class=\"text\"/>",
    ),
    (
        "Heading_20_9",
        "<style:style style:name=\"Heading_20_9\" style:display-name=\"Heading 9\" style:family=\"paragraph\" style:parent-style-name=\"Heading\" style:default-outline-level=\"9\" style:class=\"text\"/>",
    ),
    (
        "Title",
        "<style:style style:name=\"Title\" style:family=\"paragraph\" style:parent-style-name=\"Heading\" style:class=\"chapter\"><style:text-properties fo:font-size=\"200%\"/></style:style>",
    ),
    (
        "Quotations",
        "<style:style style:name=\"Quotations\" style:family=\"paragraph\" style:parent-style-name=\"Standard\" style:class=\"html\"><style:paragraph-properties fo:margin-left=\"0.4in\" fo:margin-right=\"0.4in\"/></style:style>",
    ),
    (
        "Preformatted_20_Text",
        "<style:style style:name=\"Preformatted_20_Text\" style:display-name=\"Preformatted Text\" style:family=\"paragraph\" style:parent-style-name=\"Standard\" style:class=\"html\"><style:text-properties style:font-name=\"Liberation Mono\" fo:font-family=\"'Liberation Mono'\" style:font-family-generic=\"modern\" style:font-pitch=\"fixed\"/></style:style>",
    ),
];
