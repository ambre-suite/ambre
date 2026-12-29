//! The hit test, the caret boxes and the caret motion over one shaped run
//! (`features/ambre-spec-prose-selection.md section 2`).

use super::run::{Affinity, LineEdge, LocalByte, ParleyRunData, RunChar, RunLine, shifted};
use ambre_core::index::{Len, Pos, Span};
use ambre_core::{Byte, Doc, Point, Px, StepDirection};
use ambre_draw::BoundingBox;
use parley::{Cursor, Selection};
use unicode_segmentation::UnicodeSegmentation;

/// Where one step by word stops: the start of the word before `at`, or the end
/// of the word after it. The spaces and the punctuation between go with the
/// word. `None` at the edge of the text. The arrow and the deletion of a word
/// both read it (`PROSE-UI-576`, `PROSE-UI-740`).
#[must_use]
pub fn word_stop(text: &str, at: Pos<Byte>, direction: StepDirection) -> Option<Pos<Byte>> {
    let (head, tail) = text.split_at_checked(at.to_usize())?;
    let is_word = |(_, word): &(usize, &str)| word.chars().any(char::is_alphanumeric);
    match direction {
        StepDirection::Backward if head.is_empty() => None,
        StepDirection::Backward => {
            let mut words = head.split_word_bound_indices().rev();
            let start = words.find(is_word).map_or(0, |(start, _)| start);
            Some(Pos::<Byte>::from_usize(start))
        }
        StepDirection::Forward if tail.is_empty() => None,
        StepDirection::Forward => {
            let mut words = tail.split_word_bound_indices();
            let end = words.find(is_word);
            let end = end.map_or(tail.len(), |(start, word)| start + word.len());
            Some(at + Len::<Byte>::of(end))
        }
    }
}

impl ParleyRunData {
    /// The code-point offset under a point inside the run, measured from the
    /// run's top-left corner.
    #[must_use]
    pub fn offset_at(&self, at: Point<Px<Doc>>) -> Pos<RunChar> {
        // A press on a drop cap sets the caret beside its letter
        // (`PROSE-UI-445`).
        if let Some(cap) = &self.cap
            && at.x < cap.reach
            && at.y < cap.bottom
        {
            let cursor =
                Cursor::from_point(&cap.layout, (at.x - cap.x).get(), (at.y - cap.y).get());
            return self.offset_near_byte(Pos::<Byte>::from_usize(cursor.index()));
        }
        let index = self
            .lines
            .as_slice()
            .partition_point(|line| line.top <= at.y)
            .saturating_sub(1);
        let Some((segment, local_y)) = self.on_line(Pos::<RunLine>::from_usize(index), at.y) else {
            return Pos::<RunChar>::ZERO;
        };
        let cursor = Cursor::from_point(&segment.layout, at.x.get(), local_y.get());
        self.offset_near_byte(segment.to_run(Pos::<LocalByte>::from_usize(cursor.index())))
    }

    /// Where a code-point offset sits inside the run: the caret's box.
    #[must_use]
    pub fn caret_box(&self, offset: Pos<RunChar>) -> BoundingBox {
        self.caret_box_at(offset, Affinity::Downstream)
    }

    /// Where a code-point offset sits, on the side of a wrap point the
    /// affinity names: the caret's box.
    #[must_use]
    pub fn caret_box_at(&self, offset: Pos<RunChar>, affinity: Affinity) -> BoundingBox {
        let byte = self.byte_of(offset);
        if let Some(cap) = self.cap.as_ref().filter(|cap| byte < cap.end) {
            let cursor =
                Cursor::from_byte_index(&cap.layout, byte.to_usize(), affinity.to_parley());
            return cap.placed(cursor.geometry(&cap.layout, 1.0));
        }
        let (index, cursor) = self.cursor(offset, affinity);
        let Some(segment) = self.segments.get(index) else {
            return BoundingBox::default();
        };
        let mut caret = cursor.geometry(&segment.layout, 1.0);
        let line = self.line_under(index, &caret);
        // Parley sets a line's start in its hit test and its selection, and
        // leaves it out of the caret. A line beside a drop cap starts past
        // the letter (`PROSE-FEAT-387`).
        let start = line
            .and_then(|at| segment.layout_line(at.local))
            .map_or(0.0, |line| f64::from(line.metrics().inline_min_coord));
        caret.x0 += start;
        caret.x1 += start;
        let shift = line.map_or(Px::<Doc>::ZERO, |line| line.shift);
        self.past_indent(shifted(caret, shift))
    }

    /// A caret in an empty run, moved past the first-line indent: the run
    /// has no character for the caret to stand before (`PROSE-FEAT-309`).
    fn past_indent(&self, mut caret: BoundingBox) -> BoundingBox {
        if !self.text.is_empty() {
            return caret;
        }
        let indent = self
            .line(Pos::<RunLine>::ZERO)
            .and_then(|(line, _)| {
                line.items().find_map(|item| match item {
                    ambre_draw::PositionedLayoutItem::InlineBox(b) => Some(b.x + b.width),
                    ambre_draw::PositionedLayoutItem::GlyphRun(_) => None,
                })
            })
            .unwrap_or(0.0);
        let shift = f64::from(indent) - caret.x0;
        if shift > 0.0 {
            caret.x0 += shift;
            caret.x1 += shift;
        }
        caret
    }

    /// The line a caret sits on, the first one being zero.
    #[must_use]
    pub fn line_of(&self, offset: Pos<RunChar>, affinity: Affinity) -> Pos<RunLine> {
        // The letter of a drop cap stands on the first line (`PROSE-UI-447`).
        if self.byte_of(offset) < self.letter_end() {
            return Pos::<RunLine>::ZERO;
        }
        let caret = self.caret_box_at(offset, affinity);
        let middle = Px::<Doc>::new(((caret.y0 + caret.y1) / 2.0) as f32);
        let under = self
            .lines
            .as_slice()
            .partition_point(|at| at.top <= middle)
            .saturating_sub(1);
        Pos::<RunLine>::from_usize(under).min(self.last_line())
    }

    /// The caret on line `line` nearest to `x`, and its affinity.
    #[must_use]
    pub fn at_line(&self, line: Pos<RunLine>, x: Px<Doc>) -> (Pos<RunChar>, Affinity) {
        let index = line.min(self.last_line());
        let Some(at) = self.lines.get(index) else {
            return (Pos::<RunChar>::ZERO, Affinity::Downstream);
        };
        let Some(segment) = self.segments.get(at.segment) else {
            return (Pos::<RunChar>::ZERO, Affinity::Downstream);
        };
        let Some(local) = segment.layout_line(at.local) else {
            return (Pos::<RunChar>::ZERO, Affinity::Downstream);
        };
        let metrics = local.metrics();
        let cursor = Cursor::from_point(
            &segment.layout,
            x.get(),
            (metrics.block_min_coord + metrics.block_max_coord) / 2.0,
        );
        let byte = segment.to_run(Pos::<LocalByte>::from_usize(cursor.index()));
        let (before, after) = (self.offset_before_byte(byte), self.offset_of_byte(byte));
        if before == after {
            return (before, Affinity::of(cursor.affinity()));
        }
        // Inside a reference that wraps, the side on this line answers, so a
        // caret going down or up never stays where it was (`PROSE-UI-084`).
        let near = self.offset_near_byte(byte);
        let on_line = [near, before, after].into_iter().find_map(|side| {
            [Affinity::Downstream, Affinity::Upstream]
                .into_iter()
                .find(|affinity| self.line_of(side, *affinity) == index)
                .map(|affinity| (side, affinity))
        });
        on_line.unwrap_or((near, Affinity::Downstream))
    }

    /// The start or the end of the wrapped line under a caret, and the
    /// affinity that keeps the caret on it (`PROSE-UI-159`).
    #[must_use]
    pub fn line_edge(
        &self,
        offset: Pos<RunChar>,
        affinity: Affinity,
        edge: LineEdge,
    ) -> (Pos<RunChar>, Affinity) {
        let (index, cursor) = self.cursor(offset, affinity);
        let Some(segment) = self.segments.get(index) else {
            return (offset, affinity);
        };
        let here = Selection::new(cursor, cursor);
        let moved = match edge {
            LineEdge::End => here.line_end(&segment.layout, false),
            LineEdge::Start => here.line_start(&segment.layout, false),
        };
        let focus = moved.focus();
        let at = segment.to_run(Pos::<LocalByte>::from_usize(focus.index()));
        // The first line of a paragraph with a drop cap starts before its
        // letter (`PROSE-UI-447`).
        if edge == LineEdge::Start && at == self.letter_end() {
            return (Pos::<RunChar>::ZERO, Affinity::Downstream);
        }
        let (before, after) = (self.offset_before_byte(at), self.offset_of_byte(at));
        match edge {
            _ if before == after => (before, Affinity::of(focus.affinity())),
            // The line starts or ends inside a reference: the caret stays on
            // the line, at the side of the reference it holds.
            LineEdge::Start => (after, Affinity::Upstream),
            LineEdge::End => (before, Affinity::Downstream),
        }
    }

    /// The grapheme boundary before an offset, or `None` at the start.
    #[must_use]
    pub fn grapheme_before(&self, offset: Pos<RunChar>) -> Option<Pos<RunChar>> {
        let byte = self.byte_of(offset);
        let head = self.text.get(..byte.to_usize())?;
        let (at, _) = head.grapheme_indices(true).next_back()?;
        Some(self.offset_before_byte(Pos::<Byte>::from_usize(at)))
    }

    /// The grapheme boundary after an offset, or `None` at the end.
    #[must_use]
    pub fn grapheme_after(&self, offset: Pos<RunChar>) -> Option<Pos<RunChar>> {
        let byte = self.byte_of(offset);
        let tail = self.text.get(byte.to_usize()..)?;
        let first = tail.graphemes(true).next()?;
        Some(self.offset_of_byte(byte + Len::<Byte>::of(first.len())))
    }

    /// The start of the word before an offset, or `None` at the start.
    #[must_use]
    pub fn word_before(&self, offset: Pos<RunChar>) -> Option<Pos<RunChar>> {
        let at = word_stop(&self.text, self.byte_of(offset), StepDirection::Backward)?;
        Some(self.offset_before_byte(at))
    }

    /// The end of the word after an offset, or `None` at the end.
    #[must_use]
    pub fn word_after(&self, offset: Pos<RunChar>) -> Option<Pos<RunChar>> {
        let at = word_stop(&self.text, self.byte_of(offset), StepDirection::Forward)?;
        Some(self.offset_of_byte(at))
    }

    /// The word under an offset, as a code-point range. A space or a
    /// punctuation mark is a word of its own, as a double click takes it.
    #[must_use]
    pub fn word_around(&self, offset: Pos<RunChar>) -> Span<RunChar> {
        let byte = self.byte_of(offset).to_usize();
        for (at, word) in self.text.split_word_bound_indices() {
            if byte < at + word.len() {
                return self.chars_over(Span::<Byte>::from_usize_range(at..at + word.len()));
            }
        }
        let end = self.len().as_end();
        Span::<RunChar>::new(end, end)
    }
}
