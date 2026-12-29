//! Pass 1: what each block costs
//! (`features/ambre-spec-prose-pagination.md section 2`).
//!
//! The walk is a depth-first pre-order traversal of the block tree, and that
//! walk is the document flow (`PROSE-077`). Each block is measured against
//! what its type is, and the result is the flat sequence placement consumes.
//! Nothing here writes to the document it reads (`PROSE-079`).

use super::beside::{self, BesideRoom, NotesPlace};
#[cfg(test)]
use super::geometry::PageBox;
pub use super::note_plan::NOTE_GAP;
#[cfg(test)]
pub(crate) use super::note_plan::NoteKey;
pub(crate) use super::note_plan::NotePlan;
pub use super::part::PartLayout;
use super::part::Parts;
use super::picture::{height_of, picture_shape};
#[cfg(test)]
pub(crate) use super::table::column_widths;
pub(crate) use super::table::{cell_style, row_min_height, row_whole};
use super::table::{table_calls, table_metrics};
use crate::logic::Roots;
use crate::logic::document::{self, Live};
use crate::logic::layout::measure::{EffectiveStyle, Measurer};
use crate::logic::layout::place::{self, BlockLayout, FootnoteLayout, MeasuredBlock, Placement};
use crate::logic::layout::ref_texts::RefTexts;
use crate::logic::layout::reflow::Sheet;
use crate::logic::layout::run::ShapedRun;
use crate::message::{BlockType, DocChar, KeepTogether, KeepWithNext, LoneLines, Page};
use ambre_core::Rank;
use ambre_core::index::{Len, Pos, Span};
use ambre_core::{Doc, Flags, Px};
use ambre_draw::LazyScripts;
use loro::{LoroDoc, LoroTree, TreeID};
use std::collections::HashMap;
use std::sync::Arc;

/// The height of a horizontal rule: one pixel of the document, per the
/// measurement table of the pagination spec.
const RULE_HEIGHT: Px<Doc> = Px::<Doc>::new(1.0);

/// The weight every heading is set in. The panel names it after the heading
/// font, as the default styles of the mockup do.
pub const HEADING_WEIGHT: ambre_core::Weight = ambre_core::Weight::Bold;

/// The whole document laid out: its parts, and every block on a page.
///
/// The single source of truth for both the screen and PDF export
/// (`PROSE-064`). Derived on every recomputation and stored nowhere
/// (`PROSE-033`, `PROSE-065`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageLayout {
    /// The first part of the document: its sheet, its bands and its numbers.
    pub first_part: PartLayout,
    /// One part per section break that opens one, in the order of the pages
    /// (`PROSE-FEAT-545`). Empty in a flow.
    pub later_parts: Arc<[PartLayout]>,
    /// The sections of the document, in the order of the text, whether this
    /// layout shows the pages or the flow. The context panel reads them.
    pub sections: Arc<[document::section::Section]>,
    /// The two default fonts the layout was measured with (`PROSE-UI-261`).
    pub fonts: document::DocFonts,
    pub page_count: Len<Page>,
    pub blocks: Vec<BlockLayout>,
    /// The first page this layout differs from the one it replaces on
    /// (`PROSE-067`). `None` when nothing moved, and the first page for a layout
    /// that replaces nothing.
    pub first_dirty_page: Option<Pos<Page>>,
    /// The scripts the document uses that no loaded face covered when this
    /// layout was measured (`PROSE-110`).
    ///
    /// Empty is the settled case. Every run shaped on a face that has the
    /// glyphs, so a peer with the same shipped faces measures the same
    /// heights. A non-empty set means some text shaped into tofu, so a page
    /// number taken from here is not one to store (`PROSE-112`).
    pub missing_scripts: Flags<LazyScripts>,
    /// `Some` for a flow, the view a narrow canvas reads (`PROSE-UI-354`):
    /// one continuous sheet cut into slices, with no page break. `None` for
    /// the pages a print draws.
    pub flow: Option<Flowed>,
}

/// What a flow layout stands in for (`PROSE-UI-354`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flowed {
    /// The width of the printed page, which decides whether a canvas reads
    /// the pages or the flow.
    pub sheet_width: Px<Doc>,
}

impl PageLayout {
    /// `pages` pages of `width` by `height`, with no block and no margin.
    #[cfg(test)]
    pub(crate) fn blank(width: Px<Doc>, height: Px<Doc>, pages: Len<Page>) -> Self {
        Self {
            first_part: PartLayout::on(PageBox {
                page_width: width,
                page_height: height,
                ..PageBox::default()
            }),
            page_count: pages,
            ..Self::default()
        }
    }

    /// The width of the narrowest printed page of the document, whether this
    /// layout shows the pages or the flow. A canvas that shows it reads the
    /// pages, and scrolls across a wider one.
    #[must_use]
    pub fn sheet_width(&self) -> Px<Doc> {
        self.flow.map_or_else(
            || super::part::narrowest(self.parts().map(|part| part.sheet.page_width)),
            |flow| flow.sheet_width,
        )
    }

    /// Every part, in the order of the pages.
    pub fn parts(&self) -> impl Iterator<Item = &PartLayout> {
        std::iter::once(&self.first_part).chain(self.later_parts.iter())
    }

    /// The part `page` belongs to.
    #[must_use]
    pub fn part_on(&self, page: Pos<Page>) -> &PartLayout {
        let after = self.later_parts.partition_point(|part| part.first <= page);
        after
            .checked_sub(1)
            .and_then(|at| self.later_parts.get(at))
            .unwrap_or(&self.first_part)
    }

    /// The number a reader sees on `page` (`PROSE-FEAT-548`).
    #[must_use]
    pub fn number_of(&self, page: Pos<Page>) -> Rank<Page> {
        self.part_on(page).number_of(page)
    }

    /// The header and the footer drawn on the zero-based `page`.
    #[must_use]
    pub fn bands_on_page(
        &self,
        page: Pos<Page>,
    ) -> (Option<document::Band>, Option<document::Band>) {
        self.part_on(page).bands_on_page(page)
    }

    /// Whether `block` is the text of a band of the document.
    #[must_use]
    pub fn holds_band(&self, block: &TreeID) -> bool {
        self.parts().any(|part| part.bands.holds(block))
    }

    /// Every fragment visible on a page, continuations of split blocks
    /// included (`PROSE-066`). Empty for a page that carries nothing, and for
    /// one out of range (`PROSE-011`).
    pub fn blocks_on_page(&self, page: Pos<Page>) -> impl Iterator<Item = &BlockLayout> {
        self.blocks.iter().filter(move |block| block.shows_on(page))
    }

    /// The footnotes drawn at the foot of `page`, in the order of their
    /// ordinals (`PROSE-015`). Empty for a page that carries none.
    #[must_use]
    pub fn footnotes_on_page(&self, page: Pos<Page>) -> Vec<&FootnoteLayout> {
        let mut notes: Vec<&FootnoteLayout> = self
            .blocks
            .iter()
            .flat_map(|block| block.notes.iter())
            .filter(|note| note.page == page)
            .collect();
        notes.sort_by_key(|note| note.ordinal);
        notes
    }

    /// The same geometry, holding `blocks` in place of its own.
    #[must_use]
    pub fn with_blocks(&self, blocks: Vec<BlockLayout>) -> Self {
        Self {
            blocks,
            fonts: self.fonts.clone(),
            later_parts: Arc::clone(&self.later_parts),
            sections: Arc::clone(&self.sections),
            ..*self
        }
    }
}

/// Lay the whole document out.
///
/// The one entry point of a full recomputation: read the parts, measure
/// every block, then place them. The bands are measured before the first
/// block is placed (`PROSE-076`).
pub fn lay_out(measurer: &mut Measurer, document: &LoroDoc, roots: &Roots) -> PageLayout {
    let refs = RefTexts::default();
    let body = document::live_body(document, roots);
    let breaks = body.iter().map(|block| block.id());
    let parts = Parts::read(measurer, (document, roots, &refs), Sheet::Paged, breaks);
    let notes = NotePlan::read(measurer, (document, roots, &refs), &parts);
    let blocks = measure_document_with(
        measurer,
        (document, roots, &refs),
        (
            &parts,
            &document::read_defaults(document, roots),
            NotesPlace::Foot,
        ),
        (&HashMap::new(), &HashMap::new()),
        &HashMap::new(),
        &notes,
        (&body, None),
    );
    let placement = place::place(&blocks, parts.first.body_height());
    let mut layout = layout_of(&parts, &placement);
    layout.fonts = document::DocFonts::of(&document::read_defaults(document, roots));
    layout
}

/// Assemble the result from the parts and what placement returned.
#[must_use]
pub(crate) fn layout_of(parts: &Parts, placement: &Placement) -> PageLayout {
    let (first_part, later_parts) = parts.placed(placement);
    PageLayout {
        first_part,
        later_parts: later_parts.into(),
        sections: Arc::clone(&parts.sections),
        fonts: document::DocFonts::default(),
        page_count: placement.page_count,
        blocks: placement.blocks.clone(),
        first_dirty_page: Some(Pos::<Page>::ZERO),
        // The caller knows what its measurer was missing; this one assembles
        // geometry and placement alone.
        missing_scripts: Flags::<LazyScripts>::EMPTY,
        flow: None,
    }
}

/// One band block measured against the content width, before the cap
/// (`PROSE-016`).
#[must_use]
pub(crate) fn measure_band(
    measurer: &mut Measurer,
    (document, roots, refs): (&LoroDoc, &Roots, &RefTexts),
    id: &TreeID,
    content_width: Px<Doc>,
) -> MeasuredBlock {
    let Some(tree) = document::blocks_read(document, roots) else {
        return MeasuredBlock {
            block_id: *id,
            block_type: BlockType::Paragraph,
            height: Px::<Doc>::ZERO,
            space_before: Px::<Doc>::ZERO,
            space_after: Px::<Doc>::ZERO,
            keep_together: KeepTogether::Splittable,
            keep_with_next: KeepWithNext::Free,
            lone_lines: LoneLines::Guarded,
            same_style_gap: Default::default(),
            same_style: Default::default(),
            overhang: Px::<Doc>::ZERO,
            metrics: None,
            notes: Vec::new(),
            run: None,
            text_len: None,
            table: None,
            picture: None,
            code: None,
            list: None,
            beside: None,
            column: content_width,
            next_body: None,
        };
    };
    let defaults = document::read_defaults(document, roots);
    let (cached, toc_pages) = (HashMap::new(), HashMap::new());
    let scope = Walk {
        document,
        tree: &tree,
        defaults: &defaults,
        content_width: std::cell::Cell::new(content_width),
        parts: None,
        cached: &cached,
        previous: &cached,
        toc_pages: &toc_pages,
        roots,
        refs,
        notes: &NotePlan::default(),
        keep: None,
        consumed: std::cell::Cell::new(Px::<Doc>::ZERO),
        place: Place::Flow,
        beside: std::cell::Cell::new(None),
        notes_place: NotesPlace::Foot,
    };
    measure_one(measurer, &scope, id, BlockType::Paragraph, None)
}

/// Measure every block of the document, in flow order (`PROSE-077`).
#[must_use]
pub fn measure_document(
    measurer: &mut Measurer,
    document: &LoroDoc,
    roots: &Roots,
) -> Vec<MeasuredBlock> {
    let refs = RefTexts::default();
    let body = document::live_body(document, roots);
    let breaks = body.iter().map(|block| block.id());
    let parts = Parts::read(measurer, (document, roots, &refs), Sheet::Paged, breaks);
    let notes = NotePlan::read(measurer, (document, roots, &refs), &parts);
    measure_document_with(
        measurer,
        (document, roots, &refs),
        (
            &parts,
            &document::read_defaults(document, roots),
            NotesPlace::Foot,
        ),
        (&HashMap::new(), &HashMap::new()),
        &HashMap::new(),
        &notes,
        (&body, None),
    )
}

/// Measure every block, reusing a measurement the caller already holds.
///
/// A block found in `cached` is not shaped again (`PROSE-083`). The caller
/// decides what belongs there, which is every block its edit did not touch.
/// `toc_pages` holds the page each heading started on in the layout before,
/// which is what a table of contents is measured with (`PROSE-019`). `notes`
/// is the plan pass 0 read, and every call is measured against it.
///
/// `previous` holds what an edited block measured before, whose lines above
/// the edit its new run may keep (`PROSE-128`). `defaults` are the
/// document's, which the caller has read or already holds. `body` are the
/// roots of its body.
#[must_use]
pub(crate) fn measure_document_with(
    measurer: &mut Measurer,
    (document, roots, refs): (&LoroDoc, &Roots, &RefTexts),
    (parts, defaults, notes_place): (&Parts, &document::DocDefaults, NotesPlace),
    (cached, previous): (
        &HashMap<TreeID, &MeasuredBlock>,
        &HashMap<TreeID, &MeasuredBlock>,
    ),
    toc_pages: &HashMap<TreeID, Rank<Page>>,
    notes: &NotePlan,
    (body, keep): (&[document::Live], Option<&Keep<'_>>),
) -> Vec<MeasuredBlock> {
    let Some(tree) = document::blocks_read(document, roots) else {
        return Vec::new();
    };
    let mut measured = Vec::new();
    let scope = Walk {
        document,
        tree: &tree,
        defaults,
        content_width: std::cell::Cell::new(parts.first.sheet.content_width),
        parts: Some(parts),
        cached,
        previous,
        roots,
        refs,
        toc_pages,
        notes,
        keep,
        consumed: std::cell::Cell::new(Px::<Doc>::ZERO),
        place: Place::Flow,
        beside: std::cell::Cell::new(None),
        notes_place,
    };
    for root in body {
        walk(measurer, &scope, *root, &mut measured);
    }
    measured
}

/// Shape again the runs of the blocks `ids`, which were measured before and
/// whose runs were dropped (`PROSE-137`).
///
/// Each block is measured as the walk measures it, so its run breaks, draws
/// and places a caret as the one it replaces. A table keeps its cells and is
/// left out, as is a block the tree no longer holds. The caller passes what
/// the last layout was measured with, the room beside a picture included, so
/// no height moves.
#[must_use]
pub(crate) fn reshape(
    measurer: &mut Measurer,
    (document, roots, refs): (&LoroDoc, &Roots, &RefTexts),
    (parts, defaults): (&Parts, &document::DocDefaults),
    toc_pages: &HashMap<TreeID, Rank<Page>>,
    notes: &NotePlan,
    ids: &[(TreeID, Option<BesideRoom>)],
) -> Vec<(TreeID, ShapedRun)> {
    // The blocks were measured, so the tree exists and taking it attaches
    // nothing (`PROSE-079`).
    if ids.is_empty() {
        return Vec::new();
    }
    let tree = document::blocks(document);
    let none = HashMap::new();
    let scope = Walk {
        document,
        tree: &tree,
        defaults,
        content_width: std::cell::Cell::new(parts.first.sheet.content_width),
        parts: None,
        cached: &none,
        previous: &none,
        roots,
        refs,
        toc_pages,
        notes,
        keep: None,
        consumed: std::cell::Cell::new(Px::<Doc>::ZERO),
        place: Place::Flow,
        beside: std::cell::Cell::new(None),
        notes_place: NotesPlace::Foot,
    };
    let widths = parts.widths(&tree);
    ids.iter()
        .filter_map(|(id, room)| {
            scope.content_width.set(widths.of(id));
            let block_type = document::block_type_of(&tree, id)?;
            if block_type == BlockType::Table {
                return None;
            }
            Some((
                *id,
                measure_one(measurer, &scope, id, block_type, *room).run?,
            ))
        })
        .collect()
}

/// Which runs a walk keeps as it measures (`PROSE-139`).
///
/// A full recomputation shapes every block to measure it. Holding each run
/// until placement ends would hold the runs of the whole document at once.
/// So the walk drops a run at once when its block cannot reach the pages
/// held. The pages held are decided after placement (`PROSE-136`), and a run
/// dropped here that a page held needs is shaped again then (`PROSE-137`).
pub(crate) struct Keep<'a> {
    /// The pages whose blocks keep their run, the margin included.
    pub pages: Span<Page>,
    /// The content past which a block starts after the last page held.
    ///
    /// A page holds no more content than its body, and a block taller than
    /// a body takes at least one page. So a block preceded by more than two
    /// bodies past that page starts beyond it.
    pub past: Px<Doc>,
    /// The height of the body of a page, the tallest of the parts.
    pub body_height: Px<Doc>,
    /// Every block of the layout before, by its place in the flow.
    pub order: &'a HashMap<TreeID, Pos<crate::logic::layout::run::Flow>>,
    /// The blocks of the layout before. A block it placed far from the pages
    /// held most likely lands far from them again.
    pub before: &'a [BlockLayout],
}

impl Keep<'_> {
    /// Whether the run of `id` is kept, with `consumed` the content measured
    /// before it.
    fn keeps(&self, id: &TreeID, consumed: Px<Doc>) -> bool {
        if consumed > self.past {
            return false;
        }
        let placed = self
            .order
            .get(id)
            .and_then(|index| self.before.get(index.to_usize()));
        match (placed, self.pages.last()) {
            (Some(placed), Some(last)) => {
                placed.last_page() >= self.pages.start && placed.page_start <= last
            }
            _ => true,
        }
    }
}

/// What the walk carries from one block to the next.
pub(super) struct Walk<'a> {
    pub(super) document: &'a LoroDoc,
    pub(super) tree: &'a LoroTree,
    pub(super) defaults: &'a document::DocDefaults,
    /// The width of the text of the part the walk is in.
    pub(super) content_width: std::cell::Cell<Px<Doc>>,
    /// The parts the section breaks of this walk open. `None` for a walk that
    /// stays in one.
    pub(super) parts: Option<&'a Parts>,
    pub(super) cached: &'a HashMap<TreeID, &'a MeasuredBlock>,
    pub(super) previous: &'a HashMap<TreeID, &'a MeasuredBlock>,
    pub(super) toc_pages: &'a HashMap<TreeID, Rank<Page>>,
    pub(super) roots: &'a Roots,
    /// What each cross reference is drawn as (`PROSE-UI-686`).
    pub(super) refs: &'a RefTexts,
    pub(super) notes: &'a NotePlan,
    pub(super) keep: Option<&'a Keep<'a>>,
    /// The content measured so far, each block counted at most one body:
    /// a floor on the pages the blocks before take.
    pub(super) consumed: std::cell::Cell<Px<Doc>>,
    /// Where the blocks of this walk sit.
    pub(super) place: Place,
    /// The room the last picture leaves to the text after it
    /// (`PROSE-FEAT-537`).
    pub(super) beside: std::cell::Cell<Option<beside::Running>>,
    /// Where the notes of a text are drawn.
    pub(super) notes_place: NotesPlace,
}

impl Walk<'_> {
    /// The room a picture before leaves to the next block of the flow.
    fn room_for(&self, block: &Live, block_type: BlockType) -> Option<BesideRoom> {
        let open = self.beside.get()?;
        let style =
            EffectiveStyle::resolve(self.defaults, self.tree, block, ambre_core::Weight::Regular);
        open.room_for(block_type, &style, self.content_width.get())
    }
}

/// The room over a code block, which holds the name of its language
/// (`PROSE-UI-678`). It is there with no language too, so a name that appears
/// moves no text.
pub const NAME_ROOM: Px<Doc> = Px::<Doc>::new(22.0);

/// The room the frame of a code block keeps on each side of its text
/// (`PROSE-UI-681`).
pub const CODE_SIDE: Px<Doc> = Px::<Doc>::new(12.0);

/// The room the frame of a code block keeps under its last line.
pub const CODE_FOOT: Px<Doc> = Px::<Doc>::new(10.0);

/// The least gap between the frame of a code block and what stands beside it.
/// The margins of two blocks collapse, so the room over a code block counts
/// the foot of a frame that may end above it.
const CODE_GAP: Px<Doc> = Px::<Doc>::new(6.0);

/// The stop of the page numbers of a table of contents (`PROSE-UI-680`). They
/// end at `edge`, the right edge of the text, and dots lead to them. It
/// stands half a pixel short, so a rounding never wraps a number.
fn page_stop(edge: Px<Doc>) -> crate::message::TabStop {
    crate::message::TabStop {
        position: (edge - Px::<Doc>::new(0.5)).to_pt(),
        alignment: crate::message::TabAlignment::Right,
        leader: crate::message::TabLeader::Dotted,
    }
}

/// Where a walk measures its blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    /// The flow of the document.
    Flow,
    /// A cell of a table. A table there breaks the nesting rules, so it
    /// measures as nothing. A peer may still write one, and measuring it
    /// would recurse once per table nested in it (`PROSE-140`).
    Cell,
}

/// Measure one block and then its children, in that order: the depth-first
/// pre-order of the tree, which is the document flow.
///
/// A table is the one subtree the walk does not descend into. Its rows are
/// the boundaries it breaks at (`PROSE-071`), so it is measured whole and
/// placed as one block.
///
/// A peer writes the tree, and nothing bounds its depth. So the walk keeps
/// the blocks still to measure on a stack of its own, never on the call
/// stack (`PROSE-140`).
///
/// Each block is a [`Live`] block, so a read of it is one lookup. The walk
/// costs as many reads as the tree holds blocks (audit `W455`).
pub(super) fn walk(
    measurer: &mut Measurer,
    scope: &Walk<'_>,
    start: Live,
    out: &mut Vec<MeasuredBlock>,
) {
    // A break in a cell or a list opens no part (`PROSE-181`).
    let shows_nothing = |id: &TreeID, block_type: BlockType| {
        block_type == BlockType::SectionBreak && !document::section::opens_part(scope.tree, id)
    };
    let mut pending = vec![start];
    while let Some(block) = pending.pop() {
        let id = block.id();
        // A block measured before keeps its type, so only an edited one is
        // looked up in the tree.
        // A block that went to a part of another width breaks its lines again.
        let width = scope.content_width.get();
        let held = scope.cached.get(&id).filter(|block| block.column == width);
        let room = held.and_then(|held| scope.room_for(&block, held.block_type));
        let block_type = match held {
            Some(block) if shows_nothing(&id, block.block_type) => continue,
            // The lines of a text move when a picture before it does.
            Some(block) if block.opens_beside() || block.beside == room => {
                out.push((*block).clone());
                block.block_type
            }
            _ => {
                let Some(block_type) = document::block_type_of(scope.tree, &block) else {
                    continue;
                };
                if shows_nothing(&id, block_type) {
                    continue;
                }
                let room = scope.room_for(&block, block_type);
                let mut measured = measure_one(measurer, scope, &block, block_type, room);
                if let Some(keep) = scope.keep {
                    let consumed = scope.consumed.get();
                    if !keep.keeps(&id, consumed) {
                        measured.run = None;
                    }
                    scope
                        .consumed
                        .set(consumed + measured.height.min(keep.body_height));
                }
                out.push(measured);
                block_type
            }
        };
        if block_type == BlockType::SectionBreak
            && let Some(part) = scope.parts.and_then(|parts| parts.opened_by(&id))
        {
            scope.content_width.set(part.sheet.content_width);
        }
        if let Some(last) = out.last() {
            let open = beside::Running::after(scope.beside.get(), last, scope.notes_place);
            scope.beside.set(open);
        }
        if block_type == BlockType::Table {
            continue;
        }
        // Reversed, so the first child is the next block measured.
        pending.extend(
            document::live_children(scope.tree, Some(block))
                .into_iter()
                .rev(),
        );
    }
}

/// What one block costs, measured against what its type is. `room` is what a
/// picture before it leaves to its lines.
fn measure_one(
    measurer: &mut Measurer,
    scope: &Walk<'_>,
    block: &impl document::BlockRef,
    block_type: BlockType,
    room: Option<BesideRoom>,
) -> MeasuredBlock {
    let id = &document::block_id(block);
    let (document, tree, defaults) = (scope.document, scope.tree, scope.defaults);
    let content_width = scope.content_width.get();
    let weight = if block_type == BlockType::Heading {
        HEADING_WEIGHT
    } else {
        ambre_core::Weight::Regular
    };
    let mut style = EffectiveStyle::resolve(defaults, tree, block, weight);
    let framed = block_type == BlockType::CodeBlock && scope.place == Place::Flow;
    if framed {
        style.indent_left += CODE_SIDE;
        style.indent_right += CODE_SIDE;
    }
    style.beside = room;
    let mut room = room;
    let text_width = style.text_width(content_width);
    if block_type == BlockType::Toc {
        style.tab_stops = vec![page_stop(style.indent_left + text_width)];
    }
    let mut notes = Vec::new();
    let mut run = None;
    let mut table = None;
    let mut picture = None;
    let (height, metrics) = match block_type {
        // A signal, not a sized block.
        BlockType::PageBreak | BlockType::SectionBreak => (Px::<Doc>::ZERO, None),
        BlockType::HRule => (RULE_HEIGHT, None),
        BlockType::Image => {
            let (shape, opened) =
                picture_shape(measurer, (tree, id), &style, content_width, scope.place);
            room = opened;
            let height = shape.height + height_of(shape.caption.as_ref());
            picture = Some(Arc::new(shape));
            (height, None)
        }
        BlockType::Table if scope.place == Place::Cell => (Px::<Doc>::ZERO, None),
        BlockType::Table => {
            let (rows, shape) = table_metrics(measurer, scope, id, content_width);
            // A call sits on the first line of its row, counted among the
            // cuts the table may take inside a row (`PROSE-FEAT-369`).
            notes = table_calls(scope, id);
            for note in &mut notes {
                let row = Pos::<ambre_bus::app::grid::Row>::from_usize(note.line.to_usize());
                if let Some(top) = shape.row_top(row) {
                    let line = shape
                        .break_tops
                        .iter()
                        .position(|cut| (cut.get() - top.get()).abs() < 0.01)
                        .unwrap_or(note.line.to_usize());
                    note.line = Pos::<crate::logic::layout::measure::BlockLine>::from_usize(line);
                }
            }
            table = Some(Arc::new(shape));
            (rows.text_height, Some(rows))
        }
        // One line per entry, measured on the pages the layout before gave
        // the headings. A table of contents that lists nothing measures as
        // nothing.
        BlockType::Toc => {
            let text = crate::logic::document::toc::build(document, tree, id, scope.toc_pages)
                .map(|toc| crate::logic::document::toc::lines(&toc))
                .unwrap_or_default();
            if text.is_empty() {
                (Px::<Doc>::ZERO, None)
            } else {
                let (metrics, shaped) = measurer.measure_run(&text, &style, text_width);
                run = Some(shaped);
                (metrics.text_height, Some(metrics))
            }
        }
        _ => {
            let (text, mut marks) = crate::logic::layout::measure::marked_text(
                &document::get_block_text(document, id),
                &defaults.styles,
                document::sheet::style_of_block(tree, id).as_ref(),
                &|value| Some(scope.refs.shown(document, scope.roots, *id, value)),
            );
            super::calls::number(&mut marks, &text, scope.notes.numbers_of(id));
            let calls = scope.notes.calls_of(id);
            let offsets: Vec<Pos<DocChar>> = calls.iter().map(|(offset, _)| *offset).collect();
            let previous = scope
                .previous
                .get(id)
                .filter(|block| block.column == content_width)
                .and_then(|block| block.run.as_ref());
            let (metrics, lines, shaped) = measurer.measure_with_lines(
                (&text, &marks),
                &style,
                text_width,
                &offsets,
                previous,
            );
            run = Some(shaped);
            notes = calls
                .iter()
                .zip(lines)
                .filter_map(|((at, note), line)| scope.notes.call(note, (*id, *at), line))
                .collect();
            (metrics.text_height, Some(metrics))
        }
    };
    // A line spaced over one adds its room under the text, which the end of
    // the body may take (`PROSE-165`).
    let overhang = match (style.line_height, metrics.as_ref()) {
        (parley::LineHeight::FontSizeRelative(multiple), Some(metrics)) if multiple > 1.0 => {
            let first = match metrics.line_tops.as_slice() {
                [top, next, ..] => *next - *top,
                _ => Px::<Doc>::ZERO,
            };
            first * ((multiple - 1.0) / multiple)
        }
        _ => Px::<Doc>::ZERO,
    };
    let code = framed.then(|| crate::message::CodeName::of(document::code_lang_of(tree, block)));
    let (space_before, space_after) = if framed {
        (
            NAME_ROOM + style.space_before.max(CODE_FOOT + CODE_GAP),
            CODE_FOOT + style.space_after.max(CODE_GAP),
        )
    } else {
        (style.space_before, style.space_after)
    };
    MeasuredBlock {
        block_id: *id,
        block_type,
        height,
        space_before,
        space_after,
        keep_together: style.keep_together,
        keep_with_next: style.keep_with_next,
        // A table's breaks are its rows, which Word guards against no lone
        // one (`PROSE-168`).
        lone_lines: if block_type == BlockType::Table {
            LoneLines::Allowed
        } else {
            style.lone_lines
        },
        same_style_gap: style.same_style_gap,
        // The box of a code block stands in the space around it, so no
        // neighbour closes it.
        same_style: if framed {
            super::gap::SameStyle::default()
        } else {
            style.same_style
        },
        overhang,
        metrics,
        notes,
        text_len: run.as_ref().map(|run| run.data().len()),
        run,
        table,
        picture,
        code,
        list: super::markers::ListMark::of(tree, &defaults.styles, id).map(|mark| {
            super::markers::ListMark {
                // The marker follows the first line of its item.
                at: style.marker_at + room.map_or(Px::ZERO, |room| room.inset(Px::ZERO)),
                ..mark
            }
        }),
        beside: room,
        column: content_width,
        next_body: scope
            .parts
            .and_then(|parts| Some(parts.opened_by(id)?.body_height())),
    }
}

/// The tests of the pass module.
#[cfg(test)]
#[path = "pass_tests.rs"]
mod tests;
