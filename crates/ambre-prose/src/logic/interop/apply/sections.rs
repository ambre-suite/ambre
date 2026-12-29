//! The sections of a document through a file. The walk reads the settings of a
//! section break, and an import gives them to the breaks it wrote
//! (`features/ambre-spec-prose-import-export.md section 3`).

use ambre_core::{Flag as _, Mm, PrintLength, Pt};
use ambre_prose_form::style_model::{Margins, Orientation, PageSetup};
use ambre_prose_form::{IrBand, IrSection, IrSectionBands};
use loro::{LoroTree, TreeID};

use super::write::ImportWriter;
use crate::logic::ProseState;
use crate::logic::document::section::{self, Section};
use crate::logic::document::{self, AttrKey, RefusalCause, WriteError};
use crate::logic::interop::IrBlock;
use crate::message::{BandState, PageNumbering, SectionBands};

/// The height of the line of the header, and of that of the footer, for each
/// one that shows.
type BandLines = (Option<PrintLength<Pt>>, Option<PrintLength<Pt>>);

/// The Word page of the document's page format (`PROSE-IO-155`), to the
/// twentieth of a point Word counts in. A page read from a file leaves as the
/// file gave it, not as its millimetres round back.
pub(super) fn page_setup(page: &document::PageFormat) -> PageSetup {
    let pt = |length: PrintLength<Mm>| {
        let twips = (length.in_unit::<Pt>().get() * 20.0).round();
        PrintLength::<Pt>::new(twips / 20.0)
    };
    PageSetup {
        width: pt(page.width),
        height: pt(page.height),
        margins: Margins {
            top: pt(page.margin_top),
            bottom: pt(page.margin_bottom),
            left: pt(page.margin_left),
            right: pt(page.margin_right),
        },
        orientation: if page.width > page.height {
            Orientation::Landscape
        } else {
            Orientation::Portrait
        },
    }
}

/// The page a file gives, as the document stores it. The margin of a file
/// holds its band, which a Prose band takes inside the margins. So the margin
/// gives back the height of the line, kept to the twip (`PROSE-IO-166`).
pub(super) fn landed_page(page: &PageSetup, lines: BandLines) -> document::PageFormat {
    let less = |margin: PrintLength<Pt>, line: Option<PrintLength<Pt>>| {
        let kept = line.map_or(margin, |line| {
            let left = (margin.get() - line.get()).max(0.0);
            PrintLength::new((left * 20.0).round() / 20.0)
        });
        kept.in_unit::<Mm>()
    };
    document::PageFormat {
        width: page.width.in_unit::<Mm>(),
        height: page.height.in_unit::<Mm>(),
        margin_top: less(page.margins.top, lines.0),
        margin_bottom: less(page.margins.bottom, lines.1),
        margin_left: page.margins.left.in_unit::<Mm>(),
        margin_right: page.margins.right.in_unit::<Mm>(),
    }
}

impl ProseState {
    /// The line of a band as the form carries it, with the height Prose
    /// draws it at. A Word export gives that height back to the margin
    /// (`PROSE-IO-166`).
    pub(super) fn walked_band(&self, shown: BandState, band: &document::Band) -> Option<IrBand> {
        let mut ir =
            document::band::ir_band(&self.doc, &self.roots, band, self.document_name.as_ref())
                .filter(|_| shown == BandState::On)?;
        if let Some(id) = &band.block {
            ir.height = self.band_line(id);
        }
        Some(ir)
    }

    /// The section the block `id` opens after `current`, which becomes the
    /// new one (`PROSE-IO-215`). `None` for a block that opens none.
    pub(super) fn walk_section(
        &self,
        tree: &LoroTree,
        id: &TreeID,
        current: &mut Section,
    ) -> Option<IrBlock> {
        if !section::opens_part(tree, id) {
            return None;
        }
        *current = section::section_after(tree, id, current);
        let bands = &current.bands;
        Some(IrBlock::SectionBreak(Box::new(IrSection {
            page: Some(page_setup(&current.page)),
            bands: match current.source {
                SectionBands::AsBefore => IrSectionBands::AsBefore,
                SectionBands::Own => IrSectionBands::Own {
                    header: self.walked_band(bands.header_enabled, &bands.header),
                    footer: self.walked_band(bands.footer_enabled, &bands.footer),
                },
            },
            numbers: current.numbers,
        })))
    }

    /// The height of the line of each band of `bands` that shows.
    pub(super) fn band_lines(&self, bands: &document::Bands) -> BandLines {
        let line = |shown: BandState, band: &document::Band| {
            band.block
                .filter(|_| shown == BandState::On)
                .map(|id| self.band_line(&id))
        };
        (
            line(bands.header_enabled, &bands.header),
            line(bands.footer_enabled, &bands.footer),
        )
    }

    /// Give each section break the import wrote the settings of the file
    /// (`PROSE-IO-215`). It runs once the last block and the bands of the
    /// document stand, since a section may draw those of the one before.
    ///
    /// # Errors
    /// The refusal of the engine, or of the tree.
    pub(super) fn write_imported_sections(&self, writer: &ImportWriter) -> Result<(), WriteError> {
        let Some((opening, _)) = writer.sections.first() else {
            return Ok(());
        };
        let tree = document::blocks(&self.doc);
        let attrs_of = |id: &TreeID| {
            document::node_of(&tree, id)
                .and_then(|node| document::attrs_at(&node))
                .ok_or(WriteError::Refused(RefusalCause::AttrMapRefused))
        };
        for (id, held) in &writer.sections {
            let attrs = attrs_of(id)?;
            if let IrSectionBands::Own { header, footer } = &held.bands {
                attrs.insert(AttrKey::OwnBands, SectionBands::Own.as_bool())?;
                for (key, band) in [(AttrKey::Header, header), (AttrKey::Footer, footer)] {
                    if let Some(band) = band {
                        let (block, register) = section::band_slot(&attrs, key)
                            .ok_or(WriteError::Refused(RefusalCause::BandBlockUnnamed))?;
                        self.write_band_line(&block, &register, band)?;
                    }
                }
            }
            if let PageNumbering::From(start) = held.numbers {
                attrs.insert(AttrKey::NumStart, i64::from(start.get()))?;
            }
        }
        // Each section as it reads now, the bands it draws resolved.
        let sections = self.sections();
        let mut page = sections
            .iter()
            .take_while(|part| part.opened_by.as_ref() != Some(opening))
            .last()
            .map_or_else(|| self.page_format(), |part| part.page);
        let landed = sections
            .iter()
            .skip_while(|part| part.opened_by.as_ref() != Some(opening));
        for ((id, held), part) in writer.sections.iter().zip(landed) {
            // A page that leaves no room for text keeps the one before.
            page = held
                .page
                .map(|wanted| landed_page(&wanted, self.band_lines(&part.bands)))
                .filter(document::PageFormat::has_content_floor)
                .unwrap_or(page);
            section::write_page(&attrs_of(id)?, page)?;
        }
        Ok(())
    }
}
