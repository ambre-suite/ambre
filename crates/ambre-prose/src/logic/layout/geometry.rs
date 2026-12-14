//! The page box, and the two bands cut out of it
//! (`features/ambre-spec-prose-pagination.md section 2`).
//!
//! Everything here is derived from `meta/page` on every read. No page number,
//! no break position and no measured height is stored, so no reader can find a
//! stale one (`PROSE-033`, `PROSE-065`).

use crate::logic::Roots;
use crate::logic::document;
use ambre_core::{Doc, Px};
use loro::LoroDoc;

/// The share of the content height either band may take (`PROSE-016`).
pub(crate) const BAND_SHARE: f32 = 0.25;

/// The height of one slice of a flow: the unit the view asks pages in
/// (`PROSE-UI-355`). Half an A4 page, so the paper a flow leaves past its
/// last line stays short.
pub const FLOW_SLICE: Px<Doc> = Px::<Doc>::new(560.0);
/// The paper between the edge of a flow's sheet and its text, on each side,
/// as the phone of the chrome mockup draws it (`PROSE-UI-354`).
pub const FLOW_PAD_SIDE: Px<Doc> = Px::<Doc>::new(30.0);
/// The paper above the first line of a flow and below its last.
pub const FLOW_PAD_TOP: Px<Doc> = Px::<Doc>::new(34.0);

/// The page a document is laid out on, in pixels.
///
/// The content box is what the four margins leave. Placement measures against
/// it and never against the sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageBox {
    pub page_width: Px<Doc>,
    pub page_height: Px<Doc>,
    pub content_width: Px<Doc>,
    pub content_height: Px<Doc>,
    /// Where the content box starts on the sheet.
    pub margin_left: Px<Doc>,
    pub margin_top: Px<Doc>,
    /// The format the box was read from, in millimetres, which the context
    /// panel shows (`PROSE-UI-253`).
    pub format: document::PageFormat,
}

impl Default for PageBox {
    /// The page a fresh document opens on: A4 portrait with its four margins.
    fn default() -> Self {
        Self::from_mm(document::PageFormat::default())
    }
}

impl PageBox {
    /// The page box `meta/page` describes, or the A4 default when the register
    /// is missing or holds a dimension no page can have.
    ///
    /// A document that lost its page register still lays out. The alternative
    /// is a document that opens and cannot be read, which is worse than a
    /// document read on the wrong sheet.
    #[must_use]
    pub fn read(document: &LoroDoc, roots: &Roots) -> Self {
        let format = document::read_page_format(document, roots);
        Self::from_mm(format)
    }

    /// The pixel box a millimetre format converts to at 96 DPI.
    #[must_use]
    pub fn from_mm(format: document::PageFormat) -> Self {
        let page_width = format.width.to_doc_px();
        let page_height = format.height.to_doc_px();
        let horizontal = (format.margin_left + format.margin_right).to_doc_px();
        let vertical = (format.margin_top + format.margin_bottom).to_doc_px();
        Self {
            page_width,
            page_height,
            content_width: (page_width - horizontal).max(Px::<Doc>::ZERO),
            content_height: (page_height - vertical).max(Px::<Doc>::ZERO),
            margin_left: format.margin_left.to_doc_px(),
            margin_top: format.margin_top.to_doc_px(),
            format,
        }
    }

    /// The box of a flow `width` wide, the sheet a narrow canvas reads
    /// (`PROSE-UI-354`). Its text runs between two pads of paper, and its
    /// slices have no margin above or below: a flow has no page.
    #[must_use]
    pub fn flow(width: Px<Doc>, format: document::PageFormat) -> Self {
        let width = width.max(FLOW_PAD_SIDE * 2.0 + Px::<Doc>::new(1.0));
        Self {
            page_width: width,
            page_height: FLOW_SLICE,
            content_width: width - FLOW_PAD_SIDE * 2.0,
            content_height: FLOW_SLICE,
            margin_left: FLOW_PAD_SIDE,
            margin_top: Px::<Doc>::ZERO,
            format,
        }
    }

    /// The height a header or a footer may take on this page.
    ///
    /// A band measured taller is clipped to this, never allowed to grow the
    /// page (`PROSE-016`). Growing it would contradict the declared format. And
    /// a band as tall as the page leaves placement no height to put a line in,
    /// which is the loop `PROSE-017` forbids.
    #[must_use]
    pub fn band_cap(&self) -> Px<Doc> {
        self.content_height * BAND_SHARE
    }

    /// The height left for the body once both bands are cut out.
    ///
    /// Each band is capped first, so the answer is at least half the content
    /// height whatever the bands measured.
    #[must_use]
    pub fn body_height(&self, header_height: Px<Doc>, footer_height: Px<Doc>) -> Px<Doc> {
        let cap = self.band_cap();
        (self.content_height - header_height.min(cap) - footer_height.min(cap)).max(Px::<Doc>::ZERO)
    }
}

/// The unit tests of the `geometry` module.
#[cfg(test)]
#[path = "geometry_tests.rs"]
mod tests;
