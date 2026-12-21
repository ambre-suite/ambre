//! A Word header or footer read into the form
//! (`4-Prose/features/ambre-spec-prose-import-export.md section 3`).
//!
//! The form holds one line per band. The reader keeps the first line that
//! shows anything, and reports the rest as approximated.

use ambre_docx::model::{Block, Inline, Paragraph};

use crate::{FormReport, IrBand, IrBandPart, UnsupportedFeature};

/// The line of a header or a footer: the first paragraph of the band that
/// shows anything, its text and its page fields (`PROSE-IO-165`). A band
/// holds one line, so a second line, a table or a picture is named
/// approximated.
pub(super) fn band(blocks: &[Block], warnings: &mut FormReport) -> IrBand {
    let shows = |paragraph: &&Paragraph| {
        paragraph.inlines.iter().any(|inline| match inline {
            Inline::Run(run) => !run.text.trim().is_empty(),
            Inline::Field(_) | Inline::Image(_) => true,
            Inline::Link(link) => link.runs.iter().any(|run| !run.text.trim().is_empty()),
            _ => false,
        })
    };
    let mut lines = blocks.iter().filter_map(|block| match block {
        Block::Paragraph(paragraph) => Some(paragraph),
        _ => None,
    });
    let first = lines.by_ref().find(shows);
    let mut lost = lines.any(|paragraph| shows(&paragraph))
        || blocks
            .iter()
            .any(|block| !matches!(block, Block::Paragraph(_)));
    let mut parts: Vec<IrBandPart> = Vec::new();
    let push_text = |parts: &mut Vec<IrBandPart>, text: &str| match parts.last_mut() {
        Some(IrBandPart::Text(held)) => held.push_str(text),
        _ => parts.push(IrBandPart::Text(text.to_owned())),
    };
    for inline in first.map_or(&[][..], |paragraph| &paragraph.inlines) {
        match inline {
            Inline::Run(run) => push_text(&mut parts, &run.text),
            Inline::Link(link) => {
                for run in &link.runs {
                    push_text(&mut parts, &run.text);
                }
            }
            Inline::Tab => push_text(&mut parts, "\t"),
            Inline::Field(field) => parts.push(IrBandPart::Field(field.kind)),
            Inline::Image(_) => lost = true,
            _ => {}
        }
    }
    if lost {
        warnings.approximated(UnsupportedFeature::HeaderAndFooter);
    }
    // The space at either end of the line shows nothing.
    if let Some(IrBandPart::Text(text)) = parts.last_mut() {
        text.truncate(text.trim_end().len());
    }
    if let Some(IrBandPart::Text(text)) = parts.first_mut() {
        *text = text.trim_start().to_owned();
    }
    parts.retain(|part| !matches!(part, IrBandPart::Text(text) if text.is_empty()));
    IrBand {
        align: first.and_then(|paragraph| paragraph.align),
        parts,
        height: ambre_core::PrintLength::ZERO,
    }
}
