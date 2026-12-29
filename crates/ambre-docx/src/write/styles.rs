//! The styles part and the numbering part.

use std::collections::{BTreeMap, BTreeSet};

use ambre_core::{Bounded, Payload};

use crate::model::{
    Alignment, Block, LIST_STEP, ListDepth, ListInstance, ListKind, MarkerText, NumberFormat,
    Paragraph, ParagraphFormat, ParagraphRole, RunFormat, WordDocument, WordId, WordStyleKind,
};
use crate::opc::PartBytes;
use crate::write::inlines::run_properties;
use crate::write::package::namespaces;
use crate::write::values::twips;
use crate::xml::XmlWriter;
use ambre_core::Flag as _;

/// The styles part of `document`. A document that names no style carries the
/// styles of the roles of the model. A document that names its own, as a
/// file read in does, carries them in their place, with its defaults. Both
/// carry the styles of the structures the writer draws. These are the marks
/// of the notes and the comments, a link and the grid of a table.
pub(super) fn styles(
    document: &WordDocument,
    lists: &crate::write::style_lists::StyleLists,
) -> Payload<PartBytes> {
    if document.styles.is_empty() {
        return role_styles(&document.default_run, document.default_paragraph);
    }
    let mut xml = XmlWriter::new();
    xml.open("w:styles", &namespaces());
    let paragraph_default = document.default_paragraph != ParagraphFormat::default();
    if document.default_run != RunFormat::default() || paragraph_default {
        xml.open("w:docDefaults", &[]);
        if document.default_run != RunFormat::default() {
            xml.open("w:rPrDefault", &[]);
            run_properties(&mut xml, &document.default_run, None);
            xml.close("w:rPrDefault");
        }
        if paragraph_default {
            xml.open("w:pPrDefault", &[]);
            paragraph_properties(&mut xml, &document.default_paragraph, None);
            xml.close("w:pPrDefault");
        }
        xml.close("w:docDefaults");
    }
    for style in &document.styles {
        let kind = match style.kind {
            WordStyleKind::Paragraph => "paragraph",
            WordStyleKind::Character => "character",
        };
        let mut attrs = vec![("w:type", kind), ("w:styleId", style.id.as_str())];
        // The style a paragraph that names none reads.
        if style.kind == WordStyleKind::Paragraph && style.id == "Normal" {
            attrs.push(("w:default", "1"));
        }
        xml.open("w:style", &attrs);
        xml.empty("w:name", &[("w:val", &style.name)]);
        if let Some(parent) = &style.based_on {
            xml.empty("w:basedOn", &[("w:val", parent)]);
        }
        if let Some(next) = &style.next {
            xml.empty("w:next", &[("w:val", next)]);
        }
        if let Some(linked) = &style.linked {
            xml.empty("w:link", &[("w:val", linked)]);
        }
        if style.kind == WordStyleKind::Paragraph {
            paragraph_properties(&mut xml, &style.paragraph, lists.get(&style.id).copied());
        }
        run_properties(&mut xml, &style.run, None);
        xml.close("w:style");
    }
    // A paragraph that names no style names the style of its role. A style
    // of the file may hold the id of a role. The role's style then takes an
    // id of its own, so the paragraph does not read back under the file's.
    let taken = taken_ids(document);
    for id in fallback_ids(document) {
        role_style(&mut xml, &id, &role_id(&id, &taken));
    }
    structure_styles(&mut xml);
    xml.close("w:styles");
    xml.finish()
}

/// The `w:pPr` of a style or of the defaults, each property in the order of
/// the schema. Nothing when the format sets nothing.
/// `list` is the list a numbered style names.
fn paragraph_properties(
    xml: &mut XmlWriter,
    format: &ParagraphFormat,
    list: Option<WordId<ListInstance>>,
) {
    if *format == ParagraphFormat::default() && list.is_none() {
        return;
    }
    xml.open("w:pPr", &[]);
    keeps(xml, format);
    widow_control(xml, format);
    if let Some(list) = list {
        xml.open("w:numPr", &[]);
        xml.empty("w:numId", &[("w:val", &list.get().to_string())]);
        xml.close("w:numPr");
    }
    spacing_and_indent(xml, format);
    if let Some(align) = format.align {
        xml.empty("w:jc", &[("w:val", alignment_value(align))]);
    }
    xml.close("w:pPr");
}

/// The value of `w:jc` for an alignment.
pub(super) fn alignment_value(align: Alignment) -> &'static str {
    match align {
        Alignment::Start => "left",
        Alignment::Center => "center",
        Alignment::End => "right",
        Alignment::Justified => "both",
    }
}

/// `w:keepNext` and `w:keepLines`, which the schema puts first in a `w:pPr`
/// after its style.
pub(super) fn keeps(xml: &mut XmlWriter, format: &ParagraphFormat) {
    let on = |value: bool| if value { "1" } else { "0" };
    if let Some(keep) = format.keep_next {
        xml.empty("w:keepNext", &[("w:val", on(keep.as_bool()))]);
    }
    if let Some(keep) = format.keep_lines {
        xml.empty("w:keepLines", &[("w:val", on(keep.as_bool()))]);
    }
}

/// `w:widowControl`, which the schema puts after `w:pageBreakBefore` and
/// before `w:numPr`.
pub(super) fn widow_control(xml: &mut XmlWriter, format: &ParagraphFormat) {
    if let Some(control) = format.widow_control {
        xml.empty(
            "w:widowControl",
            &[("w:val", if control.as_bool() { "1" } else { "0" })],
        );
    }
}

/// `w:spacing`, `w:ind` and `w:contextualSpacing`, which the schema puts
/// after the tabs and before the alignment.
pub(super) fn spacing_and_indent(xml: &mut XmlWriter, format: &ParagraphFormat) {
    let mut spacing: Vec<(&str, String)> = [
        ("w:before", format.space_before),
        ("w:after", format.space_after),
    ]
    .into_iter()
    .filter_map(|(name, length)| Some((name, twips(length?))))
    .collect();
    match format.line {
        // A share of a line is stored in points, twelve to a single line;
        // Word counts 240 to it.
        Some(crate::word_style::LineSpacing::Auto(share)) => {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a share of a line in 240ths fits an i64"
            )]
            let line = (share.get() * 20.0).round() as i64;
            spacing.push(("w:line", line.to_string()));
            spacing.push(("w:lineRule", "auto".to_owned()));
        }
        Some(crate::word_style::LineSpacing::Exact(height)) => {
            spacing.push(("w:line", twips(height)));
            spacing.push(("w:lineRule", "exact".to_owned()));
        }
        Some(crate::word_style::LineSpacing::AtLeast(height)) => {
            spacing.push(("w:line", twips(height)));
            spacing.push(("w:lineRule", "atLeast".to_owned()));
        }
        None => {}
    }
    if !spacing.is_empty() {
        let attrs: Vec<(&str, &str)> = spacing.iter().map(|(k, v)| (*k, v.as_str())).collect();
        xml.empty("w:spacing", &attrs);
    }
    let mut indent: Vec<(&str, String)> = [
        ("w:left", format.indent_left),
        ("w:right", format.indent_right),
    ]
    .into_iter()
    .filter_map(|(name, length)| Some((name, twips(length?))))
    .collect();
    if let Some(first) = format.indent_first {
        if first.get() < 0.0 {
            indent.push(("w:hanging", twips(-first)));
        } else {
            indent.push(("w:firstLine", twips(first)));
        }
    }
    if !indent.is_empty() {
        let attrs: Vec<(&str, &str)> = indent.iter().map(|(k, v)| (*k, v.as_str())).collect();
        xml.empty("w:ind", &attrs);
    }
    if let Some(contextual) = format.contextual {
        let on = if contextual.as_bool() { "1" } else { "0" };
        xml.empty("w:contextualSpacing", &[("w:val", on)]);
    }
}

/// The styles of a document that names none: one per role of the model, and
/// the styles of the structures the writer draws. A document may set the size,
/// the space after a paragraph and the line spacing of all its text. Each then
/// takes the place of the one of the roles
/// (`ambre-spec-prose-import-export.md section 3`).
pub(crate) fn role_styles(run: &RunFormat, paragraph: ParagraphFormat) -> Payload<PartBytes> {
    let mut xml = XmlWriter::new();
    xml.open("w:styles", &namespaces());
    xml.open("w:docDefaults", &[]);
    xml.open("w:rPrDefault", &[]);
    let size = RunFormat {
        size: Some(run.size.unwrap_or(ROLE_SIZE)),
        ..RunFormat::default()
    };
    run_properties(&mut xml, &size, None);
    xml.close("w:rPrDefault");
    xml.open("w:pPrDefault", &[]);
    paragraph_properties(
        &mut xml,
        &ParagraphFormat {
            space_after: Some(paragraph.space_after.unwrap_or(ROLE_SPACE)),
            line: Some(paragraph.line.unwrap_or(ROLE_LINE)),
            ..ParagraphFormat::default()
        },
        None,
    );
    xml.close("w:pPrDefault");
    xml.close("w:docDefaults");
    let headings = (1..=9_u8).map(|level| format!("Heading{level}"));
    let ids = ["Normal".to_owned()].into_iter().chain(headings).chain(
        [
            "Title",
            "Quote",
            "SourceCode",
            "FootnoteText",
            "EndnoteText",
            "CommentText",
        ]
        .map(str::to_owned),
    );
    for id in ids {
        role_style(&mut xml, &id, &id);
    }
    structure_styles(&mut xml);
    xml.close("w:styles");
    xml.finish()
}

/// The size of the text of the role styles, in points.
const ROLE_SIZE: ambre_core::FontSize = ambre_core::FontSize::from_whole_points(11);

/// The space after a paragraph of the role styles, in points.
const ROLE_SPACE: ambre_core::PrintLength<ambre_core::Pt> = ambre_core::PrintLength::new(8.0);

/// The line spacing of the role styles: 259 in 240ths of a line, as Word
/// 2016 sets its own.
const ROLE_LINE: crate::word_style::LineSpacing =
    crate::word_style::LineSpacing::Auto(ambre_core::PrintLength::new(12.95));

/// The style a paragraph of `role` names when it names none of its own:
/// `default_style` for the body role, the style of the role otherwise.
pub(super) fn fallback_style(role: ParagraphRole, default_style: Option<&str>) -> Option<String> {
    match role {
        ParagraphRole::Body => default_style.map(str::to_owned),
        ParagraphRole::Heading(level) => Some(format!("Heading{}", level.get())),
        ParagraphRole::Title => Some("Title".to_owned()),
        ParagraphRole::Quote => Some("Quote".to_owned()),
        ParagraphRole::Code => Some("SourceCode".to_owned()),
    }
}

/// The prefix of the id a role style takes when a style of the document
/// holds the id of the role.
pub(crate) const RENAMED_ROLE: &str = "Ambre";

/// The ids the styles of `document` hold.
pub(super) fn taken_ids(document: &WordDocument) -> BTreeSet<String> {
    document
        .styles
        .iter()
        .map(|style| style.id.clone())
        .collect()
}

/// The id the writer gives the style of the role `id`: `id` itself, or `id`
/// under [`RENAMED_ROLE`] when a style of the document holds it.
pub(super) fn role_id(id: &str, taken: &BTreeSet<String>) -> String {
    if taken.contains(id) {
        format!("{RENAMED_ROLE}{id}")
    } else {
        id.to_owned()
    }
}

/// The ids of the role styles the paragraphs of `document` fall back on,
/// each paragraph that names no style of its own.
fn fallback_ids(document: &WordDocument) -> BTreeSet<String> {
    fn walk(blocks: &[Block], default_style: Option<&str>, ids: &mut BTreeSet<String>) {
        for block in blocks {
            match block {
                Block::Paragraph(paragraph) => one(paragraph, default_style, ids),
                Block::Table(table) => {
                    for cell in table.rows.iter().flat_map(|row| &row.cells) {
                        walk(&cell.blocks, None, ids);
                    }
                }
            }
        }
    }
    fn one(paragraph: &Paragraph, default_style: Option<&str>, ids: &mut BTreeSet<String>) {
        if paragraph.style.is_none() {
            ids.extend(fallback_style(paragraph.role, default_style));
        }
    }
    let mut ids = BTreeSet::new();
    walk(&document.body, None, &mut ids);
    for band in [&document.header, &document.footer].into_iter().flatten() {
        walk(band, None, &mut ids);
    }
    for note in &document.footnotes {
        walk(&note.blocks, Some("FootnoteText"), &mut ids);
    }
    for note in &document.endnotes {
        walk(&note.blocks, Some("EndnoteText"), &mut ids);
    }
    for paragraph in document.comments.iter().flat_map(|c| &c.paragraphs) {
        one(paragraph, Some("CommentText"), &mut ids);
    }
    ids
}

/// The style of the role that `id` names, under the id `written`.
/// Nothing for an id that names no role.
fn role_style(xml: &mut XmlWriter, id: &str, written: &str) {
    let open = |xml: &mut XmlWriter, name: &str| {
        let mut attrs = vec![("w:type", "paragraph"), ("w:styleId", written)];
        if id == "Normal" {
            attrs.push(("w:default", "1"));
        }
        xml.open("w:style", &attrs);
        xml.empty("w:name", &[("w:val", name)]);
        if id != "Normal" {
            xml.empty("w:basedOn", &[("w:val", "Normal")]);
        }
        xml.empty("w:qFormat", &[]);
    };
    let run = |xml: &mut XmlWriter, body: &dyn Fn(&mut XmlWriter)| {
        xml.open("w:rPr", &[]);
        body(xml);
        xml.close("w:rPr");
    };
    let heading = id
        .strip_prefix("Heading")
        .and_then(|level| level.parse::<u8>().ok())
        .filter(|level| (1..=9).contains(level));
    if let Some(level) = heading {
        let size = (34 - 2 * u32::from(level.min(6))).to_string();
        let outline = (level - 1).to_string();
        open(xml, &format!("heading {level}"));
        xml.open("w:pPr", &[]);
        xml.empty("w:keepNext", &[]);
        xml.empty("w:spacing", &[("w:before", "240"), ("w:after", "80")]);
        xml.empty("w:outlineLvl", &[("w:val", &outline)]);
        xml.close("w:pPr");
        run(xml, &|xml| {
            xml.empty("w:b", &[]);
            xml.empty("w:sz", &[("w:val", &size)]);
        });
        xml.close("w:style");
        return;
    }
    match id {
        "Normal" => open(xml, "Normal"),
        "Title" => {
            open(xml, "Title");
            run(xml, &|xml| xml.empty("w:sz", &[("w:val", "56")]));
        }
        "Quote" => {
            open(xml, "Quote");
            xml.open("w:pPr", &[]);
            xml.empty("w:ind", &[("w:left", "864"), ("w:right", "864")]);
            xml.close("w:pPr");
            run(xml, &|xml| xml.empty("w:i", &[]));
        }
        "SourceCode" => {
            open(xml, "Source Code");
            xml.open("w:pPr", &[]);
            xml.empty("w:spacing", &[("w:after", "0")]);
            xml.close("w:pPr");
            run(xml, &|xml| {
                xml.empty(
                    "w:rFonts",
                    &[("w:ascii", "Consolas"), ("w:hAnsi", "Consolas")],
                );
            });
        }
        "FootnoteText" | "EndnoteText" | "CommentText" => {
            let name = match id {
                "FootnoteText" => "footnote text",
                "EndnoteText" => "endnote text",
                _ => "annotation text",
            };
            open(xml, name);
            run(xml, &|xml| xml.empty("w:sz", &[("w:val", "20")]));
        }
        _ => return,
    }
    xml.close("w:style");
}

/// The character styles of the structures the writer draws, and the grid of
/// a table. A reader keeps each on its structure, never as a style of the
/// document.
fn structure_styles(xml: &mut XmlWriter) {
    let character = |xml: &mut XmlWriter, id: &str, name: &str, body: &dyn Fn(&mut XmlWriter)| {
        xml.open("w:style", &[("w:type", "character"), ("w:styleId", id)]);
        xml.empty("w:name", &[("w:val", name)]);
        xml.open("w:rPr", &[]);
        body(xml);
        xml.close("w:rPr");
        xml.close("w:style");
    };
    let raised = |xml: &mut XmlWriter| xml.empty("w:vertAlign", &[("w:val", "superscript")]);
    character(xml, "FootnoteReference", "footnote reference", &raised);
    character(xml, "EndnoteReference", "endnote reference", &raised);
    character(xml, "CommentReference", "annotation reference", &|xml| {
        xml.empty("w:sz", &[("w:val", "16")]);
    });
    character(xml, "Hyperlink", "Hyperlink", &|xml| {
        xml.empty("w:color", &[("w:val", "0563C1")]);
        xml.empty("w:u", &[("w:val", "single")]);
    });
    xml.open(
        "w:style",
        &[("w:type", "table"), ("w:styleId", "TableGrid")],
    );
    xml.empty("w:name", &[("w:val", "Table Grid")]);
    xml.open("w:tblPr", &[]);
    xml.open("w:tblBorders", &[]);
    for side in ["top", "left", "bottom", "right", "insideH", "insideV"] {
        xml.empty(
            &format!("w:{side}"),
            &[
                ("w:val", "single"),
                ("w:sz", "4"),
                ("w:space", "0"),
                ("w:color", "auto"),
            ],
        );
    }
    xml.close("w:tblBorders");
    xml.close("w:tblPr");
    xml.close("w:style");
}

/// One definition per list, its nine levels each counting as the first
/// paragraph at that level gave, or as the list's kind beneath.
pub(super) fn numbering(
    lists: &BTreeMap<WordId<ListInstance>, crate::write::context::ListLevels>,
) -> Payload<PartBytes> {
    let mut xml = XmlWriter::new();
    xml.open("w:numbering", &namespaces());
    for (id, levels) in lists {
        let definition = id.get().to_string();
        xml.open("w:abstractNum", &[("w:abstractNumId", &definition)]);
        xml.empty("w:multiLevelType", &[("w:val", "hybridMultilevel")]);
        let family = levels
            .iter()
            .flatten()
            .next()
            .map_or(ListKind::Bullet, |(kind, _)| *kind);
        for (level, held) in (0_u8..).zip(levels.iter()) {
            let (kind, marker) = held.unwrap_or((
                match family {
                    ListKind::Bullet => ListKind::Bullet,
                    ListKind::Numbered(_) => ListKind::Numbered(NumberFormat::Decimal),
                },
                None,
            ));
            let depth =
                Bounded::<ListDepth>::new(level).unwrap_or(Bounded::<ListDepth>::of_u8::<0>());
            let level = u32::from(level);
            let marker = marker.unwrap_or(MarkerText::plain(kind, depth));
            let (format, text) = match kind {
                ListKind::Bullet => ("bullet", marker.level_text(kind, depth)),
                ListKind::Numbered(format) => (
                    match format {
                        NumberFormat::Decimal => "decimal",
                        NumberFormat::LowerLetter => "lowerLetter",
                        NumberFormat::UpperLetter => "upperLetter",
                        NumberFormat::LowerRoman => "lowerRoman",
                        NumberFormat::UpperRoman => "upperRoman",
                    },
                    marker.level_text(kind, depth),
                ),
            };
            xml.open("w:lvl", &[("w:ilvl", &level.to_string())]);
            xml.empty("w:start", &[("w:val", "1")]);
            xml.empty("w:numFmt", &[("w:val", format)]);
            xml.empty("w:lvlText", &[("w:val", &text)]);
            xml.empty("w:lvlJc", &[("w:val", "left")]);
            xml.open("w:pPr", &[]);
            // The step the page draws, which the reader sets aside
            // (`is_stepped`).
            let indent = twips(LIST_STEP * f32::from(depth.get() + 1)).to_string();
            let hanging = twips(LIST_STEP).to_string();
            xml.empty("w:ind", &[("w:left", &indent), ("w:hanging", &hanging)]);
            xml.close("w:pPr");
            xml.close("w:lvl");
        }
        xml.close("w:abstractNum");
    }
    for id in lists.keys() {
        let id = id.get().to_string();
        xml.open("w:num", &[("w:numId", &id)]);
        xml.empty("w:abstractNumId", &[("w:val", &id)]);
        xml.close("w:num");
    }
    xml.close("w:numbering");
    xml.finish()
}

/// The unit tests of the `styles` module.
#[cfg(test)]
#[path = "styles_tests.rs"]
mod tests;
