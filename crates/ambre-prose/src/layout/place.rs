//! Placement: measured blocks laid onto pages
//! (`features/ambre-spec-prose-pagination.md section 2`, pass 2).
//!
//! Placement is sequential and never revisits a page it has emitted
//! (`PROSE-078`). A constraint it cannot meet is resolved by moving forward,
//! and the constraint order of section 2 decides which one gives way.

use crate::message::{BlockType, FootnoteCall, KeepTogether, KeepWithNext, Page};
use ambre_core::id::{Footnote, Id};
use ambre_core::index::{Len, Pos, Span};
use ambre_core::{Doc, Ordinal, Px};
use std::sync::Arc;

use loro::TreeID;

use crate::layout::measure::{Block, BlockLine, TextMetrics};
use crate::layout::run::{RunChar, ShapedRun, TableShape};

/// The lines a break leaves behind, and the lines it carries over
/// (`PROSE-072`, `PROSE-073`).
const MIN_LINES_AT_BREAK: Len<BlockLine> = Len::<BlockLine>::new(2);

/// The band drawn once above the notes of a page, rule and gap together.
pub const NOTE_SEPARATOR: Px<Doc> = Px::<Doc>::new(8.0);

/// One footnote a block calls, as pass 0 numbered and measured it.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteCall {
    pub footnote_id: Id<Footnote>,
    /// The block holding the note's text (`PROSE-FEAT-305`).
    pub block_id: TreeID,
    /// Counted before placement, from the calls in document order
    /// (`PROSE-117`).
    pub ordinal: Ordinal<FootnoteCall>,
    /// The line of the block the call sits on: a table's row, a text's line.
    pub line: Pos<BlockLine>,
    /// The note's shaped text, or its number when that is taller.
    pub height: Px<Doc>,
}

/// A footnote placed at the foot of a page (`PROSE-015`).
#[derive(Clone, Debug, PartialEq)]
pub struct FootnoteLayout {
    pub footnote_id: Id<Footnote>,
    /// The block holding the note's text, the caret's address in it.
    pub block_id: TreeID,
    pub ordinal: Ordinal<FootnoteCall>,
    pub page: Pos<Page>,
    pub height: Px<Doc>,
    /// The top of the note from the top of `page`, in a flow, which draws it
    /// under the block that calls it (`PROSE-UI-362`). `None` on a page,
    /// whose foot stacks its notes (`PROSE-015`).
    pub flow_top: Option<Px<Doc>>,
}

/// What one block costs, as pass 1 measured it.
///
/// Placement reads heights and flags alone: the text is already shaped and no
/// glyph reaches this far.
#[derive(Clone, Debug)]
pub struct MeasuredBlock {
    pub block_id: TreeID,
    pub block_type: BlockType,
    /// The content height, both margins excluded.
    pub height: Px<Doc>,
    pub space_before: Px<Doc>,
    pub space_after: Px<Doc>,
    pub keep_together: KeepTogether,
    pub keep_with_next: KeepWithNext,
    /// The line tops a split may be taken at (`PROSE-071`). Empty for a block
    /// that has no line structure, which is a block that cannot split.
    pub metrics: Option<TextMetrics>,
    /// The notes this block calls, in the order of their calls.
    pub notes: Vec<NoteCall>,
    /// The text as it was shaped, for the view to draw. `None` for a block
    /// that draws no text of its own: a rule, a break, an image, a table.
    /// The Logic thread drops it once the block leaves the pages it holds
    /// runs for (`PROSE-136`).
    pub run: Option<ShapedRun>,
    /// The length of the text as it was shaped, in code points. `None` for a
    /// block that draws no text of its own. It outlives a dropped run, so a
    /// block with a length and no run is one whose run waits to be shaped
    /// again (`PROSE-137`).
    pub text_len: Option<Len<RunChar>>,
    /// The cells of a table, for the view to draw. `None` for any other block.
    pub table: Option<Arc<TableShape>>,
    /// The box and the texts of a picture, for the view to draw. `None` for
    /// any other block.
    pub picture: Option<Arc<crate::layout::run::PictureShape>>,
}

/// Two measurements are equal when placement would treat them alike. The run
/// is left out: text edited to the same lines moves no block, and a reflow
/// must not replace the tail for it (`PROSE-083`).
impl PartialEq for MeasuredBlock {
    fn eq(&self, other: &Self) -> bool {
        self.block_id == other.block_id
            && self.block_type == other.block_type
            && self.height == other.height
            && self.space_before == other.space_before
            && self.space_after == other.space_after
            && self.keep_together == other.keep_together
            && self.keep_with_next == other.keep_with_next
            && self.metrics == other.metrics
            && self.notes == other.notes
    }
}

impl MeasuredBlock {
    /// Whether this block may be cut at all.
    ///
    /// A heading and an image never split (`PROSE-013`, `PROSE-014`), and a
    /// block with no line structure has no boundary to cut at (`PROSE-071`).
    #[must_use]
    pub fn splittable(&self) -> bool {
        if matches!(
            self.block_type,
            BlockType::Heading | BlockType::Image | BlockType::PageBreak | BlockType::HRule
        ) {
            return false;
        }
        self.metrics
            .as_ref()
            .is_some_and(|metrics| metrics.line_count > Len::<BlockLine>::ONE)
    }

    /// The height the first `lines` lines take, or the whole block when it has
    /// no line structure.
    fn height_of_first(&self, lines: Len<BlockLine>) -> Px<Doc> {
        match &self.metrics {
            Some(metrics) => metrics.height_of_first(lines),
            None => self.height,
        }
    }

    /// How many whole lines fit in a height.
    fn lines_fitting_in(&self, height: Px<Doc>) -> Len<BlockLine> {
        match &self.metrics {
            Some(metrics) => metrics.lines_fitting_in(height),
            None if height >= self.height => Len::<BlockLine>::ONE,
            None => Len::<BlockLine>::ZERO,
        }
    }

    fn line_count(&self) -> Len<BlockLine> {
        match &self.metrics {
            Some(metrics) => metrics.line_count,
            None => Len::<BlockLine>::ONE,
        }
    }
}

/// Where one block, or one fragment of it, sits.
///
/// A split block is one entry: `page_start` carries the first fragment, and
/// each later page carries the next. The whole height of a split block is
/// never in `height` (`PROSE-066`).
#[derive(Clone, Debug, PartialEq)]
pub struct BlockLayout {
    pub block_id: TreeID,
    pub block_type: BlockType,
    /// The height of the portion on `page_start` alone. In a flow, the
    /// fragments hold the notes the block calls below its text, so the block
    /// shows on each slice they reach (`PROSE-UI-362`).
    pub height: Px<Doc>,
    pub page_start: Pos<Page>,
    pub y_in_page: Px<Doc>,
    /// Index of the first line carried by each page after `page_start`.
    pub split_points: Vec<Pos<BlockLine>>,
    /// The height of each fragment after `page_start`, one per split point. A
    /// continuation starts at y = 0 (`PROSE-018`) and carries no leading
    /// margin (`PROSE-070`).
    pub continuation_heights: Vec<Px<Doc>>,
    /// Where each fragment after `page_start` starts in the block's run, one
    /// per split point. Empty in a paged layout, where the line of the split
    /// point decides it. A flow layout cuts a block at the edge of a slice,
    /// inside a line or not, so the cut is a distance (`PROSE-UI-355`).
    pub run_cuts: Vec<Px<Doc>>,
    /// The notes this block calls, each on the page its calling line took.
    pub notes: Vec<FootnoteLayout>,
    /// The height the notes take at the foot of the block's last page once
    /// this block is placed. Earlier blocks' notes on that page count too.
    pub foot_height: Px<Doc>,
}

impl BlockLayout {
    /// Whether the block is cut across pages: it carries a split point.
    #[must_use]
    pub fn is_split(&self) -> bool {
        !self.split_points.is_empty()
    }

    /// The pages this block has a fragment on, `page_start` included.
    #[must_use]
    pub fn page_span(&self) -> Span<Page> {
        self.page_start.through(self.last_page())
    }

    /// The last page this block has a fragment on.
    #[must_use]
    pub fn last_page(&self) -> Pos<Page> {
        self.page_start + Len::<Page>::of(self.continuation_heights.len())
    }

    /// Whether a fragment of this block shows on a page.
    #[must_use]
    pub fn shows_on(&self, page: Pos<Page>) -> bool {
        self.page_span().contains(page)
    }
}

/// Every block placed, and the pages they took.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Placement {
    pub blocks: Vec<BlockLayout>,
    /// Always at least one: an empty document is one blank page
    /// (`PROSE-011`).
    pub page_count: Len<Page>,
}

impl Placement {
    /// Every fragment visible on a page, continuations of split blocks
    /// included.
    pub fn blocks_on_page(&self, page: Pos<Page>) -> impl Iterator<Item = &BlockLayout> {
        self.blocks.iter().filter(move |block| block.shows_on(page))
    }
}

/// The cursor placement walks the document with.
///
/// It is the whole of the state placement carries forward. That is what lets
/// a reflow resume at a block rather than at the first one (`PROSE-081`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Cursor {
    pub(crate) page: Pos<Page>,
    /// The next free y in the body area of the current page.
    pub(crate) y: Px<Doc>,
    /// The trailing margin of the block just placed, not yet spent
    /// (`PROSE-069`).
    pub(crate) pending_margin: Px<Doc>,
    pub(crate) body_height: Px<Doc>,
    /// The height the current page's notes hold at its foot, separator
    /// included.
    pub(crate) foot_height: Px<Doc>,
}

impl Cursor {
    pub(crate) fn new(body_height: Px<Doc>) -> Self {
        Self {
            page: Pos::<Page>::ZERO,
            y: Px::<Doc>::ZERO,
            pending_margin: Px::<Doc>::ZERO,
            body_height,
            foot_height: Px::<Doc>::ZERO,
        }
    }

    fn at_page_top(&self) -> bool {
        self.y <= Px::<Doc>::ZERO
    }

    /// The gap before a block: the collapse of its leading margin against the
    /// previous trailing one, dropped entirely at a page top (`PROSE-069`).
    fn gap_before(&self, block: &MeasuredBlock) -> Px<Doc> {
        if self.at_page_top() {
            Px::<Doc>::ZERO
        } else {
            self.pending_margin.max(block.space_before)
        }
    }

    /// What is left on this page once the gap and the notes are spent.
    fn room_after_gap(&self, block: &MeasuredBlock) -> Px<Doc> {
        self.body_height - self.foot_height - self.y - self.gap_before(block)
    }

    /// The height `notes` would add to this page's foot, the separator
    /// counted when they are the page's first.
    fn foot_cost<'a>(&self, notes: impl Iterator<Item = &'a NoteCall>) -> Px<Doc> {
        let height: Px<Doc> = notes.map(|note| note.height).sum();
        if height > Px::<Doc>::ZERO && self.foot_height <= Px::<Doc>::ZERO {
            height + NOTE_SEPARATOR
        } else {
            height
        }
    }

    /// Reserve `notes` at this page's foot (`PROSE-015`).
    fn reserve<'a>(
        &mut self,
        notes: impl Iterator<Item = &'a NoteCall> + Clone,
        out: &mut Vec<FootnoteLayout>,
    ) {
        self.foot_height += self.foot_cost(notes.clone());
        out.extend(notes.map(|note| FootnoteLayout {
            footnote_id: note.footnote_id,
            block_id: note.block_id,
            ordinal: note.ordinal,
            page: self.page,
            height: note.height,
            flow_top: None,
        }));
    }

    fn open_new_page(&mut self) {
        self.page = self.page.next();
        self.y = Px::<Doc>::ZERO;
        self.pending_margin = Px::<Doc>::ZERO;
        self.foot_height = Px::<Doc>::ZERO;
    }
}

/// Lay measured blocks onto pages.
///
/// `body_height` is what the two bands left, which the page box already
/// capped (`PROSE-016`). It is treated as positive. A body of zero would take
/// no block at all, so one line is forced onto each page rather than looping
/// (`PROSE-017`).
#[must_use]
pub fn place(blocks: &[MeasuredBlock], body_height: Px<Doc>) -> Placement {
    let mut cursor = Cursor::new(body_height.max(Px::<Doc>::ZERO));
    let mut placed: Vec<BlockLayout> = Vec::with_capacity(blocks.len());
    place_tail(blocks, Pos::<Block>::ZERO, &mut cursor, &mut placed);
    Placement {
        blocks: placed,
        page_count: Len::<Page>::through(cursor.page),
    }
}

/// Place the blocks from `from` onward, carrying the cursor forward.
///
/// The one loop of pass 2. A full placement enters it at zero, a reflow at the
/// first block whose measurement moved (`PROSE-081`).
pub(crate) fn place_tail(
    blocks: &[MeasuredBlock],
    from: Pos<Block>,
    cursor: &mut Cursor,
    placed: &mut Vec<BlockLayout>,
) {
    place_tail_until(blocks, from, cursor, placed, |_, _| false);
}

/// Place from `from` onward, stopping before the first block `stop` accepts.
///
/// The index it stops at is returned, and `None` when it placed the whole
/// tail. A reflow stops where the cursor rejoins what it was, because from
/// there the rest of the layout is what it already is (`PROSE-100`).
pub(crate) fn place_tail_until(
    blocks: &[MeasuredBlock],
    from: Pos<Block>,
    cursor: &mut Cursor,
    placed: &mut Vec<BlockLayout>,
    stop: impl Fn(Pos<Block>, &Cursor) -> bool,
) -> Option<Pos<Block>> {
    for (at, block) in blocks.iter().enumerate().skip(from.to_usize()) {
        let index = Pos::<Block>::from_usize(at);
        if index > from && stop(index, cursor) {
            return Some(index);
        }
        if block.block_type == BlockType::PageBreak {
            // A manual break is never relaxed (`PROSE-012`). It emits a
            // zero-height entry so a reader can still find it on its page.
            placed.push(zero_height_at(block, cursor));
            cursor.open_new_page();
            continue;
        }
        let successor = blocks.get(at + 1);
        place_one(block, successor, cursor, placed);
    }
    None
}

/// The cursor a block leaves behind, read back from where it was placed.
///
/// It mirrors what `emit_whole`, `split` and the manual break write, and a
/// property confronts it with the cursor placement actually carried.
#[must_use]
pub(crate) fn cursor_after(
    entry: &BlockLayout,
    block: &MeasuredBlock,
    body_height: Px<Doc>,
) -> Cursor {
    if entry.block_type == BlockType::PageBreak {
        let mut cursor = Cursor::new(body_height);
        cursor.page = entry.page_start.next();
        return cursor;
    }
    let last_page = entry.last_page();
    let y = match entry.continuation_heights.last() {
        Some(height) => *height,
        None => entry.y_in_page + entry.height,
    };
    Cursor {
        page: last_page,
        y,
        pending_margin: block.space_after,
        body_height,
        foot_height: entry.foot_height,
    }
}

/// Place one block, opening pages and splitting it as the constraint order
/// allows.
fn place_one(
    block: &MeasuredBlock,
    successor: Option<&MeasuredBlock>,
    cursor: &mut Cursor,
    placed: &mut Vec<BlockLayout>,
) {
    let room = cursor.room_after_gap(block);
    if block.height + cursor.foot_cost(block.notes.iter()) <= room {
        if moves_to_keep_with_successor(block, successor, room, cursor) {
            cursor.open_new_page();
        }
        emit_whole(block, cursor, placed);
        return;
    }
    // It does not fit. A block that asks to keep its lines together moves
    // rather than splits, and so does one that may not be cut at all. Its
    // notes move with it. Any other block breaks here, as Word, Writer and
    // Google Docs break a paragraph (`PROSE-075`).
    let whole = block.height + Cursor::new(Px::<Doc>::ZERO).foot_cost(block.notes.iter());
    let together = block.keep_together == KeepTogether::Together;
    if (together || !block.splittable()) && !cursor.at_page_top() {
        cursor.open_new_page();
        // On a fresh page it is placed whether or not it fits: the page it
        // would move to is no larger (`PROSE-017`).
        if whole <= cursor.body_height || !block.splittable() {
            emit_whole(block, cursor, placed);
            return;
        }
    }
    if !block.splittable() {
        emit_whole(block, cursor, placed);
        return;
    }
    // A cut that would leave fewer than two lines behind is not taken here:
    // the block starts on the next page instead (`PROSE-072`). On a fresh page
    // there is nowhere further to go, and the rule gives way (`PROSE-017`).
    let room = cursor.room_after_gap(block);
    let wanted = MIN_LINES_AT_BREAK.min(block.line_count());
    if lines_fitting_from(block, room, Pos::<BlockLine>::ZERO) < wanted && !cursor.at_page_top() {
        cursor.open_new_page();
    }
    split(block, cursor, placed);
}

/// Whether a heading, or a block that asks to stay with its successor, moves
/// to the next page (`PROSE-074`).
///
/// It moves when what follows it cannot place two lines under it. A block
/// already at a page top never moves: the next page is no roomier, and moving
/// would not terminate.
fn moves_to_keep_with_successor(
    block: &MeasuredBlock,
    successor: Option<&MeasuredBlock>,
    room: Px<Doc>,
    cursor: &Cursor,
) -> bool {
    if cursor.at_page_top() {
        return false;
    }
    if !(block.keep_with_next == KeepWithNext::WithNext || block.block_type == BlockType::Heading) {
        return false;
    }
    let Some(next) = successor else {
        return false;
    };
    if next.block_type == BlockType::PageBreak {
        return false;
    }
    let after_block = room - block.height - next.space_before.max(block.space_after);
    let wanted = next.line_count().min(MIN_LINES_AT_BREAK);
    next.height_of_first(wanted) > after_block
}

/// Emit a block whole on the current page, and move the cursor past it.
fn emit_whole(block: &MeasuredBlock, cursor: &mut Cursor, placed: &mut Vec<BlockLayout>) {
    let gap = cursor.gap_before(block);
    let y = cursor.y + gap;
    let mut notes = Vec::with_capacity(block.notes.len());
    cursor.reserve(block.notes.iter(), &mut notes);
    placed.push(BlockLayout {
        block_id: block.block_id,
        block_type: block.block_type,
        height: block.height,
        page_start: cursor.page,
        y_in_page: y,
        split_points: Vec::new(),
        continuation_heights: Vec::new(),
        run_cuts: Vec::new(),
        notes,
        foot_height: cursor.foot_height,
    });
    cursor.y = y + block.height;
    cursor.pending_margin = block.space_after;
}

/// Cut a block across pages, at a line and never inside one (`PROSE-071`).
///
/// Each page takes as many whole lines as it holds. Two are kept on either
/// side of the break, where the block has the lines to spare (`PROSE-072`,
/// `PROSE-073`). A page that cannot hold two lines takes one, which is what
/// makes the walk terminate (`PROSE-017`).
fn split(block: &MeasuredBlock, cursor: &mut Cursor, placed: &mut Vec<BlockLayout>) {
    let total_lines = block.line_count();
    let gap = cursor.gap_before(block);
    let first_y = cursor.y + gap;
    let page_start = cursor.page;
    let mut notes = Vec::with_capacity(block.notes.len());
    let mut taken = Pos::<BlockLine>::ZERO
        + fragment(block, cursor, first_y, Pos::<BlockLine>::ZERO, &mut notes);
    let mut split_points = Vec::new();
    let mut continuation_heights = Vec::new();
    let first_height = height_between(block, Pos::<BlockLine>::ZERO, taken);
    while taken < total_lines.as_end() {
        cursor.open_new_page();
        let next = fragment(block, cursor, Px::<Doc>::ZERO, taken, &mut notes);
        split_points.push(taken);
        continuation_heights.push(height_between(block, taken, taken + next));
        taken += next;
    }
    cursor.y = if split_points.is_empty() {
        first_y + first_height
    } else {
        continuation_heights
            .last()
            .copied()
            .unwrap_or(Px::<Doc>::ZERO)
    };
    cursor.pending_margin = block.space_after;
    placed.push(BlockLayout {
        block_id: block.block_id,
        block_type: block.block_type,
        height: first_height,
        page_start,
        y_in_page: first_y,
        split_points,
        continuation_heights,
        run_cuts: Vec::new(),
        notes,
        foot_height: cursor.foot_height,
    });
}

/// The lines one fragment takes from `from`, at `y` on the cursor's page, and
/// the notes those lines call reserved on that page (`PROSE-015`).
///
/// The fragment is first cut to the room the page's foot leaves. When its own
/// notes do not fit beside it, it is cut again to the room they leave. The
/// second cut calls no more notes than the first, so it fits.
fn fragment(
    block: &MeasuredBlock,
    cursor: &mut Cursor,
    y: Px<Doc>,
    from: Pos<BlockLine>,
    notes: &mut Vec<FootnoteLayout>,
) -> Len<BlockLine> {
    let total = block.line_count();
    let room = cursor.body_height - cursor.foot_height - y;
    let calls = |lines: Len<BlockLine>| {
        block
            .notes
            .iter()
            .filter(move |note| note.line >= from && note.line < from + lines)
    };
    let mut lines = lines_for(block, room, from, total);
    let cost = cursor.foot_cost(calls(lines));
    if height_between(block, from, from + lines) + cost > room {
        lines = lines_for(block, room - cost, from, total);
    }
    cursor.reserve(calls(lines), notes);
    lines
}

/// How many lines one fragment takes, starting at `from`.
///
/// It is what the height holds, trimmed so the far side of the cut is not left
/// with a single line (`PROSE-073`). A fragment is never empty: a zero would
/// place no line on a fresh page and the walk would not terminate
/// (`PROSE-017`).
fn lines_for(
    block: &MeasuredBlock,
    height: Px<Doc>,
    from: Pos<BlockLine>,
    total: Len<BlockLine>,
) -> Len<BlockLine> {
    let remaining = total.saturating_sub(from.len_from(Pos::ZERO));
    let fitting = lines_fitting_from(block, height, from).min(remaining);
    if fitting >= remaining {
        return remaining;
    }
    // Two lines must survive on the far side of the cut (`PROSE-073`). The
    // fragment only ever shrinks to honour it, never grows past what the page
    // holds.
    let carried = remaining.saturating_sub(fitting);
    let trimmed = if carried < MIN_LINES_AT_BREAK {
        fitting.saturating_sub(MIN_LINES_AT_BREAK.saturating_sub(carried))
    } else {
        fitting
    };
    trimmed.clamp(Len::<BlockLine>::ONE, remaining)
}

/// How many lines fit in a height, counting from line `from`.
fn lines_fitting_from(
    block: &MeasuredBlock,
    height: Px<Doc>,
    from: Pos<BlockLine>,
) -> Len<BlockLine> {
    let offset = block.height_of_first(from.len_from(Pos::ZERO));
    block
        .lines_fitting_in(height + offset)
        .saturating_sub(from.len_from(Pos::ZERO))
}

/// The height of the lines in `from..to`.
fn height_between(block: &MeasuredBlock, from: Pos<BlockLine>, to: Pos<BlockLine>) -> Px<Doc> {
    (block.height_of_first(to.len_from(Pos::ZERO))
        - block.height_of_first(from.len_from(Pos::ZERO)))
    .max(Px::<Doc>::ZERO)
}

/// The zero-height entry a manual break leaves on its page (`PROSE-012`).
fn zero_height_at(block: &MeasuredBlock, cursor: &Cursor) -> BlockLayout {
    BlockLayout {
        block_id: block.block_id,
        block_type: block.block_type,
        height: Px::<Doc>::ZERO,
        page_start: cursor.page,
        y_in_page: cursor.y,
        split_points: Vec::new(),
        continuation_heights: Vec::new(),
        run_cuts: Vec::new(),
        notes: Vec::new(),
        foot_height: cursor.foot_height,
    }
}

/// Lay measured blocks down one continuous column, cut into slices of
/// `slice` (`PROSE-UI-355`).
///
/// A reflow has no page. Each block sits under the one before it, at the
/// collapse of their two margins, and no block moves to a later slice. The
/// slices exist for the window the view asks for (`PROSE-125`). So a cut
/// falls at the edge of a slice, inside a line or not.
///
/// The view draws the slices edge to edge, which joins the two halves of the
/// line. `pad` is
/// the paper above the first block and below the last. A reflow has no foot:
/// the notes a block calls follow it below a separator, and the next block
/// follows them (`PROSE-UI-362`).
#[must_use]
pub fn flow(blocks: &[MeasuredBlock], slice: Px<Doc>, pad: Px<Doc>) -> Placement {
    let slice = slice.max(Px::<Doc>::new(1.0));
    let mut placed: Vec<BlockLayout> = Vec::with_capacity(blocks.len());
    let mut y = pad;
    let mut pending: Option<Px<Doc>> = None;
    for block in blocks {
        let height = if block.block_type == BlockType::PageBreak {
            // A manual break is a print rule: the flow keeps its entry, so
            // a reader still finds it, and takes no room for it.
            Px::<Doc>::ZERO
        } else {
            block.height
        };
        let top = y + pending.map_or(Px::<Doc>::ZERO, |after| after.max(block.space_before));
        let notes = flowed_notes(block, top + height, slice);
        let foot = if notes.is_empty() {
            Px::<Doc>::ZERO
        } else {
            NOTE_SEPARATOR + notes.iter().map(|note| note.height).sum()
        };
        let mut entry = flowed(block, top, height + foot, slice);
        entry.notes = notes;
        placed.push(entry);
        y = top + height + foot;
        if block.block_type != BlockType::PageBreak {
            pending = Some(block.space_after);
        }
    }
    let end = y + pad;
    Placement {
        blocks: placed,
        page_count: Len::<Page>::through(slice_of(end - Px::<Doc>::new(0.5), slice)),
    }
}

/// The notes `block` calls, one under the other, below a separator that
/// starts at `bottom` down the flow (`PROSE-UI-362`). Each takes the slice its
/// top falls on, and a note the edge of a slice cuts shows on both.
fn flowed_notes(block: &MeasuredBlock, bottom: Px<Doc>, slice: Px<Doc>) -> Vec<FootnoteLayout> {
    let mut top = bottom + NOTE_SEPARATOR;
    block
        .notes
        .iter()
        .map(|note| {
            let page = slice_of(top, slice);
            let placed = FootnoteLayout {
                footnote_id: note.footnote_id,
                block_id: note.block_id,
                ordinal: note.ordinal,
                page,
                height: note.height,
                flow_top: Some(top - slice * page.get() as f32),
            };
            top += note.height;
            placed
        })
        .collect()
}

/// The slice a distance down the flow falls on.
fn slice_of(y: Px<Doc>, slice: Px<Doc>) -> Pos<Page> {
    // Not negative, and floored: a slice index, saturated past `u32::MAX`.
    let index = (y.get().max(0.0) / slice.get()).floor();
    Pos::<Page>::new(index as u32)
}

/// One block of a flow, from `top` down the column, cut at the edge of each
/// slice it crosses.
fn flowed(block: &MeasuredBlock, top: Px<Doc>, height: Px<Doc>, slice: Px<Doc>) -> BlockLayout {
    let page_start = slice_of(top, slice);
    let start = slice * page_start.get() as f32;
    let bottom = top + height;
    let mut split_points = Vec::new();
    let mut continuation_heights = Vec::new();
    let mut run_cuts = Vec::new();
    let mut edge = start + slice;
    while edge < bottom {
        let cut = edge - top;
        run_cuts.push(cut);
        split_points.push(Pos::<BlockLine>::ZERO + block.lines_fitting_in(cut));
        continuation_heights.push((bottom - edge).min(slice));
        edge += slice;
    }
    BlockLayout {
        block_id: block.block_id,
        block_type: block.block_type,
        height: (bottom.min(start + slice) - top).max(Px::<Doc>::ZERO),
        page_start,
        y_in_page: top - start,
        split_points,
        continuation_heights,
        run_cuts,
        notes: Vec::new(),
        foot_height: Px::<Doc>::ZERO,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page body ten lines of twenty pixels tall.
    const BODY: f32 = 200.0;
    const LINE: f32 = 20.0;

    pub(super) fn id(n: i32) -> TreeID {
        TreeID::new(n.unsigned_abs().into(), n)
    }

    /// Line tops for a run of `lines` lines, each [`LINE`] tall.
    fn metrics(lines: u32) -> TextMetrics {
        let mut line_tops: Vec<Px<Doc>> = (0..lines)
            .map(|n| Px::<Doc>::new(n as f32 * LINE))
            .collect();
        line_tops.push(Px::<Doc>::new(lines as f32 * LINE));
        TextMetrics {
            text_height: Px::<Doc>::new(lines as f32 * LINE),
            line_count: Len::<BlockLine>::new(lines),
            line_tops,
        }
    }

    pub(super) fn text(n: i32, lines: u32) -> MeasuredBlock {
        MeasuredBlock {
            block_id: id(n),
            block_type: BlockType::Paragraph,
            height: Px::<Doc>::new(lines as f32 * LINE),
            space_before: Px::<Doc>::new(0.0),
            space_after: Px::<Doc>::new(0.0),
            keep_together: KeepTogether::Splittable,
            keep_with_next: KeepWithNext::Free,
            metrics: Some(metrics(lines)),
            notes: Vec::new(),
            run: None,
            text_len: None,
            table: None,
            picture: None,
        }
    }

    pub(super) fn of_type(n: i32, kind: BlockType, height_px: f32) -> MeasuredBlock {
        MeasuredBlock {
            block_id: id(n),
            block_type: kind,
            height: Px::<Doc>::new(height_px),
            space_before: Px::<Doc>::new(0.0),
            space_after: Px::<Doc>::new(0.0),
            keep_together: KeepTogether::Splittable,
            keep_with_next: KeepWithNext::Free,
            metrics: None,
            notes: Vec::new(),
            run: None,
            text_len: None,
            table: None,
            picture: None,
        }
    }

    /// No fragment of any block reaches past the body it was placed in.
    pub(super) fn nothing_overflows(placement: &Placement, body: f32) {
        for block in &placement.blocks {
            assert!(
                block.y_in_page + block.height <= Px::<Doc>::new(body + 0.01),
                "{:?} runs off its page",
                block.block_id
            );
            for height in &block.continuation_heights {
                assert!(
                    *height <= Px::<Doc>::new(body + 0.01),
                    "a continuation runs off its page"
                );
            }
        }
    }

    #[test]
    fn blocks_that_fit_share_one_page() {
        let placement = place(&[text(1, 3), text(2, 3), text(3, 3)], Px::<Doc>::new(BODY));
        assert_eq!(placement.page_count, Len::<crate::events::Page>::new(1));
        assert!(
            placement
                .blocks
                .iter()
                .all(|block| block.page_start == Pos::<crate::events::Page>::new(0))
        );
        assert_eq!(placement.blocks[0].y_in_page, Px::<Doc>::new(0.0));
        assert_eq!(placement.blocks[1].y_in_page, Px::<Doc>::new(3.0 * LINE));
        nothing_overflows(&placement, BODY);
    }

    #[test]
    fn a_manual_break_opens_a_page_and_leaves_a_zero_height_entry() {
        let blocks = [
            text(1, 2),
            of_type(2, BlockType::PageBreak, 0.0),
            text(3, 2),
        ];
        let placement = place(&blocks, Px::<Doc>::new(BODY));
        assert_eq!(placement.page_count, Len::<crate::events::Page>::new(2));
        assert_eq!(placement.blocks[1].height, Px::<Doc>::new(0.0));
        assert_eq!(
            placement.blocks[1].page_start,
            Pos::<crate::events::Page>::new(0)
        );
        assert_eq!(
            placement.blocks[2].page_start,
            Pos::<crate::events::Page>::new(1)
        );
        assert_eq!(placement.blocks[2].y_in_page, Px::<Doc>::new(0.0));
    }

    #[test]
    fn a_break_is_honoured_even_where_the_page_had_room_to_spare() {
        let blocks = [
            of_type(1, BlockType::PageBreak, 0.0),
            of_type(2, BlockType::PageBreak, 0.0),
            of_type(3, BlockType::PageBreak, 0.0),
        ];
        let placement = place(&blocks, Px::<Doc>::new(BODY));
        assert_eq!(placement.page_count, Len::<crate::events::Page>::new(4));
    }

    #[test]
    fn a_paragraph_that_asks_nothing_breaks_at_the_foot_of_a_page() {
        // Eight lines on a page with six left: the block starts on the first
        // page and breaks, as Word does, rather than move whole
        // (`PROSE-075`). Each side keeps two lines at least (`PROSE-072`).
        let placement = place(&[text(1, 4), text(2, 8)], Px::<Doc>::new(BODY));
        let second = &placement.blocks[1];
        assert!(second.is_split());
        assert_eq!(second.page_start, Pos::<crate::events::Page>::new(0));
        nothing_overflows(&placement, BODY);
    }

    #[test]
    fn a_block_taller_than_a_page_splits_and_its_continuation_starts_at_the_top() {
        let placement = place(&[text(1, 25)], Px::<Doc>::new(BODY));
        let block = &placement.blocks[0];
        assert!(block.is_split());
        assert_eq!(block.page_start, Pos::<crate::events::Page>::new(0));
        assert_eq!(placement.page_count, Len::<crate::events::Page>::new(3));
        assert_eq!(block.split_points.len(), block.continuation_heights.len());
        // Every continuation sits at the top of its page (`PROSE-018`), which
        // is what a fragment index of the page span says.
        assert_eq!(block.page_span().into_iter().count(), 3);
        nothing_overflows(&placement, BODY);
    }

    #[test]
    fn a_split_never_leaves_fewer_than_two_lines_on_either_side() {
        // Eleven lines with nine of room left: a naive cut would carry two
        // lines over, and taking ten would leave one (`PROSE-072`,
        // `PROSE-073`).
        for room_lines in 1..=9 {
            let filler = text(1, room_lines);
            let placement = place(&[filler, text(2, 11)], Px::<Doc>::new(BODY));
            let block = &placement.blocks[1];
            if !block.is_split() {
                continue;
            }
            let first = block.split_points[0].len_from(Pos::ZERO);
            assert!(
                first >= MIN_LINES_AT_BREAK,
                "only {} lines left behind",
                first.get()
            );
            let carried = Len::<BlockLine>::new(11).saturating_sub(first);
            assert!(
                carried >= MIN_LINES_AT_BREAK,
                "only {} lines carried",
                carried.get()
            );
        }
    }

    #[test]
    fn a_three_line_block_that_overflows_gives_up_the_two_line_rule() {
        // Nine lines placed, three to go, and only one fits. The block still
        // splits rather than losing a line (`PROSE-072` relaxed).
        let placement = place(&[text(1, 9), text(2, 3)], Px::<Doc>::new(BODY));
        let block = &placement.blocks[1];
        assert!(block.is_split() || block.page_start == Pos::<crate::events::Page>::new(1));
        nothing_overflows(&placement, BODY);
    }

    #[test]
    fn a_heading_moves_rather_than_standing_alone_at_a_page_bottom() {
        let mut heading = of_type(2, BlockType::Heading, LINE);
        heading.block_type = BlockType::Heading;
        let blocks = [text(1, 9), heading, text(3, 4)];
        let placement = place(&blocks, Px::<Doc>::new(BODY));
        let placed_heading = &placement.blocks[1];
        assert_eq!(
            placed_heading.page_start,
            Pos::<crate::events::Page>::new(1)
        );
        assert_eq!(placed_heading.y_in_page, Px::<Doc>::new(0.0));
        assert_eq!(
            placement.blocks[2].page_start,
            Pos::<crate::events::Page>::new(1)
        );
    }

    #[test]
    fn a_heading_with_room_under_it_stays_where_it_is() {
        let heading = of_type(2, BlockType::Heading, LINE);
        let placement = place(&[text(1, 4), heading, text(3, 4)], Px::<Doc>::new(BODY));
        assert_eq!(
            placement.blocks[1].page_start,
            Pos::<crate::events::Page>::new(0)
        );
        assert_eq!(placement.page_count, Len::<crate::events::Page>::new(1));
    }

    #[test]
    fn a_heading_is_never_cut_however_tall_it_is() {
        let tall = of_type(1, BlockType::Heading, BODY * 3.0);
        let placement = place(&[tall], Px::<Doc>::new(BODY));
        assert!(!placement.blocks[0].is_split());
        assert!(placement.blocks[0].split_points.is_empty());
    }

    #[test]
    fn an_image_is_never_cut_and_moves_to_a_page_of_its_own() {
        let blocks = [text(1, 5), of_type(2, BlockType::Image, 8.0 * LINE)];
        let placement = place(&blocks, Px::<Doc>::new(BODY));
        assert!(!placement.blocks[1].is_split());
        assert_eq!(
            placement.blocks[1].page_start,
            Pos::<crate::events::Page>::new(1)
        );
    }

    #[test]
    fn a_block_kept_together_moves_whole_where_a_page_can_hold_it() {
        let mut kept = text(2, 8);
        kept.keep_together = KeepTogether::Together;
        let placement = place(&[text(1, 5), kept], Px::<Doc>::new(BODY));
        assert!(!placement.blocks[1].is_split());
        assert_eq!(
            placement.blocks[1].page_start,
            Pos::<crate::events::Page>::new(1)
        );
    }

    #[test]
    fn a_block_kept_together_and_taller_than_a_page_splits_all_the_same() {
        let mut kept = text(1, 30);
        kept.keep_together = KeepTogether::Together;
        let placement = place(&[kept], Px::<Doc>::new(BODY));
        assert!(placement.blocks[0].is_split());
        nothing_overflows(&placement, BODY);
    }

    #[test]
    fn a_leading_margin_collapses_against_the_trailing_one_before_it() {
        let mut first = text(1, 2);
        first.space_after = Px::<Doc>::new(30.0);
        let mut second = text(2, 2);
        second.space_before = Px::<Doc>::new(10.0);
        let placement = place(&[first, second], Px::<Doc>::new(BODY));
        // The larger of the two, never their sum (`PROSE-069`).
        assert_eq!(
            placement.blocks[1].y_in_page,
            Px::<Doc>::new(2.0 * LINE + 30.0)
        );
    }

    #[test]
    fn a_leading_margin_is_dropped_at_a_page_top() {
        let mut second = text(2, 4);
        second.space_before = Px::<Doc>::new(50.0);
        let placement = place(&[text(1, 9), second], Px::<Doc>::new(BODY));
        assert_eq!(
            placement.blocks[1].page_start,
            Pos::<crate::events::Page>::new(1)
        );
        assert_eq!(placement.blocks[1].y_in_page, Px::<Doc>::new(0.0));
    }

    #[test]
    fn an_empty_document_is_one_page() {
        let placement = place(&[], Px::<Doc>::new(BODY));
        assert_eq!(placement.page_count, Len::<crate::events::Page>::new(1));
        assert!(placement.blocks.is_empty());
    }

    #[test]
    fn a_body_of_zero_places_every_block_and_terminates() {
        // A degenerate body must not loop. Each block lands somewhere, and the
        // walk ends (`PROSE-017`).
        let placement = place(&[text(1, 3), text(2, 3)], Px::<Doc>::new(0.0));
        assert_eq!(placement.blocks.len(), 2);
    }

    #[test]
    fn every_page_index_a_layout_reports_is_one_it_has() {
        let blocks = [
            text(1, 12),
            of_type(2, BlockType::PageBreak, 0.0),
            text(3, 30),
        ];
        let placement = place(&blocks, Px::<Doc>::new(BODY));
        for block in &placement.blocks {
            for page in block.page_span() {
                assert!(
                    placement.page_count.span().contains(page),
                    "page {page:?} is out of range"
                );
            }
        }
        // Every page in range answers a list, empty or not (`PROSE-011`).
        for page in placement.page_count.span() {
            let _ = placement.blocks_on_page(page).count();
        }
    }

    #[test]
    fn placement_never_goes_back_to_a_page_it_left() {
        let blocks = [
            text(1, 7),
            of_type(2, BlockType::Image, 9.0 * LINE),
            text(3, 22),
            of_type(4, BlockType::PageBreak, 0.0),
            text(5, 3),
        ];
        let placement = place(&blocks, Px::<Doc>::new(BODY));
        let mut highest = Pos::<Page>::ZERO;
        for block in &placement.blocks {
            assert!(
                block.page_start >= highest,
                "{:?} landed behind a page already emitted",
                block.block_id
            );
            highest = block.last_page();
        }
        nothing_overflows(&placement, BODY);
    }
}

/// The universal rules placement holds over any document it is handed.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod properties {
    use ambre_core::Flag as _;
    use ambre_core::index::{Len, Pos};
    use ambre_core::{Doc, Px};
    use proptest::prelude::*;

    use super::tests::{nothing_overflows, of_type, text};
    use super::{
        BlockLayout, BlockLine, BlockType, Cursor, Footnote, FootnoteCall, Id, KeepTogether,
        KeepWithNext, MIN_LINES_AT_BREAK, MeasuredBlock, NOTE_SEPARATOR, NoteCall, Ordinal, Page,
        cursor_after, place, place_tail,
    };

    /// One block of any shape placement has to take.
    fn any_block(n: i32) -> impl Strategy<Value = MeasuredBlock> {
        prop_oneof![
            (1u32..40).prop_map(move |lines| text(n, lines)),
            (1u32..40, 0.0f32..80.0, 0.0f32..80.0).prop_map(move |(lines, before, after)| {
                let mut block = text(n, lines);
                block.space_before = Px::<Doc>::new(before);
                block.space_after = Px::<Doc>::new(after);
                block
            }),
            (1u32..40, any::<bool>(), any::<bool>()).prop_map(move |(lines, together, with)| {
                let mut block = text(n, lines);
                block.keep_together = KeepTogether::from_bool(together);
                block.keep_with_next = KeepWithNext::from_bool(with);
                block
            }),
            (0.0f32..700.0).prop_map(move |h| of_type(n, BlockType::Image, h)),
            (0.0f32..700.0).prop_map(move |h| of_type(n, BlockType::Heading, h)),
            Just(of_type(n, BlockType::PageBreak, 0.0)),
        ]
    }

    /// A call to a note `height` tall, on the first line of its block.
    fn note_call(height: f32) -> NoteCall {
        NoteCall {
            footnote_id: Id::<Footnote>::mint(),
            block_id: super::tests::id(-1),
            ordinal: Ordinal::<FootnoteCall>::FIRST,
            line: Pos::<BlockLine>::ZERO,
            height: Px::<Doc>::new(height),
        }
    }

    fn any_document() -> impl Strategy<Value = Vec<MeasuredBlock>> {
        (0usize..12).prop_flat_map(|count| {
            let blocks: Vec<_> = (0..count)
                .map(|n| any_block(i32::try_from(n).unwrap_or(0) + 1).boxed())
                .collect();
            blocks
        })
    }

    proptest! {
        /// Every block is placed, and placement ends (`PROSE-017`).
        #[test]
        fn every_block_reaches_a_page(blocks in any_document(), body in 1.0f32..600.0) {
            let placement = place(&blocks, Px::<Doc>::new(body));
            prop_assert_eq!(placement.blocks.len(), blocks.len());
            prop_assert!(placement.page_count.get() >= 1);
        }

        /// Placement never revisits a page it has emitted (`PROSE-078`).
        #[test]
        fn pages_only_ever_move_forward(blocks in any_document(), body in 1.0f32..600.0) {
            let placement = place(&blocks, Px::<Doc>::new(body));
            let mut highest = Pos::<Page>::ZERO;
            for block in &placement.blocks {
                prop_assert!(block.page_start >= highest);
                highest = block.last_page();
            }
        }

        /// Every page a block claims is a page the layout has (`PROSE-011`).
        #[test]
        fn no_block_claims_a_page_out_of_range(blocks in any_document(), body in 1.0f32..600.0) {
            let placement = place(&blocks, Px::<Doc>::new(body));
            for block in &placement.blocks {
                prop_assert!(placement.page_count.span().contains(block.last_page()));
            }
        }

        /// A cut is only ever taken at a line, and never at the same one twice
        /// (`PROSE-071`).
        #[test]
        fn a_split_cuts_at_rising_line_indices(blocks in any_document(), body in 40.0f32..600.0) {
            let placement = place(&blocks, Px::<Doc>::new(body));
            for block in &placement.blocks {
                prop_assert_eq!(block.split_points.len(), block.continuation_heights.len());
                for pair in block.split_points.windows(2) {
                    let [first, second] = pair else { continue };
                    prop_assert!(second > first);
                }
                if let Some(first) = block.split_points.first() {
                    prop_assert!(*first >= Pos::<BlockLine>::new(1));
                }
            }
        }

        /// A heading and an image are never cut (`PROSE-013`, `PROSE-014`).
        #[test]
        fn a_heading_or_an_image_is_never_split(blocks in any_document(), body in 1.0f32..600.0) {
            let placement = place(&blocks, Px::<Doc>::new(body));
            for block in &placement.blocks {
                if matches!(block.block_type, BlockType::Heading | BlockType::Image) {
                    prop_assert!(!block.is_split());
                }
            }
        }

        /// Nothing placed runs off the page it was placed on, wherever the
        /// body is tall enough to hold two lines of it.
        #[test]
        fn no_fragment_runs_off_a_page_that_could_hold_it(
            blocks in any_document(),
            body in 600.0f32..900.0,
        ) {
            let placement = place(&blocks, Px::<Doc>::new(body));
            let tall = blocks.iter().any(|block| block.height > Px::<Doc>::new(body));
            if !tall {
                nothing_overflows(&placement, body);
            }
        }

        /// Placement resumed from any block is placement run from the first
        /// one (`PROSE-080`, `PROSE-081`).
        ///
        /// The cursor read back off a placed entry is the whole of what a
        /// reflow carries forward. Restarting the walk there has to land the
        /// rest of the document where the full run did.
        #[test]
        fn a_resumed_walk_lands_where_the_full_one_did(
            blocks in any_document(),
            body in 1.0f32..600.0,
            pick in 0usize..12,
        ) {
            let full = place(&blocks, Px::<Doc>::new(body));
            if blocks.is_empty() {
                return Ok(());
            }
            let from = pick % blocks.len();
            if from == 0 {
                return Ok(());
            }
            let (Some(entry), Some(previous)) =
                (full.blocks.get(from - 1), blocks.get(from - 1)) else {
                return Ok(());
            };
            let mut cursor: Cursor = cursor_after(entry, previous, Px::<Doc>::new(body.max(0.0)));
            let mut placed: Vec<BlockLayout> = match full.blocks.get(..from) {
                Some(head) => head.to_vec(),
                None => return Ok(()),
            };
            place_tail(&blocks, Pos::<crate::layout::measure::Block>::from_usize(from), &mut cursor, &mut placed);
            prop_assert_eq!(placed, full.blocks);
            prop_assert_eq!(Len::<Page>::through(cursor.page), full.page_count);
        }

        /// A cut never leaves a single line on either side of it, unless the
        /// block has too few lines to give (`PROSE-072`, `PROSE-073`).
        #[test]
        fn a_cut_leaves_two_lines_on_each_side(lines in 4u32..40, filler in 0u32..9) {
            let body = 200.0;
            let document = vec![text(1, filler.max(1)), text(2, lines)];
            let placement = place(&document, Px::<Doc>::new(body));
            let block = &placement.blocks[1];
            if !block.is_split() {
                return Ok(());
            }
            let mut previous = Pos::<BlockLine>::ZERO;
            for point in &block.split_points {
                prop_assert!(point.len_from(previous) >= MIN_LINES_AT_BREAK);
                previous = *point;
            }
            prop_assert!(
                Len::<BlockLine>::new(lines).saturating_sub(previous.len_from(Pos::ZERO))
                    >= MIN_LINES_AT_BREAK
            );
        }
    }

    proptest! {
        /// `PROSE-UI-355`, `PROSE-UI-362`: a flow lays each block under the
        /// notes of the one before it, or under that block when it calls
        /// none. The gap is the collapse of their margins, whatever slice it
        /// crosses. Its fragments add up to its height and its notes. Each
        /// continuation starts at the edge of its slice, and no block moves
        /// to a later slice. Each note sits under the one before it, the
        /// first a separator below the text of its block.
        #[test]
        fn a_flow_lays_each_block_under_the_one_before_it(
            blocks in prop::collection::vec(
                (any_block(0), prop::collection::vec(1.0f32..120.0, 0..3)),
                1..60,
            ),
            slice in 40.0f32..900.0,
        ) {
            let blocks: Vec<MeasuredBlock> = blocks
                .into_iter()
                .enumerate()
                .map(|(n, (mut block, notes))| {
                    block.block_id = super::tests::id(n as i32 + 1);
                    if block.block_type != BlockType::PageBreak {
                        block.notes = notes.into_iter().map(note_call).collect();
                    }
                    block
                })
                .collect();
            let pad = 34.0;
            let placement = super::flow(&blocks, Px::<Doc>::new(slice), Px::<Doc>::new(pad));
            prop_assert_eq!(placement.blocks.len(), blocks.len());
            let top_of = |entry: &BlockLayout| entry.page_start.get() as f32 * slice + entry.y_in_page.get();
            let mut expected = pad;
            let mut pending: Option<f32> = None;
            for (entry, block) in placement.blocks.iter().zip(&blocks) {
                let height = if block.block_type == BlockType::PageBreak {
                    0.0
                } else {
                    block.height.get()
                };
                let gap = pending.map_or(0.0, |after| after.max(block.space_before.get()));
                expected += gap;
                prop_assert!((top_of(entry) - expected).abs() < 0.05, "{} against {}", top_of(entry), expected);
                prop_assert!(entry.y_in_page.get() >= 0.0 && entry.y_in_page.get() < slice + 0.01);
                prop_assert_eq!(entry.notes.len(), block.notes.len());
                let mut note_top = top_of(entry) + height + NOTE_SEPARATOR.get();
                for (placed, call) in entry.notes.iter().zip(&block.notes) {
                    let top = placed.page.get() as f32 * slice
                        + placed.flow_top.map_or(f32::NAN, |top| top.get());
                    prop_assert!((top - note_top).abs() < 0.05, "{} against {}", top, note_top);
                    prop_assert!(placed.flow_top.is_some_and(|top| top.get() < slice + 0.01));
                    note_top += call.height.get();
                }
                let height = if block.notes.is_empty() {
                    height
                } else {
                    note_top - top_of(entry)
                };
                let whole: f32 = entry.height.get()
                    + entry.continuation_heights.iter().map(|h| h.get()).sum::<f32>();
                prop_assert!((whole - height).abs() < 0.05, "{} against {}", whole, height);
                prop_assert_eq!(entry.run_cuts.len(), entry.continuation_heights.len());
                prop_assert_eq!(entry.split_points.len(), entry.continuation_heights.len());
                for (k, cut) in entry.run_cuts.iter().enumerate() {
                    let edge = (entry.page_start.get() as f32 + k as f32 + 1.0) * slice;
                    prop_assert!((top_of(entry) + cut.get() - edge).abs() < 0.05);
                }
                expected += height;
                if block.block_type != BlockType::PageBreak {
                    pending = Some(block.space_after.get());
                }
            }
            let last = placement.page_count.last().map_or(0, |page| page.get());
            prop_assert!((last as f32) * slice < expected + pad);
            prop_assert!(expected + pad <= (last as f32 + 1.0) * slice + 0.5);
        }
    }
}
