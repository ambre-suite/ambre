//! The styles part and the numbering part.

use std::collections::BTreeMap;

use ambre_core::Payload;

use crate::model::{ListInstance, ListKind, NumberFormat, WordId};
use crate::opc::PartBytes;
use crate::write::package::namespaces;
use crate::xml::XmlWriter;

/// The styles every written document carries: the roles of the model, the
/// marks of the notes and the comments, and the grid of a table.
pub(super) fn styles() -> Payload<PartBytes> {
    let mut xml = XmlWriter::new();
    xml.open("w:styles", &namespaces());
    xml.open("w:docDefaults", &[]);
    xml.open("w:rPrDefault", &[]);
    xml.open("w:rPr", &[]);
    xml.empty("w:sz", &[("w:val", "22")]);
    xml.close("w:rPr");
    xml.close("w:rPrDefault");
    xml.open("w:pPrDefault", &[]);
    xml.open("w:pPr", &[]);
    xml.empty(
        "w:spacing",
        &[
            ("w:after", "160"),
            ("w:line", "259"),
            ("w:lineRule", "auto"),
        ],
    );
    xml.close("w:pPr");
    xml.close("w:pPrDefault");
    xml.close("w:docDefaults");

    let paragraph = |xml: &mut XmlWriter, id: &str, name: &str, body: &dyn Fn(&mut XmlWriter)| {
        let mut attrs = vec![("w:type", "paragraph"), ("w:styleId", id)];
        if id == "Normal" {
            attrs.push(("w:default", "1"));
        }
        xml.open("w:style", &attrs);
        xml.empty("w:name", &[("w:val", name)]);
        if id != "Normal" {
            xml.empty("w:basedOn", &[("w:val", "Normal")]);
        }
        xml.empty("w:qFormat", &[]);
        body(xml);
        xml.close("w:style");
    };
    paragraph(&mut xml, "Normal", "Normal", &|_| {});
    for level in 1..=9_u8 {
        let id = format!("Heading{level}");
        let name = format!("heading {level}");
        let size = (34 - 2 * u32::from(level.min(6))).to_string();
        let outline = (level - 1).to_string();
        paragraph(&mut xml, &id, &name, &|xml| {
            xml.open("w:pPr", &[]);
            xml.empty("w:keepNext", &[]);
            xml.empty("w:spacing", &[("w:before", "240"), ("w:after", "80")]);
            xml.empty("w:outlineLvl", &[("w:val", &outline)]);
            xml.close("w:pPr");
            xml.open("w:rPr", &[]);
            xml.empty("w:b", &[]);
            xml.empty("w:sz", &[("w:val", &size)]);
            xml.close("w:rPr");
        });
    }
    paragraph(&mut xml, "Title", "Title", &|xml| {
        xml.open("w:rPr", &[]);
        xml.empty("w:sz", &[("w:val", "56")]);
        xml.close("w:rPr");
    });
    paragraph(&mut xml, "Quote", "Quote", &|xml| {
        xml.open("w:pPr", &[]);
        xml.empty("w:ind", &[("w:left", "864"), ("w:right", "864")]);
        xml.close("w:pPr");
        xml.open("w:rPr", &[]);
        xml.empty("w:i", &[]);
        xml.close("w:rPr");
    });
    paragraph(&mut xml, "SourceCode", "Source Code", &|xml| {
        xml.open("w:pPr", &[]);
        xml.empty("w:spacing", &[("w:after", "0")]);
        xml.close("w:pPr");
        xml.open("w:rPr", &[]);
        xml.empty(
            "w:rFonts",
            &[("w:ascii", "Consolas"), ("w:hAnsi", "Consolas")],
        );
        xml.close("w:rPr");
    });
    for (id, name) in [
        ("FootnoteText", "footnote text"),
        ("EndnoteText", "endnote text"),
        ("CommentText", "annotation text"),
    ] {
        paragraph(&mut xml, id, name, &|xml| {
            xml.open("w:rPr", &[]);
            xml.empty("w:sz", &[("w:val", "20")]);
            xml.close("w:rPr");
        });
    }
    let character = |xml: &mut XmlWriter, id: &str, name: &str, body: &dyn Fn(&mut XmlWriter)| {
        xml.open("w:style", &[("w:type", "character"), ("w:styleId", id)]);
        xml.empty("w:name", &[("w:val", name)]);
        xml.open("w:rPr", &[]);
        body(xml);
        xml.close("w:rPr");
        xml.close("w:style");
    };
    let raised = |xml: &mut XmlWriter| xml.empty("w:vertAlign", &[("w:val", "superscript")]);
    character(&mut xml, "FootnoteReference", "footnote reference", &raised);
    character(&mut xml, "EndnoteReference", "endnote reference", &raised);
    character(
        &mut xml,
        "CommentReference",
        "annotation reference",
        &|xml| {
            xml.empty("w:sz", &[("w:val", "16")]);
        },
    );
    character(&mut xml, "Hyperlink", "Hyperlink", &|xml| {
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
    xml.close("w:styles");
    xml.finish()
}

/// One definition per list, its nine levels each counting as the first
/// paragraph at that level gave, or as the list's kind beneath.
pub(super) fn numbering(
    lists: &BTreeMap<WordId<ListInstance>, [Option<ListKind>; 9]>,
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
            .copied()
            .unwrap_or(ListKind::Bullet);
        for (level, kind) in (0_u32..).zip(levels.iter()) {
            let kind = kind.unwrap_or(match family {
                ListKind::Bullet => ListKind::Bullet,
                ListKind::Numbered(_) => ListKind::Numbered(NumberFormat::Decimal),
            });
            let (format, text) = match kind {
                ListKind::Bullet => ("bullet", "\u{2022}".to_owned()),
                ListKind::Numbered(format) => (
                    match format {
                        NumberFormat::Decimal => "decimal",
                        NumberFormat::LowerLetter => "lowerLetter",
                        NumberFormat::UpperLetter => "upperLetter",
                        NumberFormat::LowerRoman => "lowerRoman",
                        NumberFormat::UpperRoman => "upperRoman",
                    },
                    format!("%{}.", level + 1),
                ),
            };
            xml.open("w:lvl", &[("w:ilvl", &level.to_string())]);
            xml.empty("w:start", &[("w:val", "1")]);
            xml.empty("w:numFmt", &[("w:val", format)]);
            xml.empty("w:lvlText", &[("w:val", &text)]);
            xml.empty("w:lvlJc", &[("w:val", "left")]);
            xml.open("w:pPr", &[]);
            let indent = (720 * (level + 1)).to_string();
            xml.empty("w:ind", &[("w:left", &indent), ("w:hanging", "360")]);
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
