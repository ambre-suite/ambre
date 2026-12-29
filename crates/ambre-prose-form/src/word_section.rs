//! The sections of a document, between the form and the Word model
//! (`4-Prose/features/ambre-spec-prose-import-export.md section 3`).
//!
//! The form breaks its blocks where a section starts. The Word model holds
//! the blocks of each section beside its settings.

use ambre_core::{PrintLength, Pt};
use ambre_docx::model::{Block, Inline, PageSetup, Paragraph, Run, RunFormat, WordSection};

use crate::{IrBand, IrBlock, IrSection, IrSectionBands};

/// The height of the line of the header and of the footer a section draws,
/// for each one it shows.
pub(super) type BandHeights = (Option<PrintLength<Pt>>, Option<PrintLength<Pt>>);

/// The height of the line of each band.
pub(super) fn heights(header: Option<&IrBand>, footer: Option<&IrBand>) -> BandHeights {
    (
        header.map(|band| band.height),
        footer.map(|band| band.height),
    )
}

/// The page with the room its bands take in Word. A Prose band stands inside
/// the margins and a Word band in them: the margin takes the height of the
/// line back (`PROSE-IO-166`).
pub(super) fn with_bands(mut page: PageSetup, heights: BandHeights) -> PageSetup {
    let more = |margin: PrintLength<Pt>, height: Option<PrintLength<Pt>>| {
        height.map_or(margin, |height| {
            PrintLength::new(margin.get() + height.get())
        })
    };
    page.margins.top = more(page.margins.top, heights.0);
    page.margins.bottom = more(page.margins.bottom, heights.1);
    page
}

/// The blocks ahead of the first section break, then each break with the
/// blocks after it.
pub(super) fn parted(blocks: &[IrBlock]) -> (&[IrBlock], Vec<(&IrSection, &[IrBlock])>) {
    let mut parts = blocks.split(|block| matches!(block, IrBlock::SectionBreak(_)));
    let first = parts.next().unwrap_or_default();
    let breaks = blocks.iter().filter_map(|block| match block {
        IrBlock::SectionBreak(section) => Some(section.as_ref()),
        _ => None,
    });
    (first, breaks.zip(parts).collect())
}

/// A section of the Word model with its text. `drawn` holds the heights of
/// the bands of the section before, and then those of this one
/// (`PROSE-IO-215`).
pub(super) fn word_section(
    section: &IrSection,
    drawn: &mut BandHeights,
    body: Vec<Block>,
) -> WordSection {
    // Word reads a band a section does not name as the one before. So a
    // section that shows none names an empty one.
    let own = |shown: Option<&IrBand>| {
        Some(shown.map_or_else(|| vec![Block::Paragraph(Paragraph::default())], band))
    };
    let (header, footer) = match &section.bands {
        IrSectionBands::AsBefore => (None, None),
        IrSectionBands::Own { header, footer } => {
            *drawn = heights(header.as_ref(), footer.as_ref());
            (own(header.as_ref()), own(footer.as_ref()))
        }
    };
    WordSection {
        page: section.page.map(|page| with_bands(page, *drawn)),
        header,
        footer,
        numbers: section.numbers,
        body,
    }
}

/// The bands a section of the Word model draws, as the form holds them.
/// `drawn` holds those of the section before, and then those of this one.
///
/// Word names each of the two apart, and Prose the pair. A section that names
/// one alone takes a copy of the other.
pub(super) fn read_bands(
    (header, footer): (Option<IrBand>, Option<IrBand>),
    drawn: &mut (Option<IrBand>, Option<IrBand>),
) -> IrSectionBands {
    if header.is_none() && footer.is_none() {
        return IrSectionBands::AsBefore;
    }
    // A band that shows nothing is one the section does not show.
    let own = |named: Option<IrBand>, before: Option<IrBand>| match named {
        Some(band) => Some(band).filter(|band| !band.parts.is_empty()),
        None => before,
    };
    let (header_before, footer_before) = drawn.clone();
    *drawn = (own(header, header_before), own(footer, footer_before));
    IrSectionBands::Own {
        header: drawn.0.clone(),
        footer: drawn.1.clone(),
    }
}

/// The Word paragraph of the line of a band (`PROSE-IO-165`).
pub(super) fn band(band: &IrBand) -> Vec<Block> {
    let inlines = band
        .parts
        .iter()
        .map(|part| match part {
            crate::IrBandPart::Text(text) => Inline::Run(Run::plain(text.clone())),
            crate::IrBandPart::Field(kind) => Inline::Field(ambre_docx::model::Field {
                kind: *kind,
                format: RunFormat::default(),
                shown: String::new(),
            }),
        })
        .collect();
    vec![Block::Paragraph(Paragraph {
        align: band.align,
        inlines,
        ..Paragraph::default()
    })]
}
