//! A number of positions on an axis.

use super::*;

/// A number of positions on the axis `A`: the extent of a run in its index
/// space.
///
/// The name is `Len`, never `Length`: a length is geometric, as `Px<S>` and
/// `PrintLength<U>` measure it. A len addresses positions; a count of things
/// that addresses nothing is a `Count<K>`.
#[derive(PartialEq, Eq)]
pub struct Len<A: Axis> {
    pub(super) raw: u32,
    axis: PhantomData<fn() -> A>,
}

impl<A: Axis> Len<A> {
    /// No position.
    pub const ZERO: Self = Self::new(0);
    /// One position.
    pub const ONE: Self = Self::new(1);

    /// Wraps a len.
    pub const fn new(value: u32) -> Self {
        Self {
            raw: value,
            axis: PhantomData,
        }
    }

    /// The len, for the call into a foreign API.
    pub const fn get(self) -> u32 {
        self.raw
    }

    /// Whether the len is zero.
    pub const fn is_zero(self) -> bool {
        self.raw == 0
    }

    /// This len less `other`, clamped to zero.
    #[must_use]
    pub const fn saturating_sub(self, other: Self) -> Self {
        Self::new(self.raw.saturating_sub(other.raw))
    }

    /// The len of a slice of `len` items, saturating past the axis.
    pub fn of(len: usize) -> Self {
        Self::new(u32::try_from(len).unwrap_or(u32::MAX))
    }

    /// The len as a `usize`, saturating at `usize::MAX`: for the call into
    /// a foreign API that takes a length.
    pub fn to_usize(self) -> usize {
        usize::try_from(self.raw).unwrap_or(usize::MAX)
    }

    /// The position this len reaches from the start of the axis: the first
    /// position past `len` items.
    pub const fn as_end(self) -> Pos<A> {
        Pos::new(self.raw)
    }

    /// The number of positions from the first up to and with `last`.
    pub const fn through(last: Pos<A>) -> Self {
        last.next().len_from(Pos::ZERO)
    }

    /// The last of this many positions, `None` for none.
    pub const fn last(self) -> Option<Pos<A>> {
        self.as_end().prev()
    }

    /// Every position of this many, from the first.
    pub const fn span(self) -> Span<A> {
        Span::new(Pos::ZERO, self.as_end())
    }

    /// The same len on the axis `B`, which counts what this axis counts
    /// under the condition the [`MeasuresAs`] impl states.
    pub const fn as_axis<B: Axis>(self) -> Len<B>
    where
        A: MeasuresAs<B>,
    {
        Len::new(self.raw)
    }
}
