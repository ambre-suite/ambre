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
use crate::logic::layout::beside::NotesPlace;
use crate::logic::layout::measure::{Block, Measurer, ShapedRuns};
use crate::logic::layout::part::Parts;
use crate::logic::layout::pass::{self, PageLayout};
use crate::logic::layout::place::{self, BlockLayout, MeasuredBlock, Placement};
use crate::logic::layout::ref_texts::{RefPages, RefTexts};
use crate::logic::layout::run::LayoutVersion;
use crate::logic::layout::run::{Flow, ShapedLayout, TextEnds, text_ends};
use crate::message::{BlockType, Page};
use ambre_core::Flag as _;
use ambre_core::Rank;
use ambre_core::index::{Len, Pos, Span};
use ambre_core::{Count, Doc, Px};
use loro::{LoroDoc, TreeID};
use std::collections::HashMap;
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

impl Sheet {
    /// Where this layout draws the notes a text calls.
    fn notes_place(self) -> NotesPlace {
        match self {
            Self::Paged => NotesPlace::Foot,
            Self::Flow(_) => NotesPlace::UnderText,
        }
    }
}

ambre_core::define_flag! {
    /// Whether a layout draws a cross reference, whose text a pause settles.
    pub(crate) enum DrawsRefs {
        /// No block it shaped holds one.
        None,
        /// At least one block holds one.
        Some,
    }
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
    pub(super) measurer: Measurer,
    sheet: Sheet,
    /// The parts the last layout was placed on, each with its bands
    /// (`PROSE-076`).
    pub(super) parts: Parts,
    /// What the last layout inherited from the document. A change to any of
    /// it re-styles every block, so no tail can be reused (`PROSE-082`).
    pub(super) defaults: document::DocDefaults,
    pub(super) measured: Vec<MeasuredBlock>,
    pub(super) layout: PageLayout,
    /// The page each heading started on when the tables of contents were
    /// last measured. Only [`Paginator::settle_toc`] moves it.
    pub(super) toc_pages: HashMap<TreeID, Rank<Page>>,
    /// What each cross reference the layout met is drawn as.
    pub(super) refs: RefTexts,
    /// The footnotes the last layout was placed with (`PROSE-117`).
    pub(super) notes: pass::NotePlan,
    /// Stamped on each layout this paginator hands over, so the view can
    /// tell a late one from a new one (`PROSE-UI-016`).
    pub(super) version: ambre_core::Seq<LayoutVersion>,
    /// Every block of the layout, by its place in the flow. Shared by every
    /// window handed over, and built again only when the blocks change.
    pub(super) order: Arc<HashMap<TreeID, Pos<Flow>>>,
    /// The first and the last block holding text.
    pub(super) ends: Option<TextEnds>,
    /// The pages the view last asked for. A full recomputation keeps the
    /// runs near them alone as it measures (`PROSE-139`).
    pub(super) near: Span<Page>,
}

impl Default for Paginator {
    fn default() -> Self {
        Self::new()
    }
}

/// What the last layout measured, for a pass that shapes the edited blocks
/// alone.
struct Known<'a> {
    /// The blocks no edit touched, whose measurement holds. A table of
    /// contents is never one: it reads every heading, so any edit may have
    /// changed it.
    cached: HashMap<TreeID, &'a MeasuredBlock>,
    /// The blocks an edit touched, as they were.
    edited: HashMap<TreeID, &'a MeasuredBlock>,
}

impl<'a> Known<'a> {
    fn of(measured: &'a [MeasuredBlock], dirty: &[TreeID]) -> Self {
        let named = |edited: bool| {
            measured
                .iter()
                .filter(move |block| dirty.contains(&block.block_id) == edited)
        };
        Self {
            cached: named(false)
                .filter(|block| block.block_type != BlockType::Toc)
                .map(|block| (block.block_id, block))
                .collect(),
            edited: named(true).map(|block| (block.block_id, block)).collect(),
        }
    }

    /// Whether the root block `id` may be a section break: it is one, or its
    /// type is not known here.
    fn may_open_part(&self, id: &TreeID) -> bool {
        self.cached
            .get(id)
            .is_none_or(|block| block.block_type == BlockType::SectionBreak)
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
            parts: Parts::default(),
            defaults: document::DocDefaults::default(),
            measured: Vec::new(),
            layout: PageLayout::default(),
            toc_pages: HashMap::new(),
            refs: RefTexts::default(),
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

    /// The parts the next layout is placed on: the ones of the document, or
    /// the flow the view asked for. `breaks` are the blocks that may open one.
    fn read_parts(
        &mut self,
        document: &LoroDoc,
        roots: &Roots,
        breaks: impl IntoIterator<Item = TreeID>,
    ) -> Parts {
        Parts::read(
            &mut self.measurer,
            (document, roots, &self.refs),
            self.sheet,
            breaks,
        )
    }

    /// Place every block, on pages or down the flow.
    fn place_all(&self, measured: &[MeasuredBlock], parts: &Parts) -> Placement {
        match self.sheet {
            Sheet::Paged => place::place(measured, parts.first.body_height()),
            Sheet::Flow(_) => place::flow(
                measured,
                crate::logic::layout::geometry::FLOW_SLICE,
                crate::logic::layout::geometry::FLOW_PAD_TOP,
            ),
        }
    }

    /// The pages the tables of contents list, which a flow takes from the
    /// paged layout: its slices are no page (`PROSE-UI-357`).
    pub fn take_toc_pages(&mut self, pages: &HashMap<TreeID, Rank<Page>>) {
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

    /// The version stamped on the layout in force.
    #[must_use]
    pub fn version(&self) -> ambre_core::Seq<LayoutVersion> {
        self.version
    }

    /// The page a block starts on, when the layout holds it.
    #[must_use]
    pub fn page_of(&self, block: &TreeID) -> Option<Pos<Page>> {
        let index = *self.order.get(block)?;
        Some(self.layout.blocks.get(index.to_usize())?.page_start)
    }

    /// The text of the note held in `block`, as the plan shaped it.
    #[cfg(test)]
    pub(crate) fn note_text(
        &self,
        block: &TreeID,
    ) -> Option<&crate::logic::layout::run::ShapedRun> {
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
        self.defaults = document::read_defaults(document, roots);
        // Every block is about to be shaped again, so what an earlier run was
        // missing says nothing about this one (`PROSE-110`).
        self.measurer.forget_missing();
        self.refs.clear();
        // The parts first, their bands included: they decide the height every
        // page leaves the body (`PROSE-076`).
        let body = document::live_body(document, roots);
        let breaks = body.iter().map(|block| block.id());
        let parts = self.read_parts(document, roots, breaks);
        // Every note numbered before the first block is placed (`PROSE-117`).
        self.notes =
            pass::NotePlan::read(&mut self.measurer, (document, roots, &self.refs), &parts);
        let body_height = parts.tallest_body();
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
            (document, roots, &self.refs),
            (&parts, &self.defaults, self.sheet.notes_place()),
            (&HashMap::new(), &HashMap::new()),
            &self.toc_pages,
            &self.notes,
            (&body, Some(&keep)),
        );
        let placement = self.place_all(&measured, &parts);
        self.commit(parts, measured, placement, Pos::<Page>::ZERO);
        &self.layout
    }

    /// Lay the document out again after an edit to the blocks named in
    /// `dirty`.
    ///
    /// A block not named keeps the measurement it already had, so it is never
    /// shaped twice (`PROSE-083`). A page-box change is not an edit this path
    /// takes: it falls back to a full recomputation (`PROSE-082`).
    pub fn reflow(&mut self, document: &LoroDoc, roots: &Roots, dirty: &[TreeID]) -> &PageLayout {
        let mut dirty = dirty.to_vec();
        dirty.extend(self.refresh_refs(document, roots));
        let dirty = dirty.as_slice();
        // A band is out of the flow, so no dirty set names it. Measuring the
        // four again is a few short paragraphs, and a band that moved changes
        // every page's body height: that is a full recomputation.
        //
        // A block measured before keeps its type, so one edit looks for the
        // section breaks among a few blocks and not in the whole document.
        let body = document::live_body(document, roots);
        let known = Known::of(&self.measured, dirty);
        let breaks: Vec<TreeID> = body
            .iter()
            .map(|block| block.id())
            .filter(|id| known.may_open_part(id))
            .collect();
        let parts = Parts::read(
            &mut self.measurer,
            (document, roots, &self.refs),
            self.sheet,
            breaks,
        );
        if parts != self.parts
            || document::read_defaults(document, roots) != self.defaults
            || self.measured.is_empty()
            || self.measurer.coverage_grew(self.layout.missing_scripts)
        {
            // A face that arrived since the last run re-shapes every block of
            // its script, wherever they sit, so no tail survives
            // (`PROSE-111`).
            return self.full(document, roots);
        }
        let (key, calls) = pass::NotePlan::key_of(document, roots, &self.refs, &parts);
        if key != self.notes.key {
            // A call added or removed renumbers every later note, and a note
            // edited changes its reservation: no cached block answers for
            // either (`PROSE-035`).
            return self.full(document, roots);
        }
        // Same heights, and perhaps new text: the view draws the runs just
        // shaped.
        self.parts = parts;
        self.notes.follow_calls(calls);
        let measured = pass::measure_document_with(
            &mut self.measurer,
            (document, roots, &self.refs),
            (&self.parts, &self.defaults, self.sheet.notes_place()),
            (&known.cached, &known.edited),
            &self.toc_pages,
            &self.notes,
            (&body, None),
        );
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
        let placement = self.replace_tail(&measured, from);
        let first_dirty = first_dirty_page(&self.layout.blocks, &placement.blocks);
        self.commit(self.parts.clone(), measured, placement, first_dirty);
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
                .any(|block| self.notes.touches(block) || self.parts.draws_band(block));
        if !still {
            return self.reflow(document, roots, dirty);
        }
        let known = Known::of(&self.measured, dirty);
        let measured = pass::measure_document_with(
            &mut self.measurer,
            (document, roots, &self.refs),
            (&self.parts, &self.defaults, self.sheet.notes_place()),
            (&known.cached, &known.edited),
            &self.toc_pages,
            &self.notes,
            (&document::live_body(document, roots), None),
        );
        let Some(from) = first_difference(&self.measured, &measured) else {
            self.measured = measured;
            self.version = self.version.next();
            self.layout.first_dirty_page = None;
            return &self.layout;
        };
        let placement = self.replace_tail(&measured, from);
        let first_dirty = first_dirty_page(&self.layout.blocks, &placement.blocks);
        self.commit(self.parts.clone(), measured, placement, first_dirty);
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
            let pages = toc::heading_pages(&tree, &self.layout);
            let referring = self.refresh_refs(document, roots);
            if pages == self.toc_pages && referring.is_empty() {
                break;
            }
            self.toc_pages = pages;
            let _ = self.reflow(document, roots, &referring);
            passes = passes.incremented();
        }
        passes
    }

    /// Read the page of every block off the layout on hand, for the
    /// references. A flow keeps the pages it was given: its slices are no
    /// page (`PROSE-UI-357`).
    fn read_ref_pages(&mut self) {
        if self.sheet == Sheet::Paged {
            self.refs
                .take_pages(Arc::new(RefPages::of(&self.layout, &self.order)));
        }
    }

    /// Resolve the references again, and answer the blocks one changed in
    /// (`PROSE-FEAT-130`).
    fn refresh_refs(&self, document: &LoroDoc, roots: &Roots) -> Vec<TreeID> {
        self.refs.refresh(document, roots)
    }

    /// Whether the layout draws a cross reference.
    pub(crate) fn draws_refs(&self) -> DrawsRefs {
        DrawsRefs::from_bool(!self.refs.is_empty())
    }

    /// The pages the references were last resolved against.
    pub(crate) fn ref_pages(&self) -> Arc<RefPages> {
        self.refs.pages()
    }

    /// Resolve the references of a flow against the pages of the paged
    /// layout. Answers the blocks one changed in.
    pub(crate) fn take_ref_pages(
        &mut self,
        document: &LoroDoc,
        roots: &Roots,
        pages: Arc<RefPages>,
    ) -> Vec<TreeID> {
        if Arc::ptr_eq(&self.refs.pages(), &pages) {
            return Vec::new();
        }
        self.refs.take_pages(pages);
        self.refs.refresh(document, roots)
    }

    /// The heading pages the tables of contents were last measured on.
    pub(crate) fn toc_pages(&self) -> &HashMap<TreeID, Rank<Page>> {
        &self.toc_pages
    }

    /// Place the tail from `from`, keeping the head of the layout as it is.
    ///
    /// Placement resumes on the cursor the block before `from` left behind,
    /// and stops as soon as the cursor rejoins what it was (`PROSE-100`).
    ///
    /// It starts one block early. A heading goes to the next page with the
    /// block after it, so a change of that block may move it (`PROSE-074`).
    fn replace_tail(&self, measured: &[MeasuredBlock], from: Pos<Block>) -> Placement {
        let mut from = from.prev().unwrap_or(from);
        // A picture goes to the page that holds the lines beside it, so an edit
        // of one of them may move it (`PROSE-FEAT-539`).
        while let Some(before) = from.prev()
            && measured
                .get(from.to_usize())
                .is_some_and(|block| block.beside.is_some())
        {
            from = before;
        }
        // A flow is arithmetic over the heights alone, a few microseconds a
        // thousand blocks, so it is placed whole rather than resumed.
        if matches!(self.sheet, Sheet::Flow(_)) {
            return self.place_all(measured, &self.parts);
        }
        let Some(resume) = self.cursor_before(from) else {
            return self.place_all(measured, &self.parts);
        };
        let mut cursor = resume;
        let mut placed: Vec<BlockLayout> = match self.layout.blocks.get(..from.to_usize()) {
            Some(head) => head.to_vec(),
            None => return self.place_all(measured, &self.parts),
        };
        // The tail can only be reused when the sequence still has the same
        // shape. An inserted or deleted block shifts every index after it, so
        // an old entry would then answer for another block. So does a block
        // that moved, or a second one an edit changed: the cursor may rejoin
        // before it.
        let same_shape = measured.len() == self.measured.len();
        let settled = past_last_difference(&self.measured, measured);
        let stopped =
            place::place_tail_until(measured, from, &mut cursor, &mut placed, |index, live| {
                same_shape && index >= settled && self.cursor_before(index) == Some(*live)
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
    fn cursor_before(&self, from: Pos<Block>) -> Option<place::Cursor> {
        let index = from.prev()?.to_usize();
        let entry = self.layout.blocks.get(index)?;
        let block = self.measured.get(index)?;
        let part = self.parts.of(self.layout.part_on(entry.page_start));
        Some(place::cursor_after(entry, block, part.body_height()))
    }

    fn commit(
        &mut self,
        parts: Parts,
        measured: Vec<MeasuredBlock>,
        placement: Placement,
        first_dirty: Pos<Page>,
    ) {
        self.parts = parts;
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
        self.layout = pass::layout_of(&self.parts, &placement);
        self.layout.fonts = crate::logic::document::DocFonts::of(&self.defaults);
        if matches!(self.sheet, Sheet::Flow(_)) {
            self.layout.flow = Some(pass::Flowed {
                sheet_width: self.parts.printed_width,
            });
        }
        self.layout.first_dirty_page = Some(first_dirty);
        self.layout.missing_scripts = self.measurer.missing();
        self.read_ref_pages();
    }
}

/// `pages` and the [`HELD_MARGIN`] pages on each side of them (`PROSE-136`).
pub(super) fn widened(pages: Span<Page>) -> Span<Page> {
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

/// The index after the last block that differs, in two sequences of one
/// length. Every block from there on is the one it was.
#[must_use]
fn past_last_difference(before: &[MeasuredBlock], after: &[MeasuredBlock]) -> Pos<Block> {
    let same = before
        .iter()
        .rev()
        .zip(after.iter().rev())
        .take_while(|(old, new)| old == new)
        .count();
    Pos::<Block>::from_usize(after.len().saturating_sub(same))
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
