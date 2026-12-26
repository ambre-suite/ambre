//! The part of a document a section break opens: its page, its bands and its
//! page numbers (`ambre-spec-prose-schema.md section 5`).

use super::band::{BandState, FirstPage};
use ambre_core::{Bounded, Bounds, Mm, PrintLength, Refusal, Saturates};

/// The number a part gives its first page: 0 to 9,999.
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

/// How a part numbers its pages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PageNumbering {
    /// After the last number of the part before.
    #[default]
    Continue,
    /// From a number of its own.
    From(Bounded<PageStart>),
}

/// Whose header and footer a part draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SectionBands {
    /// Those of the part before.
    #[default]
    AsBefore,
    /// Its own.
    Own,
}

impl SectionBands {
    /// The bands a stored switch names.
    #[must_use]
    pub fn own_if(own: bool) -> Self {
        if own { Self::Own } else { Self::AsBefore }
    }

    /// The switch as the document stores it.
    #[must_use]
    pub fn are_own(self) -> bool {
        self == Self::Own
    }
}

/// One margin of a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageMargin {
    Top,
    Bottom,
    Left,
    Right,
}

/// One change of the part a section break opens. Each writes its own key, so
/// two members who change two settings at once keep both (`PROSE-183`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SectionEdit {
    /// The sheet: its two sides, which give its orientation.
    Sheet {
        width: PrintLength<Mm>,
        height: PrintLength<Mm>,
    },
    Margin {
        margin: PageMargin,
        to: PrintLength<Mm>,
    },
    Bands(SectionBands),
    /// Whether the header of the part shows, under bands of its own.
    Header(BandState),
    /// Whether the footer of the part shows, under bands of its own.
    Footer(BandState),
    /// Whether the first page of the part has bands of its own.
    FirstPage(FirstPage),
    Numbers(PageNumbering),
}
