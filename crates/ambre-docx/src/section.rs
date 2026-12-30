//! The sections of a document past the first
//! (`ambre-spec-prose-import-export.md section 3`).
//!
//! Word writes the settings of a section at its end, in its last paragraph.
//! The model opens each section on its settings instead, with the text that
//! follows them. So no paragraph carries them, and no cell can hold a section.

use ambre_core::{Bounded, Bounds, PrintLength, Refusal, Saturates};
use serde::{Deserialize, Serialize};

use crate::model::{Block, LineSpacing, PageSetup, Paragraph, WordDocument};
use crate::word_style::ParagraphFormat;

/// The number a section gives its first page: 0 to 9,999.
#[derive(Debug)]
pub enum PageStart {}

impl Bounds for PageStart {
    type Repr = u16;
    const MIN: u16 = 0;
    const MAX: u16 = 9_999;
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("PageStart");
    const REFUSAL: Refusal = Refusal::new("a first page number of ", " is outside 0 to 9999");
}

/// A file or a peer may name any number, and the nearest one is served.
impl Saturates for PageStart {}

/// How a section numbers its pages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PageNumbering {
    /// After the last number of the section before.
    #[default]
    Continue,
    /// From a number of its own.
    From(Bounded<PageStart>),
}

/// A section past the first: it starts a new page, on settings of its own.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WordSection {
    /// The page of the section, `None` when the file names none.
    pub page: Option<PageSetup>,
    /// The header of the section, `None` for the one of the section before.
    /// A section that shows none holds an empty one.
    pub header: Option<Vec<Block>>,
    /// The footer of the section, as [`Self::header`] is its header.
    pub footer: Option<Vec<Block>>,
    pub numbers: PageNumbering,
    pub body: Vec<Block>,
}

impl WordDocument {
    /// The text of each section, the first one ahead.
    #[cfg(feature = "codec")]
    pub(crate) fn bodies(&self) -> impl Iterator<Item = &Vec<Block>> {
        std::iter::once(&self.body).chain(self.sections.iter().map(|section| &section.body))
    }

    /// The header and the footer of each section that has its own.
    #[cfg(feature = "codec")]
    pub(crate) fn bands(&self) -> impl Iterator<Item = &Vec<Block>> {
        let later = self
            .sections
            .iter()
            .map(|part| (&part.header, &part.footer));
        std::iter::once((&self.header, &self.footer))
            .chain(later)
            .flat_map(|(header, footer)| header.iter().chain(footer))
    }

    /// Every list of blocks of the sections: the texts, then the bands.
    pub(crate) fn section_blocks_mut(&mut self) -> Vec<&mut Vec<Block>> {
        let mut bodies = vec![&mut self.body];
        let mut bands: Vec<&mut Vec<Block>> =
            self.header.iter_mut().chain(&mut self.footer).collect();
        for section in &mut self.sections {
            bodies.push(&mut section.body);
            bands.extend(section.header.iter_mut().chain(&mut section.footer));
        }
        bodies.append(&mut bands);
        bodies
    }
}

/// The paragraph a writer adds where a format needs one to carry a section
/// and the text holds none. It is one point high, so it shows nothing.
#[must_use]
pub fn carrier() -> Paragraph {
    Paragraph {
        format: ParagraphFormat {
            space_before: Some(PrintLength::ZERO),
            space_after: Some(PrintLength::ZERO),
            line: Some(LineSpacing::Exact(PrintLength::new(1.0))),
            ..ParagraphFormat::default()
        },
        ..Paragraph::default()
    }
}

/// Whether `paragraph` is a [`carrier`], which a reader leaves out.
#[must_use]
pub fn is_carrier(paragraph: &Paragraph) -> bool {
    let carrier = carrier().format;
    paragraph.inlines.is_empty()
        && paragraph.list.is_none()
        && (
            paragraph.format.space_before,
            paragraph.format.space_after,
            paragraph.format.line,
        ) == (carrier.space_before, carrier.space_after, carrier.line)
}
