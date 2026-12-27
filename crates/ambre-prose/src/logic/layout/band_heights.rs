//! The height the header and the footer take on each page
//! (`features/ambre-spec-prose-headers-footers.md`).

use super::pass::{PageLayout, measure_band};
use crate::logic::Roots;
use crate::logic::document;
use crate::logic::layout::geometry::PageBox;
use crate::logic::layout::measure::Measurer;
use crate::logic::layout::ref_texts::RefTexts;
use crate::logic::layout::run::ShapedRun;
use ambre_core::{Doc, Px};
use loro::{LoroDoc, TreeID};

/// The four bands measured, and the settings they were measured under.
#[derive(Clone, Debug, Default)]
pub(crate) struct BandHeights {
    pub(crate) bands: document::Bands,
    header_height: Px<Doc>,
    header_first_height: Px<Doc>,
    footer_height: Px<Doc>,
    footer_first_height: Px<Doc>,
    /// The text of each band shown, as it was shaped, for the view to draw.
    pub(crate) runs: Vec<(TreeID, ShapedRun)>,
}

/// Two measurements are equal when they leave every page the same body. The
/// runs are left out: a band edited to a text of the same height moves no
/// block.
impl PartialEq for BandHeights {
    fn eq(&self, other: &Self) -> bool {
        self.bands == other.bands
            && self.header_height == other.header_height
            && self.header_first_height == other.header_first_height
            && self.footer_height == other.footer_height
            && self.footer_first_height == other.footer_first_height
    }
}

impl BandHeights {
    /// Measure every band a page may draw. A hidden side measures zero.
    pub(crate) fn measure(
        measurer: &mut Measurer,
        document: &LoroDoc,
        roots: &Roots,
        refs: &RefTexts,
        content_width: Px<Doc>,
    ) -> Self {
        let bands = document::read_bands(document, roots);
        let mut runs = Vec::new();
        let mut height = |band: document::Band, shown: bool| match band.block {
            Some(id) if shown => {
                let measured = measure_band(measurer, (document, roots, refs), &id, content_width);
                if let Some(run) = measured.run {
                    runs.push((id, run));
                }
                measured.height
            }
            _ => Px::<Doc>::ZERO,
        };
        let first = bands.different_first_page.has_own();
        let (header_shown, footer_shown) =
            (bands.header_enabled.is_on(), bands.footer_enabled.is_on());
        let header_height = height(bands.header, header_shown);
        let header_first_height = height(bands.header_first, header_shown && first);
        let footer_height = height(bands.footer, footer_shown);
        let footer_first_height = height(bands.footer_first, footer_shown && first);
        Self {
            bands,
            header_height,
            header_first_height,
            footer_height,
            footer_first_height,
            runs,
        }
    }

    /// The body height every page gets, each band capped at a quarter of the
    /// content height (`PROSE-016`).
    ///
    /// One height for every page: the taller of the regular band and the
    /// first page's own. A page never overflows its bands. The price is
    /// some room lost after the first page when its own bands are the taller.
    pub(crate) fn body_height(&self, page_box: &PageBox) -> Px<Doc> {
        page_box.body_height(
            self.header_height.max(self.header_first_height),
            self.footer_height.max(self.footer_first_height),
        )
    }

    /// Write the heights, capped, and the settings into a layout.
    pub(crate) fn stamp(&self, layout: &mut PageLayout) {
        let cap = (layout.content_height * crate::logic::layout::geometry::BAND_SHARE)
            .max(Px::<Doc>::ZERO);
        layout.header_height = self.header_height.min(cap);
        layout.header_first_height = self.header_first_height.min(cap);
        layout.footer_height = self.footer_height.min(cap);
        layout.footer_first_height = self.footer_first_height.min(cap);
        layout.bands = self.bands;
    }
}
