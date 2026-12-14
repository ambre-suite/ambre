//! A position on an axis, and the moves it allows.

use super::*;

/// A position on the axis `A`: a row, a page, a code-point offset.
#[derive(PartialEq, Eq)]
pub struct Pos<A: Axis> {
    pub(super) raw: u32,
    axis: PhantomData<fn() -> A>,
}

impl<A: Axis> Pos<A> {
    /// The first position.
    pub const ZERO: Self = Self::new(0);
    /// The last position the axis holds.
    pub const MAX: Self = Self::new(u32::MAX);

    /// Wraps a position.
    pub const fn new(value: u32) -> Self {
        Self {
            raw: value,
            axis: PhantomData,
        }
    }

    /// The position, for the call into a foreign API.
    pub const fn get(self) -> u32 {
        self.raw
    }

    /// The position past this one, saturating at [`Self::MAX`].
    #[must_use]
    pub const fn next(self) -> Self {
        Self::new(self.raw.saturating_add(1))
    }

    /// The position before this one, `None` at [`Self::ZERO`].
    pub const fn prev(self) -> Option<Self> {
        match self.raw.checked_sub(1) {
            Some(value) => Some(Self::new(value)),
            None => None,
        }
    }

    /// The position `len` before this one, `None` past the start.
    pub const fn checked_sub(self, len: Len<A>) -> Option<Self> {
        match self.raw.checked_sub(len.raw) {
            Some(value) => Some(Self::new(value)),
            None => None,
        }
    }

    /// The position `len` before this one, clamped to [`Self::ZERO`].
    #[must_use]
    pub const fn saturating_sub(self, len: Len<A>) -> Self {
        Self::new(self.raw.saturating_sub(len.raw))
    }

    /// The position `delta` away, `None` off either end of the axis.
    pub fn checked_offset(self, delta: Delta<A>) -> Option<Self> {
        let moved = self.widen().checked_add(delta.raw)?;
        u32::try_from(moved).ok().map(Self::new)
    }

    /// The position `delta` away, clamped to the axis.
    #[must_use]
    pub fn saturating_offset(self, delta: Delta<A>) -> Self {
        let moved = self.widen().saturating_add(delta.raw);
        match u32::try_from(moved) {
            Ok(value) => Self::new(value),
            Err(_) if moved < 0 => Self::ZERO,
            Err(_) => Self::MAX,
        }
    }

    /// This position, or the last of an axis of `len` positions when it lies
    /// past it. [`Self::ZERO`] when `len` is zero.
    #[must_use]
    pub const fn within(self, len: Len<A>) -> Self {
        let last = match len.last() {
            Some(last) => last,
            None => Self::ZERO,
        };
        if self.raw < last.raw { self } else { last }
    }

    /// The position halfway from this one to `end`, rounded towards this
    /// one. This position when `end` is not past it.
    #[must_use]
    pub const fn midpoint(self, end: Self) -> Self {
        Self::new(
            self.raw
                .saturating_add(end.raw.saturating_sub(self.raw) / 2),
        )
    }

    /// The number of positions from `start` up to this one, zero when
    /// `start` is not before it.
    pub const fn len_from(self, start: Self) -> Len<A> {
        Len::new(self.raw.saturating_sub(start.raw))
    }

    /// The span from this position up to and with `last`.
    ///
    /// A span stops before its end, and no position lies past
    /// [`Self::MAX`]. So `through(MAX)` holds every position up to
    /// `MAX` and leaves `MAX` out.
    pub const fn through(self, last: Self) -> Span<A> {
        Span::new(self, last.next())
    }

    /// The same position on the axis `B`, which counts what this axis
    /// counts under the condition the [`MapsTo`] impl states.
    pub const fn as_axis<B: Axis>(self) -> Pos<B>
    where
        A: MapsTo<B>,
    {
        Pos::new(self.raw)
    }

    /// The position at `index` of a slice, `None` past the axis.
    pub fn from_index(index: usize) -> Option<Self> {
        u32::try_from(index).ok().map(Self::new)
    }

    /// The index of a slice this position names, `None` past what the
    /// platform addresses.
    pub fn to_index(self) -> Option<usize> {
        usize::try_from(self.raw).ok()
    }

    /// The position at `index` of a slice, saturating at [`Self::MAX`]: for
    /// the value a foreign API hands back.
    pub fn from_usize(index: usize) -> Self {
        Self::new(u32::try_from(index).unwrap_or(u32::MAX))
    }

    /// The position as a slice index, saturating at `usize::MAX`: for the
    /// call into a foreign API that takes a `usize`.
    pub fn to_usize(self) -> usize {
        usize::try_from(self.raw).unwrap_or(usize::MAX)
    }

    /// The position in the signed type of the difference.
    pub(super) fn widen(self) -> i64 {
        i64::from(self.raw)
    }
}

impl<A: Circular> Pos<A> {
    /// The position `by` away on an axis of `len` positions, wrapping at
    /// either end. Past the last comes the first, and before the first comes
    /// the last. A position past `len` wraps as if it stood at the last one.
    /// `None` when `len` is zero, since the axis then holds no position.
    pub fn wrapped(self, by: Delta<A>, len: Len<A>) -> Option<Self> {
        if len.is_zero() {
            return None;
        }
        let at = i64::from(self.within(len).raw);
        let moved = (at + by.raw.rem_euclid(i64::from(len.raw))).rem_euclid(i64::from(len.raw));
        u32::try_from(moved).ok().map(Self::new)
    }
}

impl<A: Numbered> Pos<A> {
    /// The number a reader sees for this position.
    pub fn number(self) -> A::Number {
        A::number_of(self)
    }
}
