//! What a print asks of the paginator (`PROSE-IO-037`). It names the blocks
//! whose run was dropped, shapes those runs again and draws their window. The
//! bands whose fields take the values of each page are shaped here too.

use crate::logic::Roots;
use crate::logic::document;
use crate::logic::layout::pass::{self};
use crate::logic::layout::run::{RunChar, ShapedLayout, ShapedRun};
use crate::message::Page;
use ambre_core::index::{Len, Pos, Span};
use loro::{LoroDoc, TreeID};
use std::collections::HashMap;

use super::reflow::Paginator;

impl Paginator {
    /// The blocks the pages `pages` show whose run was dropped, each with
    /// the characters it holds, in the order of the flow. A print shapes
    /// them before it draws the pages (`PROSE-IO-037`).
    #[must_use]
    pub fn print_dropped(&self, pages: Span<Page>) -> Vec<(TreeID, Len<RunChar>)> {
        let shown = self.blocks_between(self.clamp(pages)).to_usize_range();
        self.measured
            .get(shown)
            .unwrap_or_default()
            .iter()
            .filter(|block| block.run.is_none())
            .filter_map(|block| Some((block.block_id, block.text_len?)))
            .collect()
    }

    /// The runs of `ids`, shaped again for a print (`PROSE-IO-037`).
    ///
    /// Each block is shaped on the measurer the layout was measured on, as
    /// [`Paginator::hold`] shapes it. The runs go to the caller alone: the
    /// runs the paginator holds for the view stay as they are (`PROSE-136`,
    /// `PROSE-IO-039`).
    pub fn print_reshape(
        &mut self,
        document: &LoroDoc,
        ids: &[TreeID],
    ) -> Vec<(TreeID, ShapedRun)> {
        pass::reshape(
            &mut self.measurer,
            document,
            (self.page_box.content_width, &self.defaults),
            &self.toc_pages,
            &self.notes,
            ids,
        )
    }

    /// The layout of the pages `pages` for a print, with the runs the
    /// paginator holds and the runs `shaped` beside them
    /// (`PROSE-IO-037`). The caller shaped every run
    /// [`Paginator::print_dropped`] names. Nothing is placed again, so the
    /// page of every block is the layout's.
    #[must_use]
    pub fn print_window(
        &self,
        pages: Span<Page>,
        shaped: Vec<(TreeID, ShapedRun)>,
    ) -> ShapedLayout {
        self.window_with(pages, shaped)
    }

    /// The text of each band that holds a field, shaped for each page of
    /// `pages` in the band's alignment (`PROSE-UI-047`). Its fields take the
    /// values of that page. A band of plain text draws its own run.
    /// The fields resolve to text, so the marks of such a band are not
    /// drawn.
    pub fn band_pages(
        &mut self,
        document: &LoroDoc,
        roots: &Roots,
        pages: Span<Page>,
    ) -> HashMap<(TreeID, Pos<Page>), ShapedRun> {
        let mut out = HashMap::new();
        let Some(tree) = document::blocks_read(document, roots) else {
            return out;
        };
        let count = self.layout.page_count;
        let holds_field = |id: &TreeID| {
            document::get_block_text(document, id)
                .to_string()
                .contains(document::CARRIER)
        };
        for page in self.clamp(pages) {
            let (header, footer) = self.layout.bands_on_page(page);
            for band in [header, footer].into_iter().flatten() {
                let Some(id) = band.block.filter(|id| holds_field(id)) else {
                    continue;
                };
                let text = document::band::resolve(document, roots, &id, page, count);
                let mut style = crate::logic::layout::effective::EffectiveStyle::resolve(
                    &self.defaults,
                    &tree,
                    &id,
                    ambre_core::Weight::Regular,
                );
                style.align = band.align;
                let (_, run) =
                    self.measurer
                        .measure_run(&text, &style, self.page_box.content_width);
                out.insert((id, page), run);
            }
        }
        out
    }
}
