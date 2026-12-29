//! The runs of a paragraph: text, links, pictures and their properties.

use ambre_core::Flag as _;

use crate::floating::{Beside, Side};
use crate::model::{
    BreakKind, Image, Inline, Link, LinkTarget, NoteKind, RevisionKind, Run, RunFormat,
    VerticalPosition, WordDate,
};
use crate::opc::RelTarget;
use crate::write::context::Context;
use crate::write::package::part;
use crate::write::values::{emu, half_points, hex};
use crate::xml::XmlWriter;
use crate::{rel, time};

impl Context {
    pub(super) fn inline(&mut self, xml: &mut XmlWriter, inline: &Inline) {
        match inline {
            Inline::Run(run) => write_run(xml, run),
            Inline::Break(kind) => {
                xml.open("w:r", &[]);
                match kind {
                    BreakKind::Line => xml.empty("w:br", &[]),
                    BreakKind::Page => xml.empty("w:br", &[("w:type", "page")]),
                    BreakKind::Column => xml.empty("w:br", &[("w:type", "column")]),
                }
                xml.close("w:r");
            }
            Inline::Tab => {
                xml.open("w:r", &[]);
                xml.empty("w:tab", &[]);
                xml.close("w:r");
            }
            Inline::NoteCall(kind, id) => {
                let (style, element) = match kind {
                    NoteKind::Footnote => ("FootnoteReference", "w:footnoteReference"),
                    NoteKind::Endnote => ("EndnoteReference", "w:endnoteReference"),
                };
                xml.open("w:r", &[]);
                xml.open("w:rPr", &[]);
                xml.empty("w:rStyle", &[("w:val", style)]);
                xml.close("w:rPr");
                xml.empty(element, &[("w:id", &id.get().to_string())]);
                xml.close("w:r");
            }
            Inline::CommentStart(id) => {
                xml.empty("w:commentRangeStart", &[("w:id", &id.get().to_string())]);
            }
            Inline::CommentEnd(id) => {
                let id = id.get().to_string();
                xml.empty("w:commentRangeEnd", &[("w:id", &id)]);
                // The mark Word draws in the margin follows the anchor's end.
                xml.open("w:r", &[]);
                xml.open("w:rPr", &[]);
                xml.empty("w:rStyle", &[("w:val", "CommentReference")]);
                xml.close("w:rPr");
                xml.empty("w:commentReference", &[("w:id", &id)]);
                xml.close("w:r");
            }
            Inline::Link(link) => self.link(xml, link),
            // A simple field, whose result a reader draws until it updates
            // the field (`ambre-spec-prose-import-export.md section 3`).
            Inline::Field(field) => {
                xml.open("w:fldSimple", &[("w:instr", field.kind.instruction())]);
                xml.open("w:r", &[]);
                run_properties(xml, &field.format, None);
                xml.open("w:t", &[]);
                xml.text(if field.shown.is_empty() {
                    "1"
                } else {
                    &field.shown
                });
                xml.close("w:t");
                xml.close("w:r");
                xml.close("w:fldSimple");
            }
            Inline::Image(image) => self.image(xml, image),
        }
    }

    fn link(&mut self, xml: &mut XmlWriter, link: &Link) {
        match &link.target {
            LinkTarget::External(url) => {
                let id = self.package.relate(
                    &self.source,
                    rel::HYPERLINK,
                    RelTarget::External(url.as_str().to_owned()),
                );
                xml.open("w:hyperlink", &[("r:id", id.as_str())]);
            }
            LinkTarget::Anchor(name) => xml.open("w:hyperlink", &[("w:anchor", name)]),
        }
        for run in &link.runs {
            write_run(xml, run);
        }
        xml.close("w:hyperlink");
    }

    fn image(&mut self, xml: &mut XmlWriter, image: &Image) {
        self.images += 1;
        let number = self.images.to_string();
        let name = part(&format!(
            "word/media/image{number}.{}",
            image.format.extension()
        ));
        self.package
            .default_type(image.format.extension(), image.format.media_type());
        self.package
            .part(name.clone(), None, image.bytes.clone().into_role());
        let id = self
            .package
            .relate(&self.source, rel::IMAGE, RelTarget::Part(name));
        let cx = emu(image.width);
        let cy = emu(image.height);
        let label = format!("Picture {number}");
        xml.open("w:r", &[]);
        xml.open("w:drawing", &[]);
        let frame = match &image.beside {
            Some(beside) => anchor(xml, beside),
            None => {
                xml.open(
                    "wp:inline",
                    &[
                        ("distT", "0"),
                        ("distB", "0"),
                        ("distL", "0"),
                        ("distR", "0"),
                    ],
                );
                "wp:inline"
            }
        };
        xml.empty("wp:extent", &[("cx", &cx), ("cy", &cy)]);
        if image.beside.is_some() {
            xml.empty("wp:wrapSquare", &[("wrapText", "bothSides")]);
        }
        xml.empty(
            "wp:docPr",
            &[
                ("id", &number),
                ("name", &label),
                ("descr", image.description.as_str()),
            ],
        );
        xml.open("a:graphic", &[]);
        xml.open(
            "a:graphicData",
            &[(
                "uri",
                "http://schemas.openxmlformats.org/drawingml/2006/picture",
            )],
        );
        xml.open("pic:pic", &[]);
        xml.open("pic:nvPicPr", &[]);
        xml.empty(
            "pic:cNvPr",
            &[
                ("id", &number),
                ("name", &label),
                ("descr", image.description.as_str()),
            ],
        );
        xml.empty("pic:cNvPicPr", &[]);
        xml.close("pic:nvPicPr");
        xml.open("pic:blipFill", &[]);
        xml.empty("a:blip", &[("r:embed", id.as_str())]);
        xml.open("a:stretch", &[]);
        xml.empty("a:fillRect", &[]);
        xml.close("a:stretch");
        xml.close("pic:blipFill");
        xml.open("pic:spPr", &[]);
        xml.open("a:xfrm", &[]);
        xml.empty("a:off", &[("x", "0"), ("y", "0")]);
        xml.empty("a:ext", &[("cx", &cx), ("cy", &cy)]);
        xml.close("a:xfrm");
        xml.open("a:prstGeom", &[("prst", "rect")]);
        xml.empty("a:avLst", &[]);
        xml.close("a:prstGeom");
        xml.close("pic:spPr");
        xml.close("pic:pic");
        xml.close("a:graphicData");
        xml.close("a:graphic");
        xml.close(frame);
        xml.close("w:drawing");
        xml.close("w:r");
    }
}

/// Open the frame of a picture at the top of its paragraph, with the text
/// beside it. Answers its tag.
fn anchor(xml: &mut XmlWriter, beside: &Beside) -> &'static str {
    let distance = emu(beside.distance);
    let (left, right, side) = match beside.side {
        Side::Left => ("0", distance.as_str(), "left"),
        Side::Right => (distance.as_str(), "0", "right"),
    };
    xml.open(
        "wp:anchor",
        &[
            ("distT", "0"),
            ("distB", &distance),
            ("distL", left),
            ("distR", right),
            ("simplePos", "0"),
            ("relativeHeight", "1"),
            ("behindDoc", "0"),
            ("locked", "0"),
            ("layoutInCell", "1"),
            ("allowOverlap", "0"),
        ],
    );
    xml.empty("wp:simplePos", &[("x", "0"), ("y", "0")]);
    xml.open("wp:positionH", &[("relativeFrom", "column")]);
    xml.leaf("wp:align", &[], side);
    xml.close("wp:positionH");
    xml.open("wp:positionV", &[("relativeFrom", "paragraph")]);
    xml.leaf("wp:posOffset", &[], "0");
    xml.close("wp:positionV");
    "wp:anchor"
}

/// The date attributes of an annotation. `w:date` holds the wall time, with
/// the `Z` Word expects. `w16du:dateUtc` holds the true instant, when the
/// model knows it.
pub(super) fn date_attrs(date: Option<WordDate>) -> Vec<(&'static str, String)> {
    match date {
        None => Vec::new(),
        Some(WordDate::Floating(wall)) => vec![("w:date", time::format(wall))],
        Some(WordDate::Zoned { utc, wall }) => vec![
            ("w:date", time::format(wall)),
            ("w16du:dateUtc", time::format(utc)),
        ],
    }
}

/// One run, inside the tracked change it belongs to.
fn write_run(xml: &mut XmlWriter, run: &Run) {
    let wrapper = run.revision.as_ref().map(|revision| {
        let tag = match revision.kind {
            RevisionKind::Insertion => "w:ins",
            RevisionKind::Deletion => "w:del",
        };
        let id = revision.id.get().to_string();
        let mut attrs = vec![("w:id", id), ("w:author", revision.author.clone())];
        attrs.extend(date_attrs(revision.date));
        (tag, attrs)
    });
    if let Some((tag, attrs)) = &wrapper {
        let attrs: Vec<(&str, &str)> = attrs.iter().map(|(k, v)| (*k, v.as_str())).collect();
        xml.open(tag, &attrs);
    }
    xml.open("w:r", &[]);
    run_properties(
        xml,
        &run.format,
        run.style.as_ref().map(|style| style.as_str()),
    );
    let deleted = run
        .revision
        .as_ref()
        .is_some_and(|revision| revision.kind == RevisionKind::Deletion);
    let tag = if deleted { "w:delText" } else { "w:t" };
    // A tab is its own element. Word reads a tab character inside `w:t` as
    // white space, so the text after it would not move to a stop.
    for (index, piece) in run.text.split('\t').enumerate() {
        if index > 0 {
            xml.empty("w:tab", &[]);
        }
        if !piece.is_empty() {
            xml.leaf(tag, &[("xml:space", "preserve")], piece);
        }
    }
    xml.close("w:r");
    if let Some((tag, _)) = wrapper {
        xml.close(tag);
    }
}

/// The `w:rPr` of a run or a style: the character style it names first, as
/// the schema orders it, then each property the format sets.
pub(super) fn run_properties(xml: &mut XmlWriter, format: &RunFormat, style: Option<&str>) {
    if *format == RunFormat::default() && style.is_none() {
        return;
    }
    xml.open("w:rPr", &[]);
    if let Some(style) = style {
        xml.empty("w:rStyle", &[("w:val", style)]);
    }
    if let Some(font) = &format.font {
        xml.empty(
            "w:rFonts",
            &[
                ("w:ascii", font),
                ("w:hAnsi", font),
                ("w:cs", font),
                ("w:eastAsia", font),
            ],
        );
    }
    match format.bold {
        Some(ambre_core::Weight::Bold) => xml.empty("w:b", &[]),
        // A regular weight turns off the bold of the style, as the slant and
        // the two lines below turn off theirs (`ambre-spec-prose-import-export.md section 3`).
        Some(ambre_core::Weight::Regular) => xml.empty("w:b", &[("w:val", "0")]),
        None => {}
    }
    match format.italic {
        Some(ambre_core::Slant::Italic) => xml.empty("w:i", &[]),
        Some(ambre_core::Slant::Upright) => xml.empty("w:i", &[("w:val", "0")]),
        None => {}
    }
    if format.casing.as_bool() {
        xml.empty("w:caps", &[]);
    }
    match format.strike {
        Some(ambre_core::Strikethrough::Struck) => xml.empty("w:strike", &[]),
        Some(ambre_core::Strikethrough::Plain) => xml.empty("w:strike", &[("w:val", "0")]),
        None => {}
    }
    if let Some(color) = format.color {
        xml.empty("w:color", &[("w:val", &hex(color))]);
    }
    if let Some(size) = format.size {
        xml.empty("w:sz", &[("w:val", &half_points(size))]);
    }
    if let Some(line) = format.underline {
        let line = if line.as_bool() { "single" } else { "none" };
        xml.empty("w:u", &[("w:val", line)]);
    }
    if let Some(fill) = format.fill {
        xml.empty(
            "w:shd",
            &[
                ("w:val", "clear"),
                ("w:color", "auto"),
                ("w:fill", &hex(fill)),
            ],
        );
    }
    match format.position {
        VerticalPosition::Baseline => {}
        VerticalPosition::Superscript => xml.empty("w:vertAlign", &[("w:val", "superscript")]),
        VerticalPosition::Subscript => xml.empty("w:vertAlign", &[("w:val", "subscript")]),
    }
    xml.close("w:rPr");
}
