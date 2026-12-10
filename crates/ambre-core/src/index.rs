//! Index families: a position, a len, a difference and a span, one generic
//! type each over an axis marker.
//!
//! A row number, a number of rows and the gap between two rows are three
//! quantities. A bare integer lets one stand for another, and a row passed
//! where a column is expected compiles. Each type here takes the axis as its
//! parameter, so `Pos<Row>` never mixes with `Pos<Col>`. Each carries only the
//! arithmetic the domain allows (`ai/ambre-rust-style.md`, the newtype rule).
//!
//! ```
//! use ambre_core::index::{Axis, Delta, Len, Pos, Span};
//!
//! /// A line of a list.
//! #[derive(PartialEq, Eq)]
//! enum Line {}
//! impl Axis for Line {
//!     const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Line");
//! }
//!
//! let first = Pos::<Line>::new(2);
//! let last = first + Len::new(3);
//! assert_eq!(last - first, Delta::new(3));
//! assert_eq!(Span::new(first, last).into_iter().count(), 3);
//! ```
//!
//! The operators are the ones a position allows:
//!
//! | Expression | Result | On overflow |
//! | :--- | :--- | :--- |
//! | `Pos + Len` | `Pos` | saturates |
//! | `Pos - Len` | `Pos` | saturates at zero |
//! | `Pos + Delta` | `Pos` | clamps to the axis |
//! | `Pos - Pos` | `Delta` | exact, in the wider signed type |
//! | `Delta::from_len(len)` | `Delta` | exact |
//! | `pos.checked_sub(len)` | `Option<Pos>` | `None` |
//! | `Len + Len` | `Len` | saturates |
//! | `pos.checked_offset(delta)` | `Option<Pos>` | `None` |
//! | `pos.saturating_offset(delta)` | `Pos` | clamps to the axis |
//!
//! `Pos + Pos` does not compile. No type derefs to its integer. None converts
//! from it through `From`: `new` wraps it, and `get` unwraps it for the call
//! into a foreign API. Each of `Pos`, `Len` and `Delta` serialises as its
//! bare integer, the shape `#[serde(transparent)]` writes.
//!
//! Every axis is 32 bits wide. A position or a len is a `u32`, and a
//! difference is an `i64`, which holds the gap between any two positions.
//! Postcard writes a `u32` and a `usize` of one value as the same varint, and
//! JSON writes the same digits. So an axis that held a `usize` before keeps
//! its bytes on the wire and in the store, for every value a 32-bit axis
//! holds. The client is wasm32, where a `usize` is 32 bits too.
//!
//! [`IdxVec`] takes its position in `[]`, as a slice takes a `usize`. The
//! operator panics past the end, as a slice index does. The workspace forbids
//! that panic outside a test, so production code calls `get`, which returns
//! an `Option`.
//!
//! A span is half-open, and no position lies past `MAX`. So
//! `pos.through(MAX)` stops before `MAX` and leaves it out, and
//! `MAX.through(MAX)` is empty. No Ambre axis reaches its top, so no caller
//! loses a position it holds.
//!
//! The span exists because `core::iter::Step` is unstable (tracking issue
//! rust-lang/rust#73121), so a `Range` of a newtype cannot iterate. When
//! `Step` reaches stable, implement it for [`Pos`], replace [`Span`] with
//! `Range`, and delete [`Span`].
//!
//! An axis opts in to more through a capability trait:
//!
//! | Trait | What the axis gets |
//! | :--- | :--- |
//! | [`Numbered`] | the number a reader sees for a position |
//! | [`Shown`] | the `Display` of a len |
//! | [`Circular`] | [`Pos::wrapped`], a move that wraps at either end |
//! | [`MeasuresAs`] | the crossing of a len to an axis that counts the same thing |
//! | [`MapsTo`] | the crossing of a position and a span as well |

use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::iter::Sum;
use std::marker::PhantomData;
use std::ops::{Add, AddAssign, Index, IndexMut, Range, Sub, SubAssign};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::mode::StepDirection;

/// The std and serde impls of the four index types.
mod impls;
/// A list indexed by a position: [`IdxVec`].
mod vec;

pub use vec::IdxVec;

/// The marker of one axis: the rows of a sheet, the pages of a layout.
///
/// The marker is an uninhabited type: it names the axis and holds no value.
/// The trait is open, because the axes live in the crates that index them.
///
/// The marker derives `PartialEq` and `Eq`. A position, a len and a
/// difference derive their equality, since only a derive makes it structural.
/// A constant such as `Pos::<Row>::ZERO` then works as a match pattern. The
/// derive bounds the marker, and this supertrait meets that bound.
pub trait Axis: Eq + Sized + 'static {
    /// The name `Debug` prints before the kind of value: `RowCount(3)`,
    /// `RowPos(3)`. A len prints as the hand-written count type of its axis
    /// printed; a position prints the kind `Pos` after the name.
    const NAME: crate::StaticKey<crate::DebugNames>;
}

/// An axis whose positions a reader sees as numbers: a page, a slide.
///
/// The axis counts from zero, and a reader counts from one. [`Pos::number`]
/// is the one way from the position to that number.
pub trait Numbered: Axis {
    /// The number a reader sees.
    type Number;

    /// The number a reader sees for `pos`.
    fn number_of(pos: Pos<Self>) -> Self::Number;
}

/// An axis whose len a reader sees: [`Len`] of it implements `Display`
/// as the bare number.
pub trait Shown: Axis {}

/// An axis whose positions wrap: past the last comes the first.
///
/// A mention list or a match cursor wraps by design. A page, a row or a line
/// that wraps is a bug, so [`Pos::wrapped`] exists only on an axis that opts
/// in here.
pub trait Circular: Axis {}

/// An axis whose len is a len of axis `B`: the same number of things.
///
/// The impl states the condition under which the two axes count the same
/// thing. [`Len::as_axis`] then crosses from one axis to the other. A
/// position does not cross: the two axes may start at different places, as a
/// window of pages starts at some page of the document. A crossing back is
/// its own impl.
pub trait MeasuresAs<B: Axis>: Axis {}

/// An axis whose positions are the positions of axis `B`, one for one: both
/// start at the same place and count the same thing.
///
/// [`Pos::as_axis`] and [`Span::as_axis`] then cross from one axis to the
/// other, and a len crosses through [`MeasuresAs`]. A crossing back is its
/// own impl.
pub trait MapsTo<B: Axis>: MeasuresAs<B> {}

/// A position on the axis `A`: a row, a page, a code-point offset.
#[derive(PartialEq, Eq)]
pub struct Pos<A: Axis> {
    raw: u32,
    axis: PhantomData<fn() -> A>,
}

/// A number of positions on the axis `A`: the extent of a run in its index
/// space.
///
/// The name is `Len`, never `Length`: a length is geometric, as `Px<S>` and
/// `PrintLength<U>` measure it. A len addresses positions; a count of things
/// that addresses nothing is a `Count<K>`.
#[derive(PartialEq, Eq)]
pub struct Len<A: Axis> {
    raw: u32,
    axis: PhantomData<fn() -> A>,
}

/// The signed gap between two positions on the axis `A`.
#[derive(PartialEq, Eq)]
pub struct Delta<A: Axis> {
    raw: i64,
    axis: PhantomData<fn() -> A>,
}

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
    fn widen(self) -> i64 {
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

impl<A: Axis> Delta<A> {
    /// No move.
    pub const ZERO: Self = Self::new(0);

    /// Wraps a difference.
    pub const fn new(value: i64) -> Self {
        Self {
            raw: value,
            axis: PhantomData,
        }
    }

    /// The difference, for the call into a foreign API.
    pub const fn get(self) -> i64 {
        self.raw
    }

    /// The same move, in the other direction.
    #[must_use]
    pub const fn reversed(self) -> Self {
        Self::new(self.raw.saturating_neg())
    }

    /// The move of one position in `direction`.
    pub const fn step(direction: StepDirection) -> Self {
        match direction {
            StepDirection::Forward => Self::new(1),
            StepDirection::Backward => Self::new(-1),
        }
    }

    /// The forward move of `len` positions.
    pub fn from_len(len: Len<A>) -> Self {
        Self::new(i64::from(len.raw))
    }

    /// Whether the move goes back.
    pub const fn is_negative(self) -> bool {
        self.raw < 0
    }

    /// How many positions the move covers, either way, saturating past the
    /// axis.
    pub fn magnitude(self) -> Len<A> {
        Len::new(u32::try_from(self.raw.unsigned_abs()).unwrap_or(u32::MAX))
    }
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

impl<A: Axis> Add<Len<A>> for Pos<A> {
    type Output = Pos<A>;

    fn add(self, len: Len<A>) -> Pos<A> {
        Pos::new(self.raw.saturating_add(len.raw))
    }
}

impl<A: Axis> AddAssign<Len<A>> for Pos<A> {
    fn add_assign(&mut self, len: Len<A>) {
        *self = *self + len;
    }
}

impl<A: Axis> Sub<Len<A>> for Pos<A> {
    type Output = Pos<A>;

    fn sub(self, len: Len<A>) -> Pos<A> {
        self.saturating_sub(len)
    }
}

impl<A: Axis> SubAssign<Len<A>> for Pos<A> {
    fn sub_assign(&mut self, len: Len<A>) {
        *self = *self - len;
    }
}

impl<A: Axis> Add<Delta<A>> for Pos<A> {
    type Output = Pos<A>;

    fn add(self, delta: Delta<A>) -> Pos<A> {
        self.saturating_offset(delta)
    }
}

impl<A: Axis> AddAssign<Delta<A>> for Pos<A> {
    fn add_assign(&mut self, delta: Delta<A>) {
        *self = *self + delta;
    }
}

impl<A: Axis> Sub for Pos<A> {
    type Output = Delta<A>;

    fn sub(self, other: Pos<A>) -> Delta<A> {
        Delta::new(self.widen() - other.widen())
    }
}

impl<A: Axis> Add for Len<A> {
    type Output = Len<A>;

    fn add(self, other: Len<A>) -> Len<A> {
        Len::new(self.raw.saturating_add(other.raw))
    }
}

impl<A: Axis> AddAssign for Len<A> {
    fn add_assign(&mut self, other: Len<A>) {
        *self = *self + other;
    }
}

impl<A: Axis> Add for Delta<A> {
    type Output = Delta<A>;

    fn add(self, other: Delta<A>) -> Delta<A> {
        Delta::new(self.raw.saturating_add(other.raw))
    }
}

impl<A: Axis> Sum for Delta<A> {
    fn sum<I: Iterator<Item = Delta<A>>>(iter: I) -> Delta<A> {
        iter.fold(Self::ZERO, |sum, delta| sum + delta)
    }
}

impl<A: Shown> fmt::Display for Len<A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.raw.fmt(f)
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "index_tests.rs"]
mod tests;
