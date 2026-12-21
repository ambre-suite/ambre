//! The paginator: a layout kept between edits, and the reflow that updates it
//! (`features/ambre-spec-prose-pagination.md section 2`).
//!
//! A reflow reuses the shaping of every block whose text and style are
//! unchanged (`PROSE-083`) and resumes placement at the block that moved
//! (`PROSE-081`). It stops at the first later block that lands where it
//! already was (`PROSE-100`). What it produces is what a full recomputation
//! would have produced (`PROSE-080`).
//!
//! A table of contents lists the pages its headings start on, and its own
//! height moves them. A reflow measures it on the pages the layout before
//! gave. Then [`Paginator::settle_toc`] is the bounded pass that brings the two
//! into step, off the keystroke path (`PROSE-019`, `PROSE-084`).

use crate::logic::Roots;
use crate::logic::document;
use crate::logic::document::toc;
use crate::logic::layout::geometry::PageBox;
use crate::logic::layout::measure::{Block, Measurer, ShapedRuns};
use crate::logic::layout::pass::{self, PageLayout};
use crate::logic::layout::place::{self, BlockLayout, MeasuredBlock, Placement};
use crate::logic::layout::run::LayoutVersion;
use crate::logic::layout::run::{
    Flow, RunChar, ShapedLayout, ShapedRun, TextEnds, Window, text_ends,
};
use crate::message::{BlockType, Page};
use ambre_core::Ordinal;
use ambre_core::id::{Footnote, Id};
use ambre_core::index::{Len, Pos, Span};
use ambre_core::{Count, Doc, Px};
use loro::{LoroDoc, TreeID};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// The most layouts one settling of the tables of contents runs
/// (`PROSE-019`).
///
/// A document whose entries move the pages they list, which move the entries,
/// could otherwise lay itself out without end. The bound makes it cheap rather
/// than fatal: the last layout stands, one page number possibly off.
pub const TOC_SETTLE_PASSES: Count<Passes> = Count::<Passes>::new(3);

/// The pages on each side of those the view shows whose runs the Logic
/// thread keeps (`PROSE-136`).
///
/// The view asks for its pages four ahead of the ones it builds
/// (`PROSE-UI-211`), so a scroll back of one request shapes nothing. Twice
/// four plus the window of the view is about twenty pages held, against the
/// three hundred of a novel (`ambre-spec-budgets.md section 6`).
pub const HELD_MARGIN: Len<Page> = Len::<Page>::new(4);

/// Which layout a paginator keeps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sheet {
    /// The pages a print draws, on the box `meta/page` describes.
    Paged,
    /// One continuous sheet this wide, the view of a canvas narrower than
    /// the page (`PROSE-UI-354`). It feeds no page number (`PROSE-UI-357`).
    Flow(Px<Doc>),
}

/// How many layouts one settling of the tables of contents ran.
pub enum Passes {}

impl ambre_core::NarrowCount for Passes {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("PassCount");
}

/// The layout of one document, and what it takes to update it in place.
///
/// One per open document, held by the Logic thread (`PROSE-010`). Nothing it
/// holds is written back to the document (`PROSE-079`).
pub struct Paginator {
    measurer: Measurer,
    sheet: Sheet,
    page_box: PageBox,
    /// What the last layout inherited from the document. A change to any of
    /// it re-styles every block, so no tail can be reused (`PROSE-082`).
    defaults: document::DocDefaults,
    measured: Vec<MeasuredBlock>,
    layout: PageLayout,
    /// The page each heading started on when the tables of contents were
    /// last measured. Only [`Paginator::settle_toc`] moves it.
    toc_pages: HashMap<TreeID, Ordinal<Page>>,
    /// The bands the last layout was placed under (`PROSE-076`).
    bands: pass::BandHeights,
    /// The footnotes the last layout was placed with (`PROSE-117`).
    notes: pass::NotePlan,
    /// Stamped on each layout this paginator hands over, so the view can
    /// tell a late one from a new one (`PROSE-UI-016`).
    version: ambre_core::Seq<LayoutVersion>,
    /// Every block of the layout, by its place in the flow. Shared by every
    /// window handed over, and built again only when the blocks change.
    order: Arc<HashMap<TreeID, Pos<Flow>>>,
    /// The first and the last block holding text.
    ends: Option<TextEnds>,
    /// The pages the view last asked for. A full recomputation keeps the
    /// runs near them alone as it measures (`PROSE-139`).
    near: Span<Page>,
}

impl Default for Paginator {
    fn default() -> Self {
        Self::new()
    }
}

impl Paginator {
    /// A paginator over the system faces, holding no layout yet.
    #[must_use]
    pub fn new() -> Self {
        Self::with_measurer(Measurer::new())
    }

    /// A paginator over a measurer the caller built.
    #[must_use]
    pub fn with_measurer(measurer: Measurer) -> Self {
        Self {
            measurer,
            sheet: Sheet::Paged,
            page_box: PageBox::default(),
            defaults: document::DocDefaults::default(),
            measured: Vec::new(),
            layout: PageLayout::default(),
            toc_pages: HashMap::new(),
            bands: pass::BandHeights::default(),
            notes: pass::NotePlan::default(),
            version: ambre_core::Seq::ZERO,
            order: Arc::default(),
            ends: None,
            near: Pos::<Page>::ZERO.through(Pos::<Page>::ZERO),
        }
    }

    /// Keep `sheet` from the next layout on. A new width lays the whole
    /// document out again (`PROSE-UI-359`).
    ///
    /// A changed sheet keeps no measurement: every line breaks again.
    pub fn set_sheet(&mut self, sheet: Sheet) {
        if self.sheet != sheet {
            self.sheet = sheet;
            self.measured.clear();
        }
    }

    /// The layout this paginator keeps.
    #[must_use]
    pub fn sheet(&self) -> Sheet {
        self.sheet
    }

    /// The box the next layout is placed in: the page `meta/page`
    /// describes, or the flow the view asked for.
    fn box_of(&self, document: &LoroDoc, roots: &Roots) -> PageBox {
        match self.sheet {
            Sheet::Paged => PageBox::read(document, roots),
            Sheet::Flow(width) => PageBox::flow(width, document::read_page_format(document, roots)),
        }
    }

    /// The bands the next layout is placed under. A flow draws none, so it
    /// measures none.
    fn bands_of(
        &mut self,
        document: &LoroDoc,
        roots: &Roots,
        page_box: PageBox,
    ) -> pass::BandHeights {
        match self.sheet {
            Sheet::Paged => pass::BandHeights::measure(
                &mut self.measurer,
                document,
                roots,
                page_box.content_width,
            ),
            Sheet::Flow(_) => pass::BandHeights::default(),
        }
    }

    /// Place every block, on pages or down the flow.
    fn place_all(&self, measured: &[MeasuredBlock], body_height: Px<Doc>) -> Placement {
        match self.sheet {
            Sheet::Paged => place::place(measured, body_height),
            Sheet::Flow(_) => place::flow(
                measured,
                crate::logic::layout::geometry::FLOW_SLICE,
                crate::logic::layout::geometry::FLOW_PAD_TOP,
            ),
        }
    }

    /// The pages the tables of contents list, which a flow takes from the
    /// paged layout: its slices are no page (`PROSE-UI-357`).
    pub fn take_toc_pages(&mut self, pages: &HashMap<TreeID, Ordinal<Page>>) {
        if &self.toc_pages != pages {
            self.toc_pages.clone_from(pages);
        }
    }

    /// How many runs have been shaped, over the life of this paginator.
    #[must_use]
    pub fn shaped(&self) -> Count<ShapedRuns> {
        self.measurer.shaped()
    }

    /// Load a face into the measurer this paginator holds.
    ///
    /// The next reflow recomputes in full when the face covers a script an
    /// earlier run was missing (`PROSE-111`).
    pub fn register_faces(&mut self, bytes: &ambre_draw::FontFace) {
        self.measurer.register_faces(bytes);
    }

    /// Every copy of a face the measurer reads, one handle each
    /// (`CANVAS-097`).
    pub fn face_copies(&mut self) -> Vec<ambre_draw::FontFace> {
        self.measurer.face_copies()
    }

    /// The layout as it stands.
    #[must_use]
    pub fn layout(&self) -> &PageLayout {
        &self.layout
    }

    /// The layout as it stands, with the runs the view draws on it, over the
    /// whole document.
    ///
    /// Nothing is shaped here: every run is the one the last pass kept
    /// (`PROSE-UI-006`), and a run dropped since is absent (`PROSE-136`).
    #[must_use]
    pub fn shaped_layout(&self) -> ShapedLayout {
        self.window(Pos::<Page>::ZERO.through(Pos::<Page>::MAX))
    }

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

    /// The version stamped on the layout in force.
    #[must_use]
    pub fn version(&self) -> ambre_core::Seq<LayoutVersion> {
        self.version
    }

    /// [`Paginator::window`], with `extra` runs beside the ones held.
    fn window_with(&self, pages: Span<Page>, extra: Vec<(TreeID, ShapedRun)>) -> ShapedLayout {
        let pages = self.clamp(pages);
        let range = self.blocks_between(pages).to_usize_range();
        let start = range.start;
        let markers = super::markers::markers(&self.measured, range.clone());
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
            .chain(self.bands.runs.iter().cloned())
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
        ShapedLayout::new(
            self.version,
            Arc::new(self.layout.with_blocks(blocks.to_vec())),
            runs,
            numbers,
            tables,
        )
        .with_pictures(pictures)
        .with_markers(markers)
        .with_window(Window {
            first_index: Pos::<Flow>::from_usize(start),
            pages,
            order: Arc::clone(&self.order),
            ends: self.ends,
        })
    }

    /// Hold the runs of the blocks the pages `pages` show, and of those
    /// [`HELD_MARGIN`] pages around them, and drop every other run
    /// (`PROSE-136`).
    ///
    /// A block on `pages` whose run was dropped is shaped again (`PROSE-137`).
    /// One in the margin keeps its run when it holds one, and is never shaped
    /// for it, so a short scroll back shapes nothing (`PROSE-138`). Answers
    /// how many runs it shaped again.
    pub fn hold(&mut self, document: &LoroDoc, pages: Span<Page>) -> Count<ShapedRuns> {
        let pages = self.clamp(pages);
        self.near = pages;
        let shown = self.blocks_between(pages).to_usize_range();
        let held = self.blocks_between(widened(pages)).to_usize_range();
        for (index, block) in self.measured.iter_mut().enumerate() {
            if !held.contains(&index) {
                block.run = None;
            }
        }
        let wanted: Vec<TreeID> = self
            .measured
            .get(shown)
            .unwrap_or_default()
            .iter()
            .filter(|block| block.run.is_none() && block.text_len.is_some())
            .map(|block| block.block_id)
            .collect();
        let before = self.measurer.shaped();
        let runs = pass::reshape(
            &mut self.measurer,
            document,
            (self.page_box.content_width, &self.defaults),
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
    fn clamp(&self, pages: Span<Page>) -> Span<Page> {
        let last = pages
            .last()
            .unwrap_or(pages.start)
            .min(self.layout.page_count.last().unwrap_or(Pos::<Page>::ZERO));
        pages.start.min(last).through(last)
    }

    /// The blocks a page of `pages` shows, a continuation included, by their
    /// place in the flow.
    fn blocks_between(&self, pages: Span<Page>) -> Span<Flow> {
        let first = pages.start;
        let last = pages.last().unwrap_or(pages.start);
        let all = &self.layout.blocks;
        let start = all.partition_point(|block| block.last_page() < first);
        let end = all.partition_point(|block| block.page_start <= last);
        Span::<Flow>::from_usize_range(start..end.max(start))
    }

    /// The page a block starts on, when the layout holds it.
    #[must_use]
    pub fn page_of(&self, block: &TreeID) -> Option<Pos<Page>> {
        let index = *self.order.get(block)?;
        Some(self.layout.blocks.get(index.to_usize())?.page_start)
    }

    /// The text of the note held in `block`, as the plan shaped it.
    #[cfg(test)]
    pub(crate) fn note_text(&self, block: &TreeID) -> Option<&ShapedRun> {
        self.notes
            .texts
            .iter()
            .find(|(id, _)| id == block)
            .map(|(_, run)| run)
    }

    /// Lay the whole document out again, shaping every block.
    ///
    /// The path a page-box change, a band change, a default change, a snapshot
    /// import and a footnote edit all take (`PROSE-082`, `PROSE-035`).
    pub fn full(&mut self, document: &LoroDoc, roots: &Roots) -> &PageLayout {
        let page_box = self.box_of(document, roots);
        self.defaults = document::read_defaults(document, roots);
        // Every block is about to be shaped again, so what an earlier run was
        // missing says nothing about this one (`PROSE-110`).
        self.measurer.forget_missing();
        // The bands first: they decide the height every page leaves the body
        // (`PROSE-076`).
        self.bands = self.bands_of(document, roots, page_box);
        // Every note numbered before the first block is placed (`PROSE-117`).
        self.notes =
            pass::NotePlan::read(&mut self.measurer, document, roots, page_box.content_width);
        let body_height = self.bands.body_height(&page_box);
        let near = widened(self.near);
        let near_last = near.last().unwrap_or(near.start);
        let keep = pass::Keep {
            pages: near,
            past: body_height * (near_last.to_usize() as f32 + 2.0),
            body_height,
            order: &self.order,
            before: &self.layout.blocks,
        };
        let measured = pass::measure_document_with(
            &mut self.measurer,
            (document, roots),
            (page_box.content_width, &self.defaults),
            (&HashMap::new(), &HashMap::new()),
            &self.toc_pages,
            &self.notes,
            Some(&keep),
        );
        let placement = self.place_all(&measured, body_height);
        self.commit(page_box, measured, placement, Pos::<Page>::ZERO);
        &self.layout
    }

    /// Lay the document out again after an edit to the blocks named in
    /// `dirty`.
    ///
    /// A block not named keeps the measurement it already had, so it is never
    /// shaped twice (`PROSE-083`). A page-box change is not an edit this path
    /// takes: it falls back to a full recomputation (`PROSE-082`).
    pub fn reflow(&mut self, document: &LoroDoc, roots: &Roots, dirty: &[TreeID]) -> &PageLayout {
        let page_box = self.box_of(document, roots);
        // A band is out of the flow, so no dirty set names it. Measuring the
        // four again is a few short paragraphs, and a band that moved changes
        // every page's body height: that is a full recomputation.
        let bands = self.bands_of(document, roots, page_box);
        if page_box != self.page_box
            || bands != self.bands
            || document::read_defaults(document, roots) != self.defaults
            || self.measured.is_empty()
            || self.measurer.coverage_grew(self.layout.missing_scripts)
            // A call added or removed renumbers every later note, and a note
            // edited changes its reservation: no cached block answers for
            // either (`PROSE-035`).
            || pass::NotePlan::key_of(document, roots) != self.notes.key
        {
            // A face that arrived since the last run re-shapes every block of
            // its script, wherever they sit, so no tail survives
            // (`PROSE-111`).
            return self.full(document, roots);
        }
        // Same heights, and perhaps new text: the view draws the runs just
        // shaped.
        self.bands = bands;
        let measured = self.remeasure(document, roots, page_box, dirty);
        let from = first_difference(&self.measured, &measured);
        let Some(from) = from else {
            // Nothing moved: the layout already on hand is the answer. A
            // run may have new text on the same lines, so the view still
            // gets a new version to draw.
            self.measured = measured;
            self.version = self.version.next();
            self.layout.first_dirty_page = None;
            return &self.layout;
        };
        let placement = self.replace_tail(&measured, page_box, from);
        let first_dirty = first_dirty_page(&self.layout.blocks, &placement.blocks);
        self.commit(page_box, measured, placement, first_dirty);
        &self.layout
    }

    /// Lay the document out again after text alone was typed or erased in
    /// the blocks named in `dirty`.
    ///
    /// No block moved, no setting or mark changed, no footnote call came or
    /// went. So the page box, the defaults, the note plan and the bands hold
    /// as they were. A dirty band, note or call holder is the exception: it
    /// takes [`Paginator::reflow`], which reads them all on every edit.
    pub fn reflow_text(
        &mut self,
        document: &LoroDoc,
        roots: &Roots,
        dirty: &[TreeID],
    ) -> &PageLayout {
        let still = !self.measured.is_empty()
            && !self.measurer.coverage_grew(self.layout.missing_scripts)
            && !dirty
                .iter()
                .any(|block| self.notes.touches(block) || self.bands.bands.holds(block));
        if !still {
            return self.reflow(document, roots, dirty);
        }
        let page_box = self.page_box;
        let measured = self.remeasure(document, roots, page_box, dirty);
        let Some(from) = first_difference(&self.measured, &measured) else {
            self.measured = measured;
            self.version = self.version.next();
            self.layout.first_dirty_page = None;
            return &self.layout;
        };
        let placement = self.replace_tail(&measured, page_box, from);
        let first_dirty = first_dirty_page(&self.layout.blocks, &placement.blocks);
        self.commit(page_box, measured, placement, first_dirty);
        &self.layout
    }

    /// Bring every table of contents into step with the pages it lists
    /// (`PROSE-019`).
    ///
    /// Each pass reads the page every heading starts on and, when one moved,
    /// lays the document out again with the entries measured on it. It stops
    /// once no page moved, or after [`TOC_SETTLE_PASSES`] layouts, and answers
    /// how many it ran. No reflow calls it: a keystroke never pays for it
    /// (`PROSE-084`).
    pub fn settle_toc(&mut self, document: &LoroDoc, roots: &Roots) -> Count<Passes> {
        let Some(tree) = document::blocks_read(document, roots) else {
            return Count::<Passes>::ZERO;
        };
        if self.measured.is_empty() {
            let _ = self.full(document, roots);
        }
        let mut passes = Count::<Passes>::ZERO;
        while passes < TOC_SETTLE_PASSES {
            let pages = toc::heading_pages(&tree, &self.layout.blocks);
            if pages == self.toc_pages {
                break;
            }
            self.toc_pages = pages;
            let _ = self.reflow(document, roots, &[]);
            passes = passes.incremented();
        }
        passes
    }

    /// The heading pages the tables of contents were last measured on.
    pub(crate) fn toc_pages(&self) -> &HashMap<TreeID, Ordinal<Page>> {
        &self.toc_pages
    }

    /// Shape the dirty blocks, and keep what the others already measured.
    ///
    /// A table of contents is always shaped again: it reads every heading, so
    /// any edit may have changed it.
    fn remeasure(
        &mut self,
        document: &LoroDoc,
        roots: &Roots,
        page_box: PageBox,
        dirty: &[TreeID],
    ) -> Vec<MeasuredBlock> {
        let cached: HashMap<TreeID, &MeasuredBlock> = self
            .measured
            .iter()
            .filter(|block| !dirty.contains(&block.block_id))
            .filter(|block| block.block_type != BlockType::Toc)
            .map(|block| (block.block_id, block))
            .collect();
        let previous: HashMap<TreeID, &MeasuredBlock> = self
            .measured
            .iter()
            .filter(|block| dirty.contains(&block.block_id))
            .map(|block| (block.block_id, block))
            .collect();
        pass::measure_document_with(
            &mut self.measurer,
            (document, roots),
            (page_box.content_width, &self.defaults),
            (&cached, &previous),
            &self.toc_pages,
            &self.notes,
            None,
        )
    }

    /// Place the tail from `from`, keeping the head of the layout as it is.
    ///
    /// Placement resumes on the cursor the block before `from` left behind,
    /// and stops as soon as the cursor rejoins what it was (`PROSE-100`).
    fn replace_tail(
        &self,
        measured: &[MeasuredBlock],
        page_box: PageBox,
        from: Pos<Block>,
    ) -> Placement {
        let body_height = self.bands.body_height(&page_box);
        // A flow is arithmetic over the heights alone, a few microseconds a
        // thousand blocks, so it is placed whole rather than resumed.
        if matches!(self.sheet, Sheet::Flow(_)) {
            return self.place_all(measured, body_height);
        }
        let Some(resume) = self.cursor_before(from, body_height) else {
            return place::place(measured, body_height);
        };
        let mut cursor = resume;
        let mut placed: Vec<BlockLayout> = match self.layout.blocks.get(..from.to_usize()) {
            Some(head) => head.to_vec(),
            None => return place::place(measured, body_height),
        };
        // The tail can only be reused when the sequence still has the same
        // shape. An inserted or deleted block shifts every index after it, so
        // an old entry would then answer for another block.
        let same_shape = measured.len() == self.measured.len();
        let stopped =
            place::place_tail_until(measured, from, &mut cursor, &mut placed, |index, live| {
                same_shape && self.cursor_before(index, body_height) == Some(*live)
            });
        let Some(stop) = stopped else {
            return Placement {
                blocks: placed,
                page_count: Len::<Page>::through(cursor.page),
            };
        };
        // From here the old layout is the answer, entry for entry
        // (`PROSE-100`).
        if let Some(tail) = self.layout.blocks.get(stop.to_usize()..) {
            placed.extend_from_slice(tail);
        }
        Placement {
            blocks: placed,
            page_count: self.layout.page_count,
        }
    }

    /// The cursor the block before `from` left, or `None` when `from` is the
    /// first block or the old layout is too short to answer.
    fn cursor_before(&self, from: Pos<Block>, body_height: Px<Doc>) -> Option<place::Cursor> {
        let index = from.prev()?.to_usize();
        let entry = self.layout.blocks.get(index)?;
        let block = self.measured.get(index)?;
        Some(place::cursor_after(entry, block, body_height))
    }

    fn commit(
        &mut self,
        page_box: PageBox,
        measured: Vec<MeasuredBlock>,
        placement: Placement,
        first_dirty: Pos<Page>,
    ) {
        self.page_box = page_box;
        let same_blocks = self.order.len() == measured.len()
            && measured.iter().enumerate().all(|(index, block)| {
                self.order.get(&block.block_id) == Some(&Pos::<Flow>::from_usize(index))
            });
        if !same_blocks {
            self.order = Arc::new(
                measured
                    .iter()
                    .enumerate()
                    .map(|(index, block)| (block.block_id, Pos::<Flow>::from_usize(index)))
                    .collect(),
            );
        }
        self.ends = text_ends(
            measured
                .iter()
                .map(|block| (block.block_id, block.text_len)),
        );
        self.measured = measured;
        self.version = self.version.next();
        self.layout = pass::layout_of(page_box, &placement);
        self.layout.fonts = crate::logic::document::DocFonts::of(&self.defaults);
        self.bands.stamp(&mut self.layout);
        if matches!(self.sheet, Sheet::Flow(_)) {
            self.layout.flow = Some(pass::Flowed {
                sheet_width: PageBox::from_mm(page_box.format).page_width,
            });
        }
        self.layout.first_dirty_page = Some(first_dirty);
        self.layout.missing_scripts = self.measurer.missing();
    }
}

/// `pages` and the [`HELD_MARGIN`] pages on each side of them (`PROSE-136`).
fn widened(pages: Span<Page>) -> Span<Page> {
    let last = pages.last().unwrap_or(pages.start) + HELD_MARGIN;
    (pages.start - HELD_MARGIN).through(last)
}

/// The index of the first block whose measurement moved, or `None` when none
/// did.
///
/// A block added or removed moves the sequence from where it sits, so a
/// length change answers at the first index that differs.
#[must_use]
fn first_difference(before: &[MeasuredBlock], after: &[MeasuredBlock]) -> Option<Pos<Block>> {
    (0..before.len().max(after.len()))
        .find(|&index| before.get(index) != after.get(index))
        .map(Pos::<Block>::from_usize)
}

/// The first page the new layout differs from the old one on (`PROSE-067`).
///
/// The UI thread repaints from there rather than everywhere.
#[must_use]
fn first_dirty_page(before: &[BlockLayout], after: &[BlockLayout]) -> Pos<Page> {
    for index in 0..before.len().max(after.len()) {
        match (before.get(index), after.get(index)) {
            (Some(old), Some(new)) if old == new => {}
            (None, None) => {}
            (old, new) => {
                let pages = [
                    old.map(|entry| entry.page_start),
                    new.map(|entry| entry.page_start),
                ];
                return pages
                    .into_iter()
                    .flatten()
                    .min()
                    .unwrap_or(Pos::<Page>::ZERO);
            }
        }
    }
    Pos::<Page>::ZERO
}

/// A paginator holding the faces the application ships.
///
/// Tests only: it stands in for the `LoadFonts` delivery a running peer gets.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn shipped_paginator() -> Paginator {
    let mut paginator = Paginator::new();
    for bytes in crate::logic::layout::fonts::shipped_faces() {
        paginator.register_faces(&bytes);
    }
    paginator
}

/// The unit tests of the `reflow` module.
#[cfg(test)]
#[path = "reflow_tests.rs"]
mod tests;

/// The `convergence` tests of the `reflow` module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "reflow_convergence_tests.rs"]
mod convergence;

/// The `held` tests of the `reflow` module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "reflow_held_tests.rs"]
mod held;
