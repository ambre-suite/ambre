//! The sections of the body: the settings Word reads at the end of each one
//! (`ambre-spec-prose-import-export.md section 3`).

use ambre_core::{PrintLength, Pt};

use crate::model::{Block, Orientation, PageNumbering, PageSetup, WordDocument};
use crate::opc::RelId;
use crate::rel;
use crate::section::carrier;
use crate::write::context::Context;
use crate::write::package::{TYPE_FOOTER, TYPE_HEADER};
use crate::write::values::twips;
use crate::xml::XmlWriter;

/// The settings of one section, `w:sectPr`.
pub(super) struct Settings {
    page: Option<PageSetup>,
    header: Option<RelId>,
    footer: Option<RelId>,
    /// The heights of the bands the section draws, its own or those of the
    /// section before.
    heights: (Option<PrintLength<Pt>>, Option<PrintLength<Pt>>),
    numbers: PageNumbering,
}

/// The settings of each section of `document`, in order, with the part of
/// each header and each footer written.
pub(super) fn settings(context: &mut Context, document: &WordDocument) -> Vec<Settings> {
    let first = (
        document.page,
        document.header.as_deref(),
        document.footer.as_deref(),
        PageNumbering::Continue,
    );
    let later = document.sections.iter().map(|section| {
        (
            section.page,
            section.header.as_deref(),
            section.footer.as_deref(),
            section.numbers,
        )
    });
    let mut heights = (None, None);
    let (mut headers, mut footers) = (0_u32, 0_u32);
    let height = |blocks: &[Block]| crate::bands::band_height(document, blocks);
    std::iter::once(first)
        .chain(later)
        .map(|(page, header, footer, numbers)| {
            // Each band stands close enough to the edge to stay inside its
            // margin, so the margin read back is the one written.
            let header = header.map(|blocks| {
                heights.0 = Some(height(blocks));
                headers += 1;
                context.band(
                    rel::HEADER,
                    &format!("header{headers}.xml"),
                    TYPE_HEADER,
                    blocks,
                )
            });
            let footer = footer.map(|blocks| {
                heights.1 = Some(height(blocks));
                footers += 1;
                context.band(
                    rel::FOOTER,
                    &format!("footer{footers}.xml"),
                    TYPE_FOOTER,
                    blocks,
                )
            });
            Settings {
                page,
                header,
                footer,
                heights,
                numbers,
            }
        })
        .collect()
}

/// The text of each section, the settings of each but the last in its last
/// paragraph. Those of the last stand at the end of the body.
pub(super) fn body(
    context: &mut Context,
    xml: &mut XmlWriter,
    document: &WordDocument,
    settings: Vec<Settings>,
) {
    let mut left = settings.len();
    for (blocks, settings) in document.bodies().zip(settings) {
        left -= 1;
        if left == 0 {
            context.blocks(xml, blocks);
            // A document of one section that names nothing writes nothing.
            if !document.sections.is_empty() || !settings.is_empty() {
                settings.write(xml);
            }
        } else if let Some((Block::Paragraph(last), before)) = blocks.split_last()
            && !crate::section::is_carrier(last)
        {
            context.blocks(xml, before);
            context.closing = Some(settings);
            context.blocks(xml, &[Block::Paragraph(last.clone())]);
        } else {
            // A table ends the section, or it holds no text: Word needs a
            // paragraph to carry the settings.
            context.blocks(xml, blocks);
            context.closing = Some(settings);
            context.blocks(xml, &[Block::Paragraph(carrier())]);
        }
    }
}

impl Settings {
    fn is_empty(&self) -> bool {
        self.page.is_none() && self.header.is_none() && self.footer.is_none()
    }

    /// Write the element, its children in the order of the schema.
    pub(super) fn write(&self, xml: &mut XmlWriter) {
        xml.open("w:sectPr", &[]);
        for (tag, id) in [
            ("w:headerReference", &self.header),
            ("w:footerReference", &self.footer),
        ] {
            if let Some(id) = id {
                xml.empty(tag, &[("w:type", "default"), ("r:id", id.as_str())]);
            }
        }
        if let Some(page) = &self.page {
            let mut size = vec![("w:w", twips(page.width)), ("w:h", twips(page.height))];
            if page.orientation == Orientation::Landscape {
                size.push(("w:orient", "landscape".to_owned()));
            }
            empty(xml, "w:pgSz", &size);
            let margins = [
                ("w:top", twips(page.margins.top)),
                ("w:right", twips(page.margins.right)),
                ("w:bottom", twips(page.margins.bottom)),
                ("w:left", twips(page.margins.left)),
                ("w:header", distance(page.margins.top, self.heights.0)),
                ("w:footer", distance(page.margins.bottom, self.heights.1)),
                ("w:gutter", "0".to_owned()),
            ];
            empty(xml, "w:pgMar", &margins);
        }
        if let PageNumbering::From(start) = self.numbers {
            xml.empty("w:pgNumType", &[("w:start", &start.get().to_string())]);
        }
        xml.close("w:sectPr");
    }
}

fn empty(xml: &mut XmlWriter, tag: &str, attrs: &[(&str, String)]) {
    let attrs: Vec<(&str, &str)> = attrs.iter().map(|(k, v)| (*k, v.as_str())).collect();
    xml.empty(tag, &attrs);
}

/// The distance of a band from the edge of the paper. It is Word's 708
/// twips, or less when the band would reach past its margin. It rounds down
/// to the twip (`ambre-spec-prose-import-export.md section 3`).
fn distance(margin: PrintLength<Pt>, height: Option<PrintLength<Pt>>) -> String {
    const TWIPS_PER_PT: f32 = 20.0;
    let room = height.map_or(f32::INFINITY, |height| (margin - height).get());
    let points = (708.0 / TWIPS_PER_PT).min(room).max(0.0);
    ((points * TWIPS_PER_PT).floor() as u32).to_string()
}
