//! Placement: measured blocks laid onto pages
//! (`features/ambre-spec-prose-pagination.md section 2`, pass 2).
//!
//! Placement is sequential and never revisits a page it has emitted
//! (`PROSE-078`). A constraint it cannot meet is resolved by moving forward,
//! and the constraint order of section 2 decides which one gives way.

use super::beside::{self, BesideRoom, Opened};
use super::gap::{SameStyle, Spaces};
use crate::logic::layout::measure::{Block, BlockLine, TextMetrics};
use crate::logic::layout::run::{RunChar, ShapedRun, TableShape};
use crate::message::DocChar;
use crate::message::{BlockType, FootnoteCall, KeepTogether, KeepWithNext, LoneLines, Page};
use ambre_core::id::{Footnote, Id};
use ambre_core::index::{Len, Pos, Span};
use ambre_core::{Doc, Ordinal, Px};
use loro::TreeID;
use std::sync::Arc;

pub use super::column::flow;

/// The lines a break leaves behind, and the lines it carries over
/// (`PROSE-072`, `PROSE-073`).
const MIN_LINES_AT_BREAK: Len<BlockLine> = Len::<BlockLine>::new(2);

/// The band drawn once above the notes of a page, rule and gap together,
/// where no note gives one of its own.
pub const NOTE_SEPARATOR: Px<Doc> = Px::<Doc>::new(8.0);

/// Where a call sits: its block, and its place in the text of that block.
pub type CallSpot = (TreeID, Pos<DocChar>);

/// One footnote a block calls, as pass 0 numbered and measured it.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteCall {
    pub footnote_id: Id<Footnote>,
    /// The block holding the note's text (`PROSE-FEAT-305`).
    pub block_id: TreeID,
    /// Counted before placement, from the calls in document order
    /// (`PROSE-117`).
    pub ordinal: Ordinal<FootnoteCall>,
    /// The text the call sits in, a cell's in a table, and its place there.
    pub at: CallSpot,
    /// The line of the block the call sits on: a table's row, a text's line.
    pub line: Pos<BlockLine>,
    /// The note's shaped text, or its number when that is taller, and the
    /// room its paragraph leaves below it.
    pub height: Px<Doc>,
    /// The band above the notes of a page that holds this one: one line of
    /// the document's text set single, as Word's separator stands
    /// (`PROSE-167`).
    pub lead: Px<Doc>,
}

/// A footnote placed at the foot of a page (`PROSE-015`).
#[derive(Clone, Debug, PartialEq)]
pub struct FootnoteLayout {
    pub footnote_id: Id<Footnote>,
    /// The block holding the note's text, the caret's address in it.
    pub block_id: TreeID,
    pub ordinal: Ordinal<FootnoteCall>,
    /// The text its call sits in, a cell's in a table, and its place there.
    pub at: CallSpot,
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
    pub lone_lines: LoneLines,
    /// Whether it adds no space toward a neighbour of its style, and the
    /// name of that style (`PROSE-UI-752`).
    pub same_style_gap: crate::message::SameStyleGap,
    pub same_style: SameStyle,
    /// What the line spacing adds under the text of a line, which the end of
    /// the body may take (`PROSE-165`). Zero for a block of single lines.
    pub overhang: Px<Doc>,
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
    pub picture: Option<Arc<crate::logic::layout::run::PictureShape>>,
    /// The name of a code block. `None` for any other block, and for one in
    /// a cell.
    pub code: Option<crate::message::CodeName>,
    /// The marker of a list item: its style and its depth. `None` for any
    /// other block.
    pub list: Option<super::markers::ListMark>,
    /// On a picture, the room it leaves to the text after it. On a text, the
    /// room a picture before it takes from its lines (`PROSE-FEAT-537`).
    pub beside: Option<BesideRoom>,
    /// The width of the text of the part it was measured in.
    pub column: Px<Doc>,
    /// The height a page leaves to its text after a section break, in the
    /// part it opens. `None` for any other block.
    pub next_body: Option<Px<Doc>>,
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
            && self.lone_lines == other.lone_lines
            && self.same_style_gap == other.same_style_gap
            && self.same_style == other.same_style
            && self.overhang == other.overhang
            && self.metrics == other.metrics
            && self.notes == other.notes
            && self.list == other.list
            && self.beside == other.beside
            && self.next_body == other.next_body
    }
}

impl MeasuredBlock {
    /// Whether the text after this picture runs beside it.
    #[must_use]
    pub fn opens_beside(&self) -> bool {
        self.block_type == BlockType::Image && self.beside.is_some()
    }

    /// Whether this text starts beside a picture.
    #[must_use]
    pub fn runs_beside(&self) -> bool {
        self.block_type != BlockType::Image && self.beside.is_some()
    }

    /// Whether this block may be cut at all.
    ///
    /// A heading and an image never split (`PROSE-013`, `PROSE-014`), and a
    /// block with no line structure has no boundary to cut at (`PROSE-071`).
    #[must_use]
    pub fn splittable(&self) -> bool {
        if matches!(
            self.block_type,
            BlockType::Heading | BlockType::Image | BlockType::HRule
        ) || self.block_type.ends_page()
        {
            return false;
        }
        self.metrics
            .as_ref()
            .is_some_and(|metrics| metrics.line_count > Len::<BlockLine>::ONE)
    }

    /// The height the first `lines` lines take, or the whole block when it has
    /// no line structure.
    pub(super) fn height_of_first(&self, lines: Len<BlockLine>) -> Px<Doc> {
        match &self.metrics {
            Some(metrics) => metrics.height_of_first(lines),
            None => self.height,
        }
    }

    /// Where line `lines` starts, from the top of the block's text.
    fn top_of(&self, lines: Len<BlockLine>) -> Px<Doc> {
        match &self.metrics {
            Some(metrics) => metrics.top_of(lines),
            None => self.height_of_first(lines),
        }
    }

    /// How many whole lines fit in a height.
    pub(super) fn lines_fitting_in(&self, height: Px<Doc>) -> Len<BlockLine> {
        match &self.metrics {
            Some(metrics) => metrics.lines_fitting_in(height),
            None if height >= self.height => Len::<BlockLine>::ONE,
            None => Len::<BlockLine>::ZERO,
        }
    }

    /// The fewest lines a break leaves on either side: two, or one for a
    /// block that lets a line stand alone (`PROSE-072`, `PROSE-073`,
    /// `PROSE-164`).
    pub(super) fn min_lines_at_break(&self) -> Len<BlockLine> {
        match self.lone_lines {
            LoneLines::Guarded => MIN_LINES_AT_BREAK,
            LoneLines::Allowed => Len::<BlockLine>::ONE,
        }
    }

    pub(super) fn line_count(&self) -> Len<BlockLine> {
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
    /// The height of the header rows a table draws again at the top of each
    /// fragment after `page_start` that starts below them (`PROSE-UI-482`).
    /// Zero for any other block.
    pub head: Px<Doc>,
    /// The notes this block calls, each on the page its calling line took.
    pub notes: Vec<FootnoteLayout>,
    /// The height the notes take at the foot of the block's last page once
    /// this block is placed. Earlier blocks' notes on that page count too.
    pub foot_height: Px<Doc>,
    /// The picture on the block's last page that text still runs beside, or
    /// that the next block starts below.
    pub opened: Option<Opened>,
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
    /// The spaces of the block just placed, the one under it not yet spent
    /// (`PROSE-069`).
    pub(crate) pending: Spaces,
    pub(crate) body_height: Px<Doc>,
    /// The height the current page's notes hold at its foot, separator
    /// included.
    pub(crate) foot_height: Px<Doc>,
    /// The picture of this page that text runs beside.
    pub(crate) opened: Option<Opened>,
}

impl Cursor {
    pub(crate) fn new(body_height: Px<Doc>) -> Self {
        Self {
            page: Pos::<Page>::ZERO,
            y: Px::<Doc>::ZERO,
            pending: Spaces::default(),
            body_height,
            foot_height: Px::<Doc>::ZERO,
            opened: None,
        }
    }

    fn at_page_top(&self) -> bool {
        self.y <= Px::<Doc>::ZERO && self.opened.is_none()
    }

    /// The gap before a block: the collapse of its leading margin against the
    /// previous trailing one, dropped entirely at a page top (`PROSE-069`).
    /// Past a picture with text beside it, [`Opened::gap`] says it.
    fn gap_before(&self, block: &MeasuredBlock) -> Px<Doc> {
        if let Some(opened) = self.opened {
            opened.gap(self.y, self.pending, block)
        } else if self.at_page_top() {
            Px::<Doc>::ZERO
        } else {
            self.pending.gap(Spaces::of(block))
        }
    }

    /// What is left on this page once the gap and the notes are spent.
    fn room_after_gap(&self, block: &MeasuredBlock) -> Px<Doc> {
        self.body_height - self.foot_height - self.y - self.gap_before(block)
    }

    /// The height `notes` would add to this page's foot, the separator
    /// counted when they are the page's first.
    fn foot_cost<'a>(&self, notes: impl Iterator<Item = &'a NoteCall>) -> Px<Doc> {
        let (height, lead) = notes.fold((Px::<Doc>::ZERO, Px::<Doc>::ZERO), |(h, l), note| {
            (h + note.height, l.max(note.lead))
        });
        if height > Px::<Doc>::ZERO && self.foot_height <= Px::<Doc>::ZERO {
            height + lead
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
            at: note.at,
            page: self.page,
            height: note.height,
            flow_top: None,
        }));
    }

    fn open_new_page(&mut self) {
        self.page = self.page.next();
        self.y = Px::<Doc>::ZERO;
        self.pending = Spaces::default();
        self.foot_height = Px::<Doc>::ZERO;
        self.opened = None;
    }

    /// Move past `block`, placed with its last fragment from `top` to
    /// `bottom`. The text beside a picture starts at the top of it.
    fn pass(&mut self, block: &MeasuredBlock, top: Px<Doc>, bottom: Px<Doc>) {
        if block.opens_beside() {
            self.opened = Opened::by(block, top);
            self.y = top;
            self.pending = Spaces::default();
            return;
        }
        if !block.runs_beside() {
            self.opened = None;
        }
        self.y = bottom;
        self.pending = Spaces::of(block);
    }
}

/// Lay measured blocks onto pages.
///
/// `body_height` is what the two bands left on the first page, each capped by
/// the page box (`PROSE-016`). A section break sets it again for the pages
/// after itself (`PROSE-FEAT-546`). It is treated as positive. A body of zero
/// would take no block at all, so one line is forced onto each page rather
/// than looping (`PROSE-017`).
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
        if block.block_type.ends_page() {
            // A manual break is never relaxed (`PROSE-012`). It emits a
            // zero-height entry so a reader can still find it on its page.
            placed.push(zero_height_at(block, cursor));
            cursor.open_new_page();
            cursor.body_height = block.next_body.unwrap_or(cursor.body_height);
            continue;
        }
        place_one(block, blocks.get(at..).unwrap_or_default(), cursor, placed);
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
    if entry.block_type.ends_page() {
        let mut cursor = Cursor::new(block.next_body.unwrap_or(body_height));
        cursor.page = entry.page_start.next();
        return cursor;
    }
    let (top, bottom) = match entry.continuation_heights.last() {
        Some(height) => (Px::<Doc>::ZERO, *height),
        None => (entry.y_in_page, entry.y_in_page + entry.height),
    };
    let mut cursor = Cursor {
        page: entry.last_page(),
        foot_height: entry.foot_height,
        opened: entry.opened,
        ..Cursor::new(body_height)
    };
    cursor.pass(block, top, bottom);
    cursor
}

/// Place one block, opening pages and splitting it as the constraint order
/// allows. `rest` starts at the block.
fn place_one(
    block: &MeasuredBlock,
    rest: &[MeasuredBlock],
    cursor: &mut Cursor,
    placed: &mut Vec<BlockLayout>,
) {
    let room = cursor.room_after_gap(block);
    if let Some(group) = beside::group_at(rest) {
        // The picture and the lines beside it go to a page that holds them
        // all (`PROSE-FEAT-539`). When none does, they stay with what this one
        // holds.
        let notes = group.notes.iter().copied();
        let whole = group.height + Cursor::new(Px::<Doc>::ZERO).foot_cost(notes.clone());
        let wanted = if whole <= cursor.body_height {
            group.height + cursor.foot_cost(notes)
        } else {
            block.height
        };
        if wanted > room && !cursor.at_page_top() {
            cursor.open_new_page();
        }
        emit_whole(block, cursor, placed);
        return;
    }
    // The room the spacing adds under the last line may reach past the body
    // (`PROSE-165`).
    if block.height - block.overhang + cursor.foot_cost(block.notes.iter()) <= room {
        if moves_to_keep_with_successor(block, rest.get(1..).unwrap_or_default(), room, cursor) {
            cursor.open_new_page();
        }
        emit_whole(block, cursor, placed);
        return;
    }
    // It does not fit. A block that keeps its lines together moves whole
    // when a page of its own holds it. A block that may not be cut at all
    // moves whole too. Any other breaks where the page ends, as Word breaks
    // it (`PROSE-075`). Its notes move with it.
    let whole =
        block.height - block.overhang + Cursor::new(Px::<Doc>::ZERO).foot_cost(block.notes.iter());
    let together = block.keep_together == KeepTogether::Together && whole <= cursor.body_height;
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
    let wanted = block.min_lines_at_break().min(block.line_count());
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
    after: &[MeasuredBlock],
    room: Px<Doc>,
    cursor: &Cursor,
) -> bool {
    // A text beside a picture stays with the picture (`PROSE-FEAT-539`).
    if cursor.at_page_top() || block.runs_beside() {
        return false;
    }
    if !(block.keep_with_next == KeepWithNext::WithNext || block.block_type == BlockType::Heading) {
        return false;
    }
    let Some(next) = after.first() else {
        return false;
    };
    if next.block_type.ends_page() {
        return false;
    }
    let after_block = room - block.height - Spaces::of(block).gap(Spaces::of(next));
    if let Some(group) = beside::group_at(after) {
        return group.height > after_block;
    }
    let wanted = next.line_count().min(next.min_lines_at_break());
    next.height_of_first(wanted) - next.overhang > after_block
}

/// Emit a block whole on the current page, and move the cursor past it.
fn emit_whole(block: &MeasuredBlock, cursor: &mut Cursor, placed: &mut Vec<BlockLayout>) {
    let gap = cursor.gap_before(block);
    let y = cursor.y + gap;
    let mut notes = Vec::with_capacity(block.notes.len());
    cursor.reserve(block.notes.iter(), &mut notes);
    cursor.pass(block, y, y + block.height);
    placed.push(BlockLayout {
        block_id: block.block_id,
        block_type: block.block_type,
        height: block.height,
        page_start: cursor.page,
        y_in_page: y,
        split_points: Vec::new(),
        continuation_heights: Vec::new(),
        run_cuts: Vec::new(),
        head: Px::<Doc>::ZERO,
        notes,
        foot_height: cursor.foot_height,
        opened: cursor.opened,
    });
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
    // A table draws its header rows again above each fragment that starts
    // below them, so that fragment starts under them (`PROSE-UI-482`).
    let head = block.table.as_ref().map_or(Px::<Doc>::ZERO, |table| {
        table.repeated_head(cursor.body_height)
    });
    while taken < total_lines.as_end() {
        cursor.open_new_page();
        let above = if block.top_of(taken.len_from(Pos::ZERO)) >= head {
            head
        } else {
            Px::<Doc>::ZERO
        };
        let next = fragment(block, cursor, above, taken, &mut notes);
        split_points.push(taken);
        continuation_heights.push(above + height_between(block, taken, taken + next));
        taken += next;
    }
    let (top, bottom) = match continuation_heights.last() {
        Some(height) => (Px::<Doc>::ZERO, *height),
        None => (first_y, first_y + first_height),
    };
    cursor.pass(block, top, bottom);
    placed.push(BlockLayout {
        block_id: block.block_id,
        block_type: block.block_type,
        height: first_height,
        page_start,
        y_in_page: first_y,
        split_points,
        continuation_heights,
        run_cuts: Vec::new(),
        head,
        notes,
        foot_height: cursor.foot_height,
        opened: cursor.opened,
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
    if height_between(block, from, from + lines) - block.overhang + cost > room {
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
    let least = block.min_lines_at_break();
    let trimmed = if carried < least {
        fitting.saturating_sub(least.saturating_sub(carried))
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
    // The lines above `from` hold nothing under them: a table's edge is
    // drawn under the fragment the cut ends, not counted again here.
    let offset = block.top_of(from.len_from(Pos::ZERO));
    block
        .lines_fitting_in(height + offset + block.overhang)
        .saturating_sub(from.len_from(Pos::ZERO))
}

/// The height of the lines in `from..to`.
fn height_between(block: &MeasuredBlock, from: Pos<BlockLine>, to: Pos<BlockLine>) -> Px<Doc> {
    (block.height_of_first(to.len_from(Pos::ZERO)) - block.top_of(from.len_from(Pos::ZERO)))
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
        head: Px::<Doc>::ZERO,
        notes: Vec::new(),
        foot_height: cursor.foot_height,
        opened: None,
    }
}

/// The unit tests of the `place` module.
#[cfg(test)]
#[path = "place_tests.rs"]
pub(super) mod tests;

/// The `properties` tests of the `place` module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "place_properties_tests.rs"]
mod properties;
