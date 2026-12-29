//! The windows of a layout: the pages the view or a print asks for, and the
//! runs the paginator holds for them (`PROSE-125`, `PROSE-136`).
//!
//! Nothing is placed here. A window reads the layout in force, and a hold
//! shapes again only the blocks of the pages shown that lost their run
//! (`PROSE-137`).

use crate::logic::Roots;
use crate::logic::document;
use crate::logic::layout::measure::ShapedRuns;
use crate::logic::layout::pass;
use crate::logic::layout::reflow::{Paginator, widened};
use crate::logic::layout::run::{Flow, RunChar, ShapedLayout, ShapedRun, Window};
use crate::message::Page;
use ambre_core::Count;
use ambre_core::id::{Footnote, Id};
use ambre_core::index::{Len, Pos, Span};
use loro::{LoroDoc, TreeID};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

impl Paginator {
    /// The layout of the pages `pages`, with the runs the view draws on them
    /// (`PROSE-125`). An empty span asks for its start page.
    ///
    /// The page geometry and the page count stay the document's. The blocks,
    /// runs, tables and notes are the window's. A layout handed over costs
    /// what the pages shown hold, not the document. Nothing is shaped here
    /// (`PROSE-UI-006`).
    ///
    /// A block whose run was dropped comes without one, so the caller holds
    /// the same pages first ([`Paginator::hold`]).
    #[must_use]
    pub fn window(&self, pages: Span<Page>) -> ShapedLayout {
        self.window_with(pages, Vec::new())
    }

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
        (document, roots): (&LoroDoc, &Roots),
        ids: &[TreeID],
    ) -> Vec<(TreeID, ShapedRun)> {
        let rooms = self.with_rooms(ids);
        pass::reshape(
            &mut self.measurer,
            (document, roots, &self.refs),
            (&self.parts, &self.defaults),
            &self.toc_pages,
            &self.notes,
            &rooms,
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

    /// The contexts the layout was shaped on. A print shapes the marker of
    /// each list item on them, as the view shapes it on its own.
    pub(crate) fn print_contexts(
        &mut self,
    ) -> (
        &mut parley::FontContext,
        &mut parley::LayoutContext<ambre_draw::ParleyBrush>,
    ) {
        self.measurer.contexts()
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
        name: Option<&ambre_core::Validated<ambre_core::Name>>,
    ) -> HashMap<(TreeID, Pos<Page>), super::shaped::BandRun> {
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
            let part = *self.layout.part_on(page);
            let width = part.sheet.content_width;
            let (header, footer) = part.bands_on_page(page);
            for band in [header, footer].into_iter().flatten() {
                let Some(id) = band.block else {
                    continue;
                };
                // The run of the layout was shaped at the width of the first
                // part that draws this band. A page of another width carries
                // its own.
                let shaped = self.parts.shapes(&id);
                let reshaped = shaped.is_some_and(|plan| plan.sheet.content_width != width);
                if !reshaped && !holds_field(&id) {
                    continue;
                }
                let on = document::band::BandPage {
                    page: part.number_of(page),
                    count,
                    name,
                };
                let shown = document::band::resolve(document, roots, &self.refs, &id, on);
                let mut style = crate::logic::layout::effective::EffectiveStyle::resolve(
                    &self.defaults,
                    &tree,
                    &id,
                    ambre_core::Weight::Regular,
                );
                style.align = band.align;
                let (_, run) = self.measurer.measure_run(&shown.text, &style, width);
                let fields = shown.fields.into();
                out.insert((id, page), super::shaped::BandRun { run, fields });
            }
        }
        out
    }

    /// [`Paginator::window`], with `extra` runs beside the ones held.
    fn window_with(&self, pages: Span<Page>, extra: Vec<(TreeID, ShapedRun)>) -> ShapedLayout {
        let pages = self.clamp(pages);
        let shown = self.blocks_between(pages);
        let range = shown.to_usize_range();
        let start = range.start;
        let markers = super::markers::markers(&self.measured, shown);
        let all = &self.layout.blocks;
        let blocks = all.get(range.clone()).unwrap_or_default();
        let measured = self.measured.get(range).unwrap_or_default();
        let called: HashSet<Id<Footnote>> = blocks
            .iter()
            .flat_map(|block| block.notes.iter().map(|note| note.footnote_id))
            .collect();
        let note_blocks: HashSet<TreeID> = blocks
            .iter()
            .flat_map(|block| block.notes.iter().map(|note| note.block_id))
            .collect();
        let runs = measured
            .iter()
            .filter_map(|block| Some((block.block_id, block.run.clone()?)))
            .chain(extra)
            .chain(self.parts.band_runs())
            .chain(
                self.notes
                    .texts
                    .iter()
                    .filter(|(block, _)| note_blocks.contains(block))
                    .cloned(),
            )
            .collect();
        let numbers = self
            .notes
            .numbers
            .iter()
            .filter(|(id, _)| called.contains(id))
            .map(|(id, run)| (*id, run.clone()))
            .collect();
        let tables = measured
            .iter()
            .filter_map(|block| Some((block.block_id, Arc::clone(block.table.as_ref()?))))
            .collect();
        let pictures = measured
            .iter()
            .filter_map(|block| Some((block.block_id, Arc::clone(block.picture.as_ref()?))))
            .collect();
        let codes = measured
            .iter()
            .filter_map(|block| Some((block.block_id, block.code.clone()?)))
            .collect();
        ShapedLayout::new(
            self.version,
            Arc::new(self.layout.with_blocks(blocks.to_vec())),
            runs,
            numbers,
            tables,
        )
        .with_pictures(pictures)
        .with_codes(codes)
        .with_markers(markers)
        .with_window(Window {
            first_index: Pos::<Flow>::from_usize(start),
            pages,
            order: Arc::clone(&self.order),
            ends: self.ends,
        })
    }

    /// Hold the runs of the blocks the pages `pages` show, and of those
    /// [`HELD_MARGIN`](super::reflow::HELD_MARGIN) pages around them, and drop every other run
    /// (`PROSE-136`).
    ///
    /// A block on `pages` whose run was dropped is shaped again (`PROSE-137`).
    /// One in the margin keeps its run when it holds one, and is never shaped
    /// for it, so a short scroll back shapes nothing (`PROSE-138`). Answers
    /// how many runs it shaped again.
    pub fn hold(
        &mut self,
        (document, roots): (&LoroDoc, &Roots),
        pages: Span<Page>,
    ) -> Count<ShapedRuns> {
        let pages = self.clamp(pages);
        self.near = pages;
        let shown = self.blocks_between(pages).to_usize_range();
        let held = self.blocks_between(widened(pages)).to_usize_range();
        for (index, block) in self.measured.iter_mut().enumerate() {
            if !held.contains(&index) {
                block.run = None;
            }
        }
        let wanted: Vec<_> = self
            .measured
            .get(shown)
            .unwrap_or_default()
            .iter()
            .filter(|block| block.run.is_none() && block.text_len.is_some())
            .map(|block| (block.block_id, block.beside))
            .collect();
        let before = self.measurer.shaped();
        let runs = pass::reshape(
            &mut self.measurer,
            (document, roots, &self.refs),
            (&self.parts, &self.defaults),
            &self.toc_pages,
            &self.notes,
            &wanted,
        );
        for (id, run) in runs {
            let index = self.order.get(&id).map(|index| index.to_usize());
            if let Some(block) = index.and_then(|index| self.measured.get_mut(index)) {
                block.run = Some(run);
            }
        }
        self.measurer.shaped().minus(before)
    }

    /// Take `pages` as the pages the view shows, before any layout is held
    /// for them. The first full recomputation then keeps the runs near them
    /// alone (`PROSE-139`).
    pub fn aim(&mut self, pages: Span<Page>) {
        self.near = pages;
    }

    /// How many blocks hold their run now.
    #[must_use]
    pub fn runs_held(&self) -> Count<ShapedRuns> {
        Count::<ShapedRuns>::of(
            self.measured
                .iter()
                .filter(|block| block.run.is_some())
                .count(),
        )
    }

    /// The pages of `pages` the layout has, never empty: an empty span names
    /// its start page.
    pub(super) fn clamp(&self, pages: Span<Page>) -> Span<Page> {
        let last = pages
            .last()
            .unwrap_or(pages.start)
            .min(self.layout.page_count.last().unwrap_or(Pos::<Page>::ZERO));
        pages.start.min(last).through(last)
    }

    /// Each block of `ids` with the room a picture before it left to it.
    fn with_rooms(
        &self,
        ids: &[TreeID],
    ) -> Vec<(TreeID, Option<crate::logic::layout::beside::BesideRoom>)> {
        ids.iter()
            .map(|id| {
                let at = self.order.get(id).map(|at| at.to_usize());
                let block = at.and_then(|at| self.measured.get(at));
                (*id, block.and_then(|block| block.beside))
            })
            .collect()
    }

    /// The blocks a page of `pages` shows, a continuation included, by their
    /// place in the flow.
    fn blocks_between(&self, pages: Span<Page>) -> Span<Flow> {
        let first = pages.start;
        let last = pages.last().unwrap_or(pages.start);
        let all = &self.layout.blocks;
        let mut start = all.partition_point(|block| block.last_page() < first);
        // A slice of a flow may end the text beside a picture before the
        // picture itself: the picture still shows.
        let beside = all.get(..start).unwrap_or_default().iter().rev();
        let beside = beside.take_while(|block| block.opened.is_some()).count();
        for back in 1..=beside {
            if all
                .get(start - back)
                .is_some_and(|block| block.last_page() >= first)
            {
                start -= back;
                break;
            }
        }
        let end = all.partition_point(|block| block.page_start <= last);
        Span::<Flow>::from_usize_range(start..end.max(start))
    }
}
