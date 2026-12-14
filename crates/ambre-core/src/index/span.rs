//! A half-open run of positions on an axis, and its walk.

use super::*;

/// A run of positions on the axis `A`.
///
/// Half-open: it holds `start` and stops before `end`. A span whose end is
/// not past its start is empty.
#[derive(PartialEq, Eq)]
pub struct Span<A: Axis> {
    /// The first position of the span.
    pub start: Pos<A>,
    /// The first position past the span.
    pub end: Pos<A>,
}

impl<A: Axis> Span<A> {
    /// The span from `start` up to, and without, `end`.
    pub const fn new(start: Pos<A>, end: Pos<A>) -> Self {
        Self { start, end }
    }

    /// The span of `len` positions from `start`.
    pub const fn from_len(start: Pos<A>, len: Len<A>) -> Self {
        Self::new(start, Pos::new(start.raw.saturating_add(len.raw)))
    }

    /// The number of positions the span holds.
    pub const fn len(self) -> Len<A> {
        self.end.len_from(self.start)
    }

    /// Whether the span holds no position.
    pub const fn is_empty(self) -> bool {
        self.end.raw <= self.start.raw
    }

    /// Whether the span holds `pos`.
    pub const fn contains(self, pos: Pos<A>) -> bool {
        self.start.raw <= pos.raw && pos.raw < self.end.raw
    }

    /// The span of the slice indices `range`, saturating at the end of the
    /// axis: for the range a foreign API hands back.
    pub fn from_usize_range(range: Range<usize>) -> Self {
        Self::new(Pos::from_usize(range.start), Pos::from_usize(range.end))
    }

    /// The span as slice indices, saturating at `usize::MAX`: for the call
    /// into a foreign API that takes a range.
    pub fn to_usize_range(self) -> Range<usize> {
        self.start.to_usize()..self.end.to_usize()
    }

    /// The last position the span holds, `None` when it is empty.
    pub const fn last(self) -> Option<Pos<A>> {
        if self.is_empty() {
            None
        } else {
            self.end.prev()
        }
    }

    /// The same span on the axis `B`, which counts what this axis counts
    /// under the condition the [`MapsTo`] impl states.
    pub const fn as_axis<B: Axis>(self) -> Span<B>
    where
        A: MapsTo<B>,
    {
        Span::new(self.start.as_axis(), self.end.as_axis())
    }

    /// The first position of the span where `pred` holds, or `end` when it
    /// holds at none. `pred` is monotone over the span: once it holds, it
    /// holds at every later position. The search halves the span at each
    /// step, so it reads `pred` a logarithmic number of times.
    pub fn first_where(self, pred: impl Fn(Pos<A>) -> bool) -> Pos<A> {
        let (mut low, mut high) = (self.start.raw, self.end.raw.max(self.start.raw));
        while low < high {
            let mid = low + (high - low) / 2;
            if pred(Pos::new(mid)) {
                high = mid;
            } else {
                low = mid + 1;
            }
        }
        Pos::new(low)
    }
}

impl<A: Axis> IntoIterator for Span<A> {
    type Item = Pos<A>;
    type IntoIter = std::iter::Map<Range<u32>, fn(u32) -> Pos<A>>;

    fn into_iter(self) -> Self::IntoIter {
        (self.start.raw..self.end.raw).map(Pos::new as fn(u32) -> Pos<A>)
    }
}
