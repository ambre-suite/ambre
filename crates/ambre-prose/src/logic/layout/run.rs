//! The shaped run: what pagination shaped, handed to the view as it is
//! (`features/ambre-spec-prose-page-rendering.md section 2`).
//!
//! Pagination shapes every block to find where it breaks. The view draws and
//! hit-tests that same shape rather than shaping a second time on the thread
//! that paints (`PROSE-UI-006`, `PROSE-UI-114`). A run holds no GPU handle
//! and nothing bound to a thread, so it crosses by move (`PROSE-UI-113`).

pub use super::pass::{CODE_FOOT, CODE_SIDE, NAME_ROOM};
pub use super::shaped::BandRun;
pub use super::shaped::{
    CellShape, LayoutVersion, PictureShape, ShapedLayout, TableShape, TextBeside, TextEnds,
};
pub use super::shaped::{Window, WindowPage, order_of, text_ends};
use crate::logic::layout::measure::{BlockLine, EffectiveStyle, MarkedSpan};
use crate::message::DocChar;
use ambre_core::Rgba;
use ambre_core::index::{Axis, Delta, IdxVec, Len, MapsTo, MeasuresAs, Pos, Span};
use ambre_core::{Byte, Char, Doc, Px};
use ambre_draw::{BoundingBox, Layout, LayoutText, ParleyBrush};
use parley::{Affinity as ParleyAffinity, Cursor, Selection};
use std::fmt;
use std::sync::Arc;

/// A code-point offset into the run `ProseUiState::run_of` returns. It
/// equals the document offset while no draft is pending, or while a fresh
/// draft run is drawn. `ProseUiState::to_doc` is the bridge otherwise.
#[derive(PartialEq, Eq)]
pub enum RunChar {}

impl Axis for RunChar {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Run");
}

/// A run counts the text the document counts in three cases:
///
/// * no draft is pending;
/// * a provisional run holds the draft;
/// * the Logic thread answered the offset.
///
/// `ProseUiState::to_doc` is the bridge otherwise.
impl MeasuresAs<DocChar> for RunChar {}

/// A position crosses too: both axes start at the same place.
impl MapsTo<DocChar> for RunChar {}

/// The way back, under the condition the crossing above states.
impl MeasuresAs<RunChar> for DocChar {}

/// A position crosses too: both axes start at the same place.
impl MapsTo<RunChar> for DocChar {}

/// A text the run holds whole counts the same code points in the run.
impl MeasuresAs<RunChar> for Char {}

/// A block's place in the flow of the document, the first being zero.
/// A window of the layout carries a stretch of them.
#[derive(PartialEq, Eq)]
pub enum Flow {}

impl Axis for Flow {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Flow");
}

/// A cell of one table shape, in the order `TableShape::cells` holds.
#[derive(PartialEq, Eq)]
pub enum ShapeCell {}

impl Axis for ShapeCell {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ShapeCell");
}

/// A text block of one cell shape, the cell's first being zero.
#[derive(PartialEq, Eq)]
pub enum CellBlock {}

impl Axis for CellBlock {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("CellBlock");
}

/// The side of a wrap point a caret stands on. One offset at a soft wrap
/// is both the end of one line and the start of the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Affinity {
    /// The caret stands at the start of the line after the offset.
    #[default]
    Downstream,
    /// The caret stands at the end of the line before the offset.
    Upstream,
}

/// One end of a wrapped line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LineEdge {
    Start,
    End,
}

impl Affinity {
    /// The affinity parley answers, read into this crate's own type.
    pub(super) fn of(affinity: ParleyAffinity) -> Self {
        match affinity {
            ParleyAffinity::Upstream => Self::Upstream,
            ParleyAffinity::Downstream => Self::Downstream,
        }
    }

    /// The affinity parley takes, at the one call into it.
    pub(super) fn to_parley(self) -> ParleyAffinity {
        match self {
            Self::Upstream => ParleyAffinity::Upstream,
            Self::Downstream => ParleyAffinity::Downstream,
        }
    }
}

/// A byte of the text one shaped segment holds, which starts where the
/// segment was shaped from. `Segment::to_run` takes it to the run's text.
#[derive(PartialEq, Eq)]
pub enum LocalByte {}

impl Axis for LocalByte {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("LocalByte");
}

/// A segment's text is a slice of the run's text: a count of bytes is the
/// same in both.
impl MeasuresAs<Byte> for LocalByte {}

/// The way back: a count of the run's bytes, taken into one segment's text.
impl MeasuresAs<LocalByte> for Byte {}

/// A line of one run, counted across its segments, the first being zero.
#[derive(PartialEq, Eq)]
pub enum RunLine {}

impl Axis for RunLine {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("RunLine");
}

/// A text block is one run, so the paginator cuts the block at the run's
/// own lines.
impl MeasuresAs<BlockLine> for RunLine {}

/// A position crosses too: both axes start at the same place.
impl MapsTo<BlockLine> for RunLine {}

/// A line of one segment's layout, as the shaper numbers it. A segment
/// may keep its layout's lines from a later one on, so it is no line of
/// the run. `ParleyRunData::lines` maps one to the other.
#[derive(PartialEq, Eq)]
pub enum LocalLine {}

impl Axis for LocalLine {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("LocalLine");
}

/// A number of lines is the same counted in the run or in one segment's
/// layout; a position is not, and `ParleyRunData::lines` maps those.
impl MeasuresAs<LocalLine> for RunLine {}

/// The way back, for a number of lines.
impl MeasuresAs<RunLine> for LocalLine {}

/// A segment of one run, the first being zero.
#[derive(PartialEq, Eq)]
pub enum RunSegment {}

impl Axis for RunSegment {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("RunSegment");
}

/// One stretch of a run's lines, shaped on its own (`PROSE-128`).
///
/// A run shaped whole is one segment. An edit re-shapes a window from the
/// line before the one it touched, and keeps the lines around it where they
/// were shaped.
#[derive(Clone)]
pub(super) struct Segment {
    /// The glyphs, their clusters and the line boxes, as the shaper left them.
    pub(super) layout: Arc<Layout<ParleyBrush>>,
    /// The byte the first kept line starts at, in the run's text.
    pub(super) start: Pos<Byte>,
    /// The same byte in the layout's own text.
    pub(super) local_start: Pos<LocalByte>,
    /// The layout's first kept line. The lines above it were shaped before
    /// an edit, and an earlier segment holds what replaced them.
    pub(super) skip: Pos<LocalLine>,
    /// How many of the layout's lines the run keeps from `skip` on. The
    /// lines after them were replaced the same way.
    pub(super) lines: Len<LocalLine>,
    /// Its first kept line, among the run's lines.
    pub(super) first_line: Pos<RunLine>,
}

impl Segment {
    /// A byte of the layout's text, in the run's text.
    pub(super) fn to_run(&self, local: Pos<LocalByte>) -> Pos<Byte> {
        self.start + local.len_from(self.local_start).as_axis()
    }

    /// A byte of the run's text, in the layout's text.
    fn to_local(&self, byte: Pos<Byte>) -> Pos<LocalByte> {
        self.local_start + byte.len_from(self.start).as_axis::<LocalByte>()
    }

    /// The line of the layout's text, `parley` numbering it.
    pub(super) fn layout_line(
        &self,
        line: Pos<LocalLine>,
    ) -> Option<parley::Line<'_, ParleyBrush>> {
        self.layout.get(line.to_usize())
    }

    /// The lines of the layout the run keeps.
    pub(super) fn kept(&self) -> Span<LocalLine> {
        Span::<LocalLine>::from_len(self.skip, self.lines)
    }
}

/// Where a window shaped after an edit meets the lines shaped before it
/// (`PROSE-UI-215`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Resume {
    /// How many of the window's lines the run keeps.
    pub kept: Len<LocalLine>,
    /// The first line of the previous run kept after them.
    pub line: Pos<RunLine>,
    /// How many bytes the edit added to the text, negative when it removed.
    pub delta: Delta<Byte>,
}

/// Where one line of the run is: its segment, its index there, its top, and
/// the shift that moves its segment's coordinates to the run's.
#[derive(Clone, Copy, Debug)]
pub(super) struct LineAt {
    pub(super) segment: Pos<RunSegment>,
    pub(super) local: Pos<LocalLine>,
    pub(super) top: Px<Doc>,
    pub(super) shift: Px<Doc>,
}

/// One block's text, shaped and broken into lines: enough to draw and to
/// hit-test.
pub struct ParleyRunData {
    /// The shaped stretches of the text, in order. Never empty.
    pub(super) segments: IdxVec<RunSegment, Segment>,
    /// Every line of the run, in order, across the segments.
    pub(super) lines: IdxVec<RunLine, LineAt>,
    /// The height every line takes, summed as the shaper sums it.
    pub(super) height: Px<Doc>,
    /// The byte offset each code point starts at, the text's length last. A
    /// cross reference is one code point, whatever it is drawn as. An
    /// offset in the document counts code points, and the shaper counts bytes.
    pub(super) char_starts: IdxVec<RunChar, Pos<Byte>>,
    /// How far the text sits from the left of the content box. It is the
    /// block's left indent, which the width it was broken to left out.
    pub(super) indent: Px<Doc>,
    /// The text the glyphs were shaped from. The caret walks its graphemes
    /// and its words, which the glyphs alone do not tell apart.
    pub(super) text: String,
    /// The style the text was shaped in, so a draft typed into the block is
    /// shaped alike (`PROSE-UI-134`). `None` for a run shaped without one.
    pub(super) style: Option<EffectiveStyle>,
    /// The spans shaped bold or italic, in bytes, so a draft typed after one
    /// takes its marks (`PROSE-UI-208`).
    pub(super) marks: Vec<MarkedSpan>,
    /// The width the text was broken to, when pagination shaped it. Only such
    /// a run is re-shaped in part (`PROSE-128`).
    pub(super) width: Option<Px<Doc>>,
    /// The letter of the paragraph's drop cap. The segments then hold the
    /// text after it (`features/ambre-spec-prose-drop-caps.md`).
    pub(super) cap: Option<super::drop_cap::Cap>,
    /// The numbers of the footnote calls, in text order (`PROSE-UI-649`).
    pub(super) numbers: Vec<super::calls::PlacedNumber>,
    /// The text and the marks of the document, when a cross reference makes
    /// them differ from what the glyphs were shaped from.
    pub(super) stored: Option<Box<super::drawn_refs::Stored>>,
}

impl ParleyRunData {
    /// The width the text was broken to, when pagination shaped it.
    pub(crate) fn width(&self) -> Option<Px<Doc>> {
        self.width
    }

    /// How many shaped stretches the run holds: one for a run shaped whole,
    /// or shaped again from its first line to its end.
    #[must_use]
    pub fn segment_count(&self) -> Len<RunSegment> {
        self.segments.len()
    }

    /// How many lines the run keeps of the layouts `previous` does not hold:
    /// the lines an edit shaped.
    #[cfg(test)]
    pub(crate) fn fresh_lines(&self, previous: &Self) -> usize {
        self.segments
            .iter()
            .filter(|segment| {
                !previous
                    .segments
                    .iter()
                    .any(|old| Arc::ptr_eq(&old.layout, &segment.layout))
            })
            .map(|segment| segment.lines.to_usize())
            .sum()
    }

    /// Number the lines across the segments, and sum their heights.
    /// The byte line `line` starts at, in the run's text.
    pub(crate) fn line_start(&self, line: Pos<RunLine>) -> Option<Pos<Byte>> {
        let at = self.lines.get(line)?;
        let segment = self.segments.get(at.segment)?;
        let start = segment.layout_line(at.local)?.text_range().start;
        Some(segment.to_run(Pos::<LocalByte>::from_usize(start)))
    }

    /// The line a byte of the text falls on, the last one past the text.
    pub(crate) fn line_at_byte(&self, byte: Pos<Byte>) -> Pos<RunLine> {
        if byte < self.letter_end() {
            return Pos::<RunLine>::ZERO;
        }
        let last = self.last_line();
        self.lines
            .iter()
            .position(|at| {
                self.segments.get(at.segment).is_some_and(|segment| {
                    segment.layout_line(at.local).is_some_and(|line| {
                        let range = Span::<LocalByte>::from_usize_range(line.text_range());
                        Span::<Byte>::new(segment.to_run(range.start), segment.to_run(range.end))
                            .contains(byte)
                    })
                })
            })
            .map_or(last, Pos::<RunLine>::from_usize)
    }

    /// The last line of the run, the first when it holds none.
    pub(super) fn last_line(&self) -> Pos<RunLine> {
        self.lines
            .len()
            .as_end()
            .prev()
            .unwrap_or(Pos::<RunLine>::ZERO)
    }

    /// The marks of the code point before `offset`, its range aside. Text
    /// typed at `offset` takes them, since each expands after its range
    /// (`ambre-spec-prose-schema.md section 3`).
    #[must_use]
    pub fn marks_before(&self, offset: Pos<RunChar>) -> MarkedSpan {
        let Some(previous) = offset.checked_sub(Len::<RunChar>::ONE) else {
            return MarkedSpan::default();
        };
        let byte = self.byte_of(previous);
        self.marks
            .iter()
            .find(|span| span.start <= byte && byte < span.end)
            .map(|span| MarkedSpan {
                // Text typed after a call is no call, nor a reference.
                call: None,
                reference: None,
                ..span.clone()
            })
            .unwrap_or_default()
    }

    /// The marked spans of [`Self::text`], in its bytes.
    #[must_use]
    pub fn marks(&self) -> &[MarkedSpan] {
        self.stored
            .as_ref()
            .map_or(&self.marks, |stored| &stored.marks)
    }

    /// The marked spans the glyphs were shaped with, in the bytes of
    /// [`Self::drawn_text`].
    pub(crate) fn drawn_marks(&self) -> &[MarkedSpan] {
        &self.marks
    }

    /// The style the text was shaped in, when the shaper recorded it.
    #[must_use]
    pub fn style(&self) -> Option<&EffectiveStyle> {
        self.style.as_ref()
    }

    /// The text of the block, as the document holds it.
    #[must_use]
    pub fn text(&self) -> &str {
        self.stored
            .as_ref()
            .map_or(&self.text, |stored| &stored.text)
    }

    /// The text the glyphs were shaped from: a cross reference reads as what
    /// it shows (`PROSE-UI-686`).
    #[must_use]
    pub fn drawn_text(&self) -> &str {
        &self.text
    }

    /// How far the text sits from the left of the content box.
    #[must_use]
    pub fn indent(&self) -> Px<Doc> {
        self.indent
    }

    /// The height the shaped text takes.
    #[must_use]
    pub fn height(&self) -> Px<Doc> {
        self.height
    }

    /// The widest line, its trailing spaces counted.
    #[must_use]
    pub fn full_width(&self) -> Px<Doc> {
        Px::<Doc>::new(
            self.lines()
                .map(|(line, _)| line.metrics().advance)
                .fold(0.0, f32::max),
        )
    }

    /// Every line, in order, with the vertical shift that moves its glyphs
    /// from where its segment put them to where the run draws them.
    pub fn lines(&self) -> impl Iterator<Item = (parley::Line<'_, ParleyBrush>, Px<Doc>)> + '_ {
        self.lines
            .positions()
            .into_iter()
            .filter_map(|index| self.line(index))
    }

    /// Line `index`, with its vertical shift.
    #[must_use]
    pub fn line(&self, index: Pos<RunLine>) -> Option<(parley::Line<'_, ParleyBrush>, Px<Doc>)> {
        let at = self.lines.get(index)?;
        let line = self.segments.get(at.segment)?.layout_line(at.local)?;
        Some((line, at.shift))
    }

    /// The text line `index`'s layout was built from, as far as the run
    /// still holds it (`PDF-005`).
    ///
    /// A segment's layout counts its own bytes. Its kept lines read the
    /// run's text moved by the segment's offset, so the run's text serves
    /// once that offset is applied.
    #[must_use]
    pub fn line_text(&self, index: Pos<RunLine>) -> Option<LayoutText<'_>> {
        let at = self.lines.get(index)?;
        let segment = self.segments.get(at.segment)?;
        let (run, local) = (segment.start.to_usize(), segment.local_start.to_usize());
        let text = self.text.get(run.saturating_sub(local)..)?;
        Some(LayoutText::from_byte(
            text,
            Pos::<Byte>::from_usize(local.saturating_sub(run)),
        ))
    }

    /// How many code points the run holds.
    #[must_use]
    pub fn len(&self) -> Len<RunChar> {
        self.char_starts.len().saturating_sub(Len::<RunChar>::ONE)
    }

    /// Whether the run holds no text.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len().is_zero()
    }

    /// The top of each line, relative to the top of the run, the run's height
    /// last.
    #[must_use]
    pub fn line_tops(&self) -> Vec<Px<Doc>> {
        let mut tops: Vec<Px<Doc>> = self.lines.iter().map(|at| at.top).collect();

        tops.push(self.height);
        tops
    }

    /// The boxes a code-point range covers, one per line it crosses. Empty
    /// for an empty range.
    #[must_use]
    pub fn range_boxes(&self, span: Span<RunChar>) -> Vec<BoundingBox> {
        if span.is_empty() {
            return Vec::new();
        }
        let (mut from, to) = (self.byte_of(span.start), self.byte_of(span.end));
        let mut boxes = Vec::new();
        // The letter of a drop cap is selected in a box of its own
        // (`PROSE-UI-446`).
        if let Some(cap) = self.cap.as_ref().filter(|cap| from < cap.end) {
            let ends = (from.to_usize(), to.min(cap.end).to_usize());
            let anchor = Cursor::from_byte_index(&cap.layout, ends.0, ParleyAffinity::Downstream);
            let focus = Cursor::from_byte_index(&cap.layout, ends.1, ParleyAffinity::Upstream);
            for (rect, _) in Selection::new(anchor, focus).geometry(&cap.layout) {
                boxes.push(cap.placed(rect));
            }
            from = cap.end;
        }
        for (index, segment) in self.segments.iter_enumerated() {
            let segment_end = self.segment_end(index);
            let local_from = from.max(segment.start);
            let local_to = to.min(segment_end);
            if local_from >= local_to {
                continue;
            }
            let anchor = Cursor::from_byte_index(
                &segment.layout,
                segment.to_local(local_from).to_usize(),
                ParleyAffinity::Downstream,
            );
            let focus = Cursor::from_byte_index(
                &segment.layout,
                segment.to_local(local_to).to_usize(),
                ParleyAffinity::Upstream,
            );
            for (rect, _) in Selection::new(anchor, focus).geometry(&segment.layout) {
                if let Some(line) = self.line_under(index, &rect) {
                    boxes.push(shifted(rect, line.shift));
                }
            }
        }
        boxes
    }

    /// How many lines the run is broken into, never fewer than one.
    #[must_use]
    pub fn line_count(&self) -> Len<RunLine> {
        self.lines.len().max(Len::<RunLine>::ONE)
    }

    /// The segment a caret falls in, and the caret there. A byte where one
    /// segment ends and the next starts is the end of the first upstream,
    /// and the start of the second downstream.
    pub(super) fn cursor(
        &self,
        offset: Pos<RunChar>,
        affinity: Affinity,
    ) -> (Pos<RunSegment>, Cursor) {
        let upstream = affinity == Affinity::Upstream;
        let byte = self.byte_of(offset);
        let after = self
            .segments
            .as_slice()
            .partition_point(|segment| segment.start <= byte);
        let mut index = Pos::<RunSegment>::from_usize(after.saturating_sub(1));
        let starts_here = self.segments.get(index).is_some_and(|s| s.start == byte);
        if let Some(before) = index.prev().filter(|_| upstream && starts_here) {
            index = before;
        }
        // `segments` is never empty, so the first one always answers. The
        // default caret only stands in for a run built without one.
        let Some(segment) = self
            .segments
            .get(index)
            .or_else(|| self.segments.get(Pos::<RunSegment>::ZERO))
        else {
            return (Pos::<RunSegment>::ZERO, Cursor::default());
        };
        let local = segment.to_local(byte);
        (
            index,
            Cursor::from_byte_index(&segment.layout, local.to_usize(), affinity.to_parley()),
        )
    }

    /// The byte segment `index` stops at: where the next one starts, or the
    /// end of the text.
    fn segment_end(&self, index: Pos<RunSegment>) -> Pos<Byte> {
        self.segments
            .get(index.next())
            .map_or(Len::<Byte>::of(self.text.len()).as_end(), |next| next.start)
    }

    /// The run's line that a box of segment `index` sits on. The middle of
    /// the box picks it, among the lines the run keeps of that segment.
    pub(super) fn line_under(&self, index: Pos<RunSegment>, rect: &BoundingBox) -> Option<LineAt> {
        let segment = self.segments.get(index)?;
        let middle = ((rect.y0 + rect.y1) / 2.0) as f32;
        let kept =
            Span::<LocalLine>::from_len(segment.skip, segment.lines.max(Len::<LocalLine>::ONE));
        let local = kept
            .into_iter()
            .find(|&local| {
                segment
                    .layout_line(local)
                    .is_some_and(|line| middle < line.metrics().block_max_coord)
            })
            .or(kept.last())?;
        let below = local.len_from(segment.skip).as_axis();
        self.lines.get(segment.first_line + below).copied()
    }

    /// Segment of line `index`, and `y` moved into its coordinates and held
    /// inside that line.
    pub(super) fn on_line(&self, index: Pos<RunLine>, y: Px<Doc>) -> Option<(&Segment, Px<Doc>)> {
        let last = self.lines.len().last()?;
        let at = self.lines.get(index.min(last))?;
        let segment = self.segments.get(at.segment)?;
        let metrics = *segment.layout_line(at.local)?.metrics();
        let local = y - at.shift;
        let low = Px::<Doc>::new(metrics.block_min_coord);
        let high = Px::<Doc>::new((metrics.block_max_coord - 0.01).max(metrics.block_min_coord));
        Some((segment, local.clamp(low, high)))
    }

    /// The byte a code point of the run starts at, the text's length past
    /// the end.
    pub(crate) fn byte_of(&self, offset: Pos<RunChar>) -> Pos<Byte> {
        let last = self.char_starts.iter().last().copied().unwrap_or_default();
        self.char_starts.get(offset).copied().unwrap_or(last)
    }

    /// The code point a byte of the run's text falls in, held to the end.
    pub(crate) fn offset_of_byte(&self, byte: Pos<Byte>) -> Pos<RunChar> {
        let at = self
            .char_starts
            .as_slice()
            .partition_point(|start| *start < byte);
        Pos::<RunChar>::from_usize(at).min(self.len().as_end())
    }
}

/// A box moved down by `shift`.
pub(super) fn shifted(mut rect: BoundingBox, shift: Px<Doc>) -> BoundingBox {
    rect.y0 += f64::from(shift.get());
    rect.y1 += f64::from(shift.get());
    rect
}

impl fmt::Debug for ParleyRunData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ParleyRunData")
            .field("lines", &self.lines.len())
            .field("segments", &self.segments.len())
            .field("height", &self.height)
            .field("chars", &self.len())
            .finish()
    }
}

/// A shaped run, shared between the side that shaped it and the side that
/// draws it.
///
/// Both threads share one heap, so the hand-over is a reference count and not
/// a copy. Two runs are equal when they are one shape. A block that was not
/// shaped again keeps its run, and the view keeps what it built from it.
#[derive(Clone, Debug)]
pub struct ShapedRun(Arc<ParleyRunData>);

impl ShapedRun {
    /// The run of `text` as `layout` shaped it, `indent` from the left of
    /// the content box.
    #[must_use]
    pub fn new(text: &str, layout: Layout<ParleyBrush>, indent: Px<Doc>) -> Self {
        Self(Arc::new(ParleyRunData::new(text, layout, indent)))
    }

    /// The same, recording the style the text was shaped in.
    #[must_use]
    pub fn styled(text: &str, layout: Layout<ParleyBrush>, style: &EffectiveStyle) -> Self {
        let mut data = ParleyRunData::new(text, layout, style.indent_left);
        data.style = Some(style.clone());
        Self(Arc::new(data))
    }

    /// The same, recording the spans shaped bold or italic as well.
    #[must_use]
    pub fn marked(
        text: &str,
        layout: Layout<ParleyBrush>,
        style: &EffectiveStyle,
        marks: &[MarkedSpan],
    ) -> Self {
        let mut data = ParleyRunData::new(text, layout, style.indent_left);
        data.style = Some(style.clone());
        data.marks = marks.to_vec();
        Self(Arc::new(data))
    }

    /// A run over data the measurer assembled.
    pub(crate) fn from_data(data: ParleyRunData) -> Self {
        Self(Arc::new(data))
    }

    /// The shaped data.
    #[must_use]
    pub fn data(&self) -> &ParleyRunData {
        &self.0
    }

    /// Whether `other` is this very shape, not one shaped again.
    #[must_use]
    pub fn is_same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl PartialEq for ShapedRun {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// What a cell stores about its own look (`ambre-spec-prose-schema.md
/// section 3`), in pixels and packed colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellStyle {
    /// The fill. None leaves the sheet showing.
    pub fill: Option<Rgba>,
    /// The stored border. None draws the theme's hairline (`PROSE-UI-181`).
    pub border: Option<CellBorderPx>,
    /// The inset on each of the four sides.
    pub padding: Px<Doc>,
    pub valign: crate::message::VAlign,
}

impl Default for CellStyle {
    fn default() -> Self {
        Self {
            fill: None,
            border: None,
            padding: Px::<Doc>::ZERO,
            valign: crate::message::VAlign::Top,
        }
    }
}

/// The four border widths of a cell, their colour, and the pen of each.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CellBorderPx {
    pub top: Px<Doc>,
    pub bottom: Px<Doc>,
    pub left: Px<Doc>,
    pub right: Px<Doc>,

    /// None takes the theme's border colour.
    pub color: Option<Rgba>,
    /// The line and the colour of the top, bottom, left and right edges
    /// (`PROSE-UI-484`).
    pub pens: [EdgePen; 4],
}

/// The line one edge draws, and its own colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EdgePen {
    pub line: ambre_core::BorderLine,
    /// None takes the colour of the cell, then the theme's.
    pub colour: Option<Rgba>,
}

impl CellBorderPx {
    /// How far the text stands in from the cell's left: past its left edge
    /// (`PROSE-IO-171`).
    #[must_use]
    pub fn inset_left(&self) -> Px<Doc> {
        self.left
    }

    /// How much the edges narrow the room of the text, as Word sets a cell's
    /// lines (`PROSE-IO-171`). The left edge counts whole, the right one half.
    #[must_use]
    pub fn narrowing(&self) -> Px<Doc> {
        self.left + self.right * 0.5
    }
}

// `PROSE-UI-113`: the run crosses from the thread that shapes to the thread
// that draws. A field bound to one thread or to a device fails this build.
const _: () = {
    const fn crosses<T: Send + Sync + 'static>() {}
    crosses::<ShapedRun>();
    crosses::<ParleyRunData>();
    crosses::<ShapedLayout>();
    crosses::<TableShape>();
};

/// The tests of the run module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "run_tests.rs"]
mod tests;
