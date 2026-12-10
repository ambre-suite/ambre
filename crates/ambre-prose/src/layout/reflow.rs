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
use crate::message::{BlockType, Page};
use ambre_core::Ordinal;
use ambre_core::id::{Footnote, Id};
use ambre_core::index::{Len, Pos, Span};
use ambre_core::{Count, Doc, Px};
use loro::{LoroDoc, TreeID};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::doc;
use crate::layout::geometry::PageBox;
use crate::layout::measure::{Block, Measurer, ShapedRuns};
use crate::layout::pass::{self, PageLayout};
use crate::layout::place::{self, BlockLayout, MeasuredBlock, Placement};
use crate::layout::run::LayoutVersion;
use crate::layout::run::{Flow, RunChar, ShapedLayout, ShapedRun, TextEnds, Window, text_ends};
use crate::toc;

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
    defaults: doc::DocDefaults,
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
            defaults: doc::DocDefaults::default(),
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
            Sheet::Flow(width) => PageBox::flow(width, doc::read_page_format(document, roots)),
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
                crate::layout::geometry::FLOW_SLICE,
                crate::layout::geometry::FLOW_PAD_TOP,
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

    /// Lay the whole document out again, shaping every block.
    ///
    /// The path a page-box change, a band change, a default change, a snapshot
    /// import and a footnote edit all take (`PROSE-082`, `PROSE-035`).
    pub fn full(&mut self, document: &LoroDoc, roots: &Roots) -> &PageLayout {
        let page_box = self.box_of(document, roots);
        self.defaults = doc::read_defaults(document, roots);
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
            || doc::read_defaults(document, roots) != self.defaults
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
        let Some(tree) = doc::blocks_read(document, roots) else {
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
        self.layout.fonts = crate::doc::DocFonts::of(&self.defaults);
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
    for bytes in crate::layout::fonts::shipped_faces() {
        paginator.register_faces(&bytes);
    }
    paginator
}

#[cfg(test)]
mod tests {
    use crate::message::BlockType;

    use super::*;

    /// A document of `count` paragraphs, each one short line.
    fn document_of(count: usize) -> (LoroDoc, Vec<TreeID>) {
        let document = LoroDoc::new();
        let mut ids = Vec::new();
        for index in 0..count {
            let Some(id) = crate::doc::create_block(&document, None, BlockType::Paragraph) else {
                break;
            };
            let body = crate::doc::get_block_text(&document, &id);
            let _ = body.insert(0, &format!("paragraph number {index}"));
            ids.push(id);
        }
        (document, ids)
    }

    fn grow(document: &LoroDoc, id: &TreeID, times: usize) {
        let body = crate::doc::get_block_text(document, id);
        for _ in 0..times {
            let at = body.len_unicode();
            let _ = body.insert(at, " and a good deal more text than it carried before");
        }
    }

    fn full_layout(document: &LoroDoc) -> PageLayout {
        let mut fresh = super::shipped_paginator();
        let roots = crate::logic::Roots::watch(document);
        fresh.full(document, &roots).clone()
    }

    #[test]
    fn a_reflow_of_an_untouched_document_moves_nothing() {
        let (document, _) = document_of(8);
        let mut paginator = super::shipped_paginator();
        let roots = crate::logic::Roots::watch(&document);
        let before = paginator.full(&document, &roots).clone();
        let after = paginator.reflow(&document, &roots, &[]);
        assert_eq!(after.blocks, before.blocks);
        // Nothing moved, so there is no page to repaint (`PROSE-067`).
        assert_eq!(after.first_dirty_page, None);
    }

    #[test]
    fn a_reflow_produces_what_a_full_recomputation_would_have() {
        let (document, ids) = document_of(40);
        let mut paginator = super::shipped_paginator();
        let roots = crate::logic::Roots::watch(&document);
        let _ = paginator.full(&document, &roots);
        let Some(edited) = ids.get(12) else {
            return;
        };
        grow(&document, edited, 30);
        let reflowed = paginator
            .reflow(&document, &roots, std::slice::from_ref(edited))
            .clone();
        let full = full_layout(&document);
        // `PROSE-080`: the incremental path and the full one agree, entry for
        // entry and page for page.
        assert_eq!(reflowed.blocks, full.blocks);
        assert_eq!(reflowed.page_count, full.page_count);
    }

    #[test]
    fn a_reflow_does_not_shape_a_block_it_was_not_told_about() {
        let (document, ids) = document_of(20);
        let mut paginator = super::shipped_paginator();
        let roots = crate::logic::Roots::watch(&document);
        let _ = paginator.full(&document, &roots);
        let after_full = paginator.shaped();
        let Some(edited) = ids.get(5) else {
            return;
        };
        grow(&document, edited, 2);
        let _ = paginator.reflow(&document, &roots, std::slice::from_ref(edited));
        // `PROSE-083`: one block was named, so one run was shaped.
        assert_eq!(paginator.shaped(), after_full.incremented());
    }

    #[test]
    fn a_document_default_change_forces_a_full_recomputation() {
        let (document, ids) = document_of(10);
        let mut paginator = super::shipped_paginator();
        let roots = crate::logic::Roots::watch(&document);
        let _ = paginator.full(&document, &roots);
        let after_full = paginator.shaped();
        let meta = crate::doc::meta(&document);
        let Some(defaults) = crate::doc::map_at(&meta, crate::doc::MetaKey::Defaults) else {
            return;
        };
        let _ = crate::doc::Fields::new(defaults).insert(crate::doc::DefaultsKey::FontSizePt, 24.0);
        // Roots learns of a root at a commit, as the Logic thread commits
        // each write (`PROSE-142`).
        document.commit();
        let _ = paginator.reflow(&document, &roots, &[]);
        // `PROSE-082`: the inherited size moved, so every block is re-styled
        // and shaped again, even though no block was named dirty.
        assert_eq!(
            paginator.shaped(),
            after_full.plus(Count::<ShapedRuns>::of(ids.len()))
        );
    }

    #[test]
    fn a_page_box_change_forces_a_full_recomputation() {
        let (document, ids) = document_of(10);
        let mut paginator = super::shipped_paginator();
        let roots = crate::logic::Roots::watch(&document);
        let _ = paginator.full(&document, &roots);
        let after_full = paginator.shaped();
        let meta = crate::doc::meta(&document);
        let Some(page) = crate::doc::map_at(&meta, crate::doc::MetaKey::Page) else {
            return;
        };
        let _ = crate::doc::Fields::new(page).insert(crate::doc::PageKey::WidthMm, 100.0);
        // Roots learns of a root at a commit, as the Logic thread commits
        // each write (`PROSE-142`).
        document.commit();
        let _ = paginator.reflow(&document, &roots, &[]);
        // `PROSE-082`: the width moved, so every block is shaped again.
        assert_eq!(
            paginator.shaped(),
            after_full.plus(Count::<ShapedRuns>::of(ids.len()))
        );
    }

    #[test]
    fn the_layout_names_the_first_page_it_changed() {
        let (document, ids) = document_of(60);
        let mut paginator = super::shipped_paginator();
        let roots = crate::logic::Roots::watch(&document);
        let before = paginator.full(&document, &roots).clone();
        assert!(before.page_count.get() > 1);
        let Some(edited) = ids.last() else {
            return;
        };
        grow(&document, edited, 40);
        let after = paginator.reflow(&document, &roots, std::slice::from_ref(edited));
        let Some(dirty) = after.first_dirty_page else {
            panic!("a layout that replaced another names a page");
        };
        // `PROSE-067`: the edit is at the end, so the early pages are clean.
        assert!(dirty > Pos::<Page>::ZERO);
    }

    #[test]
    fn a_block_inserted_in_the_middle_reflows_the_whole_tail() {
        let (document, ids) = document_of(12);
        let mut paginator = super::shipped_paginator();
        let roots = crate::logic::Roots::watch(&document);
        let _ = paginator.full(&document, &roots);
        let Some(anchor) = ids.get(4) else {
            return;
        };
        let Some(added) = crate::doc::create_block(&document, Some(*anchor), BlockType::Paragraph)
        else {
            return;
        };
        let body = crate::doc::get_block_text(&document, &added);
        let _ = body.insert(0, "a paragraph that was not there before");
        let reflowed = paginator.reflow(&document, &roots, &[added]).clone();
        assert_eq!(reflowed.blocks, full_layout(&document).blocks);
    }

    /// A document opening on a table of contents, then `headings` headings,
    /// each followed by a paragraph long enough to fill part of a page.
    fn outline(headings: usize) -> (LoroDoc, Vec<TreeID>) {
        let document = LoroDoc::new();
        let mut ids = Vec::new();
        let Some(toc) = crate::doc::create_block(&document, None, BlockType::Toc) else {
            return (document, ids);
        };
        let mut last = toc;
        for index in 0..headings {
            let Some(heading) = crate::doc::create_block(&document, None, BlockType::Heading)
            else {
                break;
            };
            let tree = crate::doc::blocks(&document);
            let _ = tree.mov_after(heading, last);
            let attrs =
                crate::doc::node_of(&tree, &heading).and_then(|node| crate::doc::attrs_at(&node));
            if let Some(attrs) = attrs {
                let _ = attrs.insert(crate::doc::AttrKey::Level, 1_i64);
            }
            let body = crate::doc::get_block_text(&document, &heading);
            let _ = body.insert(0, &format!("Heading {index}"));
            let Some(paragraph) = crate::doc::create_block(&document, None, BlockType::Paragraph)
            else {
                break;
            };
            let _ = crate::doc::blocks(&document).mov_after(paragraph, heading);
            grow(&document, &paragraph, 12);
            ids.push(heading);
            last = paragraph;
        }
        (document, ids)
    }

    #[test]
    fn settling_stops_once_the_pages_hold_and_never_runs_past_its_bound() {
        let (document, headings) = outline(40);
        let mut paginator = super::shipped_paginator();
        let roots = crate::logic::Roots::watch(&document);
        let _ = paginator.full(&document, &roots);
        let passes = paginator.settle_toc(&document, &roots);
        // `PROSE-019`: at least one pass, since the first layout measured the
        // entries on no page at all, and never more than the bound.
        assert!(
            passes > Count::<Passes>::ZERO && passes <= TOC_SETTLE_PASSES,
            "{passes}"
        );
        let tree = crate::doc::blocks(&document);
        let pages = crate::toc::heading_pages(&tree, &paginator.layout().blocks);
        assert_eq!(&pages, paginator.toc_pages());
        assert_eq!(pages.len(), headings.len());
        // Settled, a second call finds nothing to move.
        assert_eq!(
            paginator.settle_toc(&document, &roots),
            Count::<Passes>::ZERO
        );
    }

    #[test]
    fn a_reflow_does_not_settle_the_table_of_contents() {
        let (document, headings) = outline(20);
        let mut paginator = super::shipped_paginator();
        let roots = crate::logic::Roots::watch(&document);
        let _ = paginator.full(&document, &roots);
        let _ = paginator.settle_toc(&document, &roots);
        let settled = paginator.toc_pages().clone();
        let Some(first) = headings.first() else {
            return;
        };
        // A page break ahead of the first heading moves every heading a page
        // down.
        let Some(page_break) = crate::doc::create_block(&document, None, BlockType::PageBreak)
        else {
            return;
        };
        let _ = crate::doc::blocks(&document).mov_before(page_break, *first);
        let _ = paginator.reflow(&document, &roots, &[page_break]);
        // `PROSE-084`: the keystroke path laid the document out and left the
        // entries on the pages they had.
        assert_eq!(paginator.toc_pages(), &settled);
        let tree = crate::doc::blocks(&document);
        let moved = crate::toc::heading_pages(&tree, &paginator.layout().blocks);
        assert_ne!(&moved, paginator.toc_pages());
    }
}

/// What two peers on one document have to agree on (`PROSE-109`, `PROSE-110`,
/// `PROSE-111`).
///
/// The faces are the only input a document does not carry. Ambre ships its
/// own, so the base set is the same bytes everywhere and only script coverage
/// can differ. These hold the three consequences. A context holding extra
/// faces measures no differently. A measurement short of a face says so, and
/// a face that arrives throws the layout away.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod convergence {
    use crate::message::BlockType;
    use ambre_core::Count;
    use ambre_draw::LazyFont;
    use loro::LoroDoc;
    use proptest::prelude::*;

    use super::{Paginator, ShapedRuns};

    /// Where the faces the application ships sit in the workspace.
    const FONT_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../ambre-app/fonts/");

    /// A document of one paragraph per entry.
    fn document_of(paragraphs: &[String]) -> LoroDoc {
        let document = LoroDoc::new();
        for text in paragraphs {
            let Some(id) = crate::doc::create_block(&document, None, BlockType::Paragraph) else {
                break;
            };
            let body = crate::doc::get_block_text(&document, &id);
            let _ = body.insert(0, text);
        }
        document
    }

    /// A paginator whose measurer holds the base faces plus the named files.
    fn paginator_with(files: &[&str]) -> Paginator {
        let mut paginator = super::shipped_paginator();
        for file in files {
            let Ok(bytes) = std::fs::read(format!("{FONT_DIR}{file}")) else {
                continue;
            };
            paginator.register_faces(&ambre_draw::FontFace::new(ambre_core::Payload::<
                ambre_core::FontBytes,
            >::new(bytes)));
        }
        paginator
    }

    /// A latin paragraph, of a length the generator picks.
    fn any_paragraph() -> impl Strategy<Value = String> {
        (1usize..30).prop_map(|words| {
            let mut text = String::new();
            for word in 0..words {
                text.push_str(&format!("word{word} "));
            }
            text
        })
    }

    proptest! {
        /// Two peers covering the same scripts break one document alike
        /// (`PROSE-109`).
        ///
        /// The second peer holds two faces the first does not, and the text
        /// asks for neither. A resolution that read the context would answer
        /// differently on the two, and the layouts would part.
        #[test]
        fn two_peers_covering_the_same_scripts_paginate_alike(
            paragraphs in proptest::collection::vec(any_paragraph(), 0..20)
        ) {
            let document = document_of(&paragraphs);
            let mut one = paginator_with(&[]);
            let mut other = paginator_with(&[
                "NotoSansArabic-Regular.ttf",
                "NotoSansDevanagari-Regular.ttf",
            ]);
            let roots = crate::logic::Roots::watch(&document);
            let here = one.full(&document, &roots).clone();
            let there = other.full(&document, &roots).clone();
            prop_assert_eq!(here.page_count, there.page_count);
            prop_assert_eq!(here.blocks, there.blocks);
        }
    }

    /// A document the base faces cover names no missing script (`PROSE-110`).
    #[test]
    fn a_latin_document_names_no_missing_script() {
        let document = document_of(&["a plain latin paragraph".to_owned()]);
        let mut paginator = paginator_with(&[]);
        let roots = crate::logic::Roots::watch(&document);
        assert!(paginator.full(&document, &roots).missing_scripts.is_empty());
    }

    /// A measurement short of a face says which script it was short of
    /// (`PROSE-110`).
    #[test]
    fn a_script_with_no_face_is_named_in_the_layout() {
        let document = document_of(&["\u{4e00}\u{4e8c}\u{4e09}".repeat(40)]);
        let mut paginator = paginator_with(&[]);
        let roots = crate::logic::Roots::watch(&document);
        let layout = paginator.full(&document, &roots);
        assert!(layout.missing_scripts.contains(LazyFont::Cjk.as_set()));
    }

    /// A body set in the page serif names the face as missing until it
    /// arrives. Its arrival lays every block out again on it
    /// (`PROSE-UI-286`).
    #[test]
    fn the_page_serif_is_missing_until_it_arrives_then_lays_the_page_out_again() {
        let paragraphs: Vec<String> = (0..4)
            .map(|_| "Dear members, the autumn workshop showed it. ".repeat(6))
            .collect();
        let document = LoroDoc::new();
        crate::doc::seed(&document).expect("a seeded document");
        for text in &paragraphs {
            let id =
                crate::doc::create_block(&document, None, BlockType::Paragraph).expect("a block");
            let _ = crate::doc::get_block_text(&document, &id).insert(0, text);
        }
        crate::doc::write_default_font(
            &document,
            &ambre_core::FontFamily::Other(
                ambre_draw::BundledFamily::PageSerif.face_name().to_owned(),
            ),
        )
        .expect("the body font is written");
        let mut paginator = Paginator::new();
        for file in [
            "NotoSans-Regular.ttf",
            "NotoSans-Bold.ttf",
            "NotoSans-Italic.ttf",
            "NotoSans-BoldItalic.ttf",
        ] {
            let bytes = std::fs::read(format!("{FONT_DIR}{file}")).expect("a base face");
            paginator.register_faces(&ambre_draw::FontFace::new(ambre_core::Payload::<
                ambre_core::FontBytes,
            >::new(bytes)));
        }
        let roots = crate::logic::Roots::watch(&document);
        let after_full = {
            let layout = paginator.full(&document, &roots);
            assert!(
                layout
                    .missing_scripts
                    .contains(LazyFont::PageSerif.as_set())
            );
            paginator.shaped()
        };
        for file in [
            "NotoSerif-Regular.ttf",
            "NotoSerif-Bold.ttf",
            "NotoSerif-Italic.ttf",
        ] {
            let bytes = std::fs::read(format!("{FONT_DIR}{file}")).expect("a page face");
            paginator.register_faces(&ambre_draw::FontFace::new(ambre_core::Payload::<
                ambre_core::FontBytes,
            >::new(bytes)));
        }
        let layout = paginator.reflow(&document, &roots, &[]).clone();
        assert!(
            paginator.shaped().get() > after_full.get(),
            "the arrival re-shapes the page"
        );
        assert!(layout.missing_scripts.is_empty());
    }

    /// A body set in Georgia names Gelasio as missing until it arrives
    /// (`CANVAS-103`). Its arrival lays every block out again on it.
    #[test]
    fn a_metric_face_is_missing_until_it_arrives_then_lays_the_page_out_again() {
        let paragraphs: Vec<String> = (0..4)
            .map(|_| "Dear members, the autumn workshop showed it. ".repeat(6))
            .collect();
        let document = LoroDoc::new();
        crate::doc::seed(&document).expect("a seeded document");
        for text in &paragraphs {
            let id =
                crate::doc::create_block(&document, None, BlockType::Paragraph).expect("a block");
            let _ = crate::doc::get_block_text(&document, &id).insert(0, text);
        }
        crate::doc::write_default_font(&document, &ambre_core::FontFamily::from_label("Georgia"))
            .expect("the body font is written");
        let face = LazyFont::Metric(
            ambre_core::MetricFace::Gelasio,
            ambre_draw::MetricStyle::Regular,
        );
        let mut paginator = Paginator::new();
        let register = |paginator: &mut Paginator, file: &str| {
            let bytes = std::fs::read(format!("{FONT_DIR}{file}")).expect("a shipped face");
            paginator.register_faces(&ambre_draw::FontFace::new(ambre_core::Payload::<
                ambre_core::FontBytes,
            >::new(bytes)));
        };
        for file in ["NotoSans-Regular.ttf", "NotoSans-Bold.ttf"] {
            register(&mut paginator, file);
        }
        let roots = crate::logic::Roots::watch(&document);
        let after_full = {
            let layout = paginator.full(&document, &roots);
            assert!(layout.missing_scripts.contains(face.as_set()));
            paginator.shaped()
        };
        for url in face.asset_urls() {
            register(&mut paginator, url.as_str().trim_start_matches("/fonts/"));
        }
        let layout = paginator.reflow(&document, &roots, &[]).clone();
        assert!(
            paginator.shaped().get() > after_full.get(),
            "the arrival re-shapes the page"
        );
        assert!(layout.missing_scripts.is_empty());
    }

    /// A face that arrives after a layout was measured throws it away
    /// (`PROSE-111`).
    ///
    /// Every block of that script re-shapes, wherever it sits, so the reflow
    /// takes the full path however little the edit named.
    #[test]
    fn a_face_that_arrives_forces_a_full_recomputation() {
        let paragraphs: Vec<String> = (0..6)
            .map(|_| "\u{4e00}\u{4e8c}\u{4e09}".repeat(40))
            .collect();
        let document = document_of(&paragraphs);
        let mut paginator = paginator_with(&[]);
        let roots = crate::logic::Roots::watch(&document);
        let after_full = {
            let layout = paginator.full(&document, &roots);
            assert!(layout.missing_scripts.contains(LazyFont::Cjk.as_set()));
            paginator.shaped()
        };
        let Ok(bytes) = std::fs::read(format!("{FONT_DIR}NotoSansSC-Regular.otf")) else {
            return;
        };
        paginator.register_faces(&ambre_draw::FontFace::new(ambre_core::Payload::<
            ambre_core::FontBytes,
        >::new(bytes)));
        let layout = paginator.reflow(&document, &roots, &[]).clone();
        assert_eq!(
            paginator.shaped(),
            after_full.plus(Count::<ShapedRuns>::of(paragraphs.len()))
        );
        assert!(layout.missing_scripts.is_empty());
    }
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod held {
    //! The runs held near the pages the view shows (`PROSE-136`, `PROSE-137`,
    //! `PROSE-138`).

    use super::{HELD_MARGIN, Paginator, shipped_paginator};
    use crate::layout::measure::ShapedRuns;
    use crate::layout::run::{RunChar, ShapedRun};
    use crate::message::{BlockType, Page};
    use ambre_core::Count;
    use ambre_core::index::{Pos, Span};
    use ambre_draw::BoundingBox;
    use loro::{LoroDoc, TreeID};

    /// A document of `count` paragraphs of forty words, a few to a page.
    fn novel(count: usize) -> (LoroDoc, Vec<TreeID>) {
        let document = LoroDoc::new();
        let text = vec!["word"; 40].join(" ");
        let mut ids = Vec::new();
        for _ in 0..count {
            let Some(id) = crate::doc::create_block(&document, None, BlockType::Paragraph) else {
                break;
            };
            let _ = crate::doc::get_block_text(&document, &id).insert(0, &text);
            ids.push(id);
        }
        (document, ids)
    }

    /// Three pages from `first`.
    fn three_from(first: usize) -> Span<Page> {
        let first = Pos::<Page>::from_usize(first);
        first.through(first + ambre_core::index::Len::<Page>::new(2))
    }

    /// The pages at the start, in the middle and at the end of `paginator`.
    fn start_middle_end(paginator: &Paginator) -> [Span<Page>; 3] {
        let pages = paginator.layout().page_count.to_usize();
        [three_from(0), three_from(pages / 2), three_from(pages - 3)]
    }

    /// What a run draws and where its caret goes, offset by offset.
    fn picture(run: &ShapedRun) -> (String, Vec<BoundingBox>) {
        let data = run.data();
        let carets = (0..=data.len().to_usize())
            .map(|offset| data.caret_box(Pos::<RunChar>::from_usize(offset)))
            .collect();
        (data.text().to_owned(), carets)
    }

    /// `PROSE-136`: wherever the view stands, only a block near the pages it
    /// shows holds a run. Each block it shows holds one.
    #[test]
    fn a_long_document_holds_the_runs_of_the_pages_shown_alone() {
        let (document, _) = novel(480);
        let mut paginator = shipped_paginator();
        let roots = crate::logic::Roots::watch(&document);
        let _ = paginator.full(&document, &roots);
        let pages = paginator.layout().page_count.to_usize();
        assert!(pages > 30, "{pages} pages");
        for shown in start_middle_end(&paginator) {
            let _ = paginator.hold(&document, shown);
            let shown = paginator.clamp(shown);
            let (first, last) = (shown.start, shown.last().expect("a page"));
            let (near_first, near_last) = (first - HELD_MARGIN, last + HELD_MARGIN);
            let blocks = &paginator.layout().blocks;
            for (placed, measured) in blocks.iter().zip(&paginator.measured) {
                let on = placed.last_page() >= first && placed.page_start <= last;
                let near = placed.last_page() >= near_first && placed.page_start <= near_last;
                assert!(measured.run.is_none() || near, "a far run is held");
                assert!(!on || measured.run.is_some(), "a page shown lacks a run");
            }
            let bound = blocks
                .iter()
                .filter(|placed| placed.last_page() >= near_first && placed.page_start <= near_last)
                .count();
            assert!(paginator.runs_held() <= Count::<ShapedRuns>::of(bound));
            assert!(paginator.runs_held() < Count::<ShapedRuns>::of(blocks.len() / 2));
        }
    }

    /// Every block holding its run lies between `first` and `last`.
    fn runs_lie_between(paginator: &Paginator, first: Pos<Page>, last: Pos<Page>) {
        let blocks = &paginator.layout().blocks;
        for (placed, measured) in blocks.iter().zip(&paginator.measured) {
            let inside = placed.last_page() >= first && placed.page_start <= last;
            assert!(
                measured.run.is_none() || inside,
                "a run held on {:?}",
                placed.page_start
            );
        }
    }

    /// `PROSE-139`: a full recomputation ends holding the runs near the pages
    /// the view shows alone, whether a layout stood before it or not.
    #[test]
    fn a_full_recomputation_keeps_the_runs_near_the_pages_shown_alone() {
        let (document, _) = novel(480);
        let mut paginator = shipped_paginator();
        let roots = crate::logic::Roots::watch(&document);
        let _ = paginator.full(&document, &roots);
        let floor = HELD_MARGIN + ambre_core::index::Len::<Page>::new(3);
        runs_lie_between(&paginator, Pos::<Page>::ZERO, Pos::<Page>::ZERO + floor);
        let [_, middle, _] = start_middle_end(&paginator);
        let _ = paginator.hold(&document, middle);
        let _ = paginator.full(&document, &roots);
        let middle = paginator.clamp(middle);
        let (first, last) = (middle.start, middle.last().expect("a page"));
        runs_lie_between(&paginator, first - HELD_MARGIN, last + floor);
        assert!(paginator.runs_held() > Count::<ShapedRuns>::ZERO);
    }

    /// `PROSE-137`: a run dropped and shaped again draws, breaks and places
    /// its caret as the one it replaces.
    #[test]
    fn a_run_dropped_then_shaped_again_draws_as_the_one_it_replaces() {
        let (document, ids) = novel(480);
        let mut paginator = shipped_paginator();
        let roots = crate::logic::Roots::watch(&document);
        let _ = paginator.full(&document, &roots);
        let [start, _, end] = start_middle_end(&paginator);
        let first = ids.first().expect("a block");
        let index = |paginator: &Paginator| paginator.order[first].to_usize();
        let before = paginator.measured[index(&paginator)]
            .run
            .clone()
            .expect("measured with a run");
        let _ = paginator.hold(&document, end);
        assert!(paginator.measured[index(&paginator)].run.is_none());
        let _ = paginator.hold(&document, start);
        let window = paginator.window(start);
        let again = window
            .blocks
            .get(first)
            .expect("the view gets the run back");
        assert!(again != &before, "a new run, not the one kept");
        assert_eq!(picture(again), picture(&before));
        assert_eq!(again.data().line_tops(), before.data().line_tops());
    }

    /// `PROSE-138`: holding pages shapes the runs dropped on them, and a
    /// page in the margin still holding its runs shapes nothing.
    #[test]
    fn holding_pages_shapes_again_only_the_runs_it_dropped() {
        let (document, _) = novel(480);
        let mut paginator = shipped_paginator();
        let roots = crate::logic::Roots::watch(&document);
        let _ = paginator.full(&document, &roots);
        let [start, _, end] = start_middle_end(&paginator);
        // The runs of the start were kept by the full pass: nothing to shape.
        assert_eq!(paginator.hold(&document, start), Count::<ShapedRuns>::ZERO);
        let shown = paginator.clamp(end);
        let (first, last) = (shown.start, shown.last().expect("a page"));
        let on_end = paginator
            .layout()
            .blocks
            .iter()
            .filter(|placed| placed.last_page() >= first && placed.page_start <= last)
            .count();
        assert_eq!(
            paginator.hold(&document, end),
            Count::<ShapedRuns>::of(on_end)
        );
        // Two pages back shapes the pages it adds. Each of the two windows
        // then lies in the margin of the other, so going to and fro shapes
        // nothing.
        let back = three_from(first.to_usize() - 2);
        assert!(paginator.hold(&document, back) > Count::<ShapedRuns>::ZERO);
        for _ in 0..2 {
            assert_eq!(paginator.hold(&document, end), Count::<ShapedRuns>::ZERO);
            assert_eq!(paginator.hold(&document, back), Count::<ShapedRuns>::ZERO);
        }
    }
}
