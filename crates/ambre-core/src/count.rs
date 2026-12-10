//! A count: how many things of one kind, held at the top rather than
//! wrapping.
//!
//! A count is not an index, and not a [`crate::index::Len`]. It addresses nothing, it only goes up, and it is
//! read or printed. A record that keeps several counts side by side gives
//! each its own marker, so one cannot be added into another:
//!
//! ```compile_fail
//! use ambre_core::{Count, CountKind};
//! enum Apples {}
//! impl ambre_core::NarrowCount for Apples {
//!     const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("AppleCount");
//! }
//! enum Pears {}
//! impl ambre_core::NarrowCount for Pears {
//!     const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("PearCount");
//! }
//! let _ = Count::<Apples>::ZERO.plus(Count::<Pears>::ZERO);
//! ```
//!
//! The marker picks the width of the count, [`CountKind::Repr`]: a `u32`
//! for most counts, a `u64` for one that runs past 32 bits. Serde writes the
//! bare number at that width, so a record keeps its wire bytes.

use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::index::{Axis, Len};
use crate::span::StoredAsI64;

mod sealed {
    /// Closes [`super::CountRepr`]: a count is a `u32` or a `u64`.
    pub trait Sealed {}
}

/// The number a count holds. Sealed: a `u32` or a `u64`.
pub trait CountRepr:
    sealed::Sealed
    + Copy
    + Ord
    + Hash
    + fmt::Debug
    + fmt::Display
    + Serialize
    + DeserializeOwned
    + 'static
{
    /// Nothing counted.
    const ZERO: Self;

    /// The number `n`, held at the top of the width.
    fn saturating_from_u64(n: u64) -> Self;

    /// The number `len`, held at the top of the width.
    fn saturating_from_usize(len: usize) -> Self;
}

impl sealed::Sealed for u32 {}
impl CountRepr for u32 {
    const ZERO: Self = 0;

    fn saturating_from_u64(n: u64) -> Self {
        Self::try_from(n).unwrap_or(Self::MAX)
    }

    fn saturating_from_usize(len: usize) -> Self {
        Self::try_from(len).unwrap_or(Self::MAX)
    }
}

impl sealed::Sealed for u64 {}
impl CountRepr for u64 {
    const ZERO: Self = 0;

    fn saturating_from_u64(n: u64) -> Self {
        n
    }

    fn saturating_from_usize(len: usize) -> Self {
        Self::try_from(len).unwrap_or(Self::MAX)
    }
}

/// The marker of one kind of count.
///
/// The marker is an uninhabited type: it names what is counted and holds no
/// value. The trait is open, because the counts live in the crates that
/// count them.
pub trait CountKind: 'static {
    /// The number a count of this kind holds, and the width serde writes.
    type Repr: CountRepr;

    /// The name `Debug` prints, as the hand-written type printed its own.
    const NAME: crate::StaticKey<crate::DebugNames>;
}

/// A kind of count whose number fits in 32 bits. Only a byte size or a total
/// past four billion needs more. The marker names itself, and this module
/// gives it its width once, so no marker spells a `u32`.
pub trait NarrowCount: 'static {
    /// The name `Debug` prints, as the hand-written type printed its own.
    const NAME: crate::StaticKey<crate::DebugNames>;
}

impl<K: NarrowCount> CountKind for K {
    type Repr = u32;
    const NAME: crate::StaticKey<crate::DebugNames> = <K as NarrowCount>::NAME;
}

/// A count of `K` that a count of `J` gives one for one: each thing `J`
/// counted is one thing of `K`. The two count at one width.
///
/// A capability that each pair opts in to. A count of messages gives a count
/// of unread messages. A count of apples gives no count of pears.
///
/// ```compile_fail
/// use ambre_core::{Count, CountKind};
/// enum Apples {}
/// impl ambre_core::NarrowCount for Apples {
///     const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("AppleCount");
/// }
/// enum Pears {}
/// impl ambre_core::NarrowCount for Pears {
///     const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("PearCount");
/// }
/// let _ = Count::<Pears>::recount(Count::<Apples>::ZERO);
/// ```
///
/// The same recount compiles once the pair opts in:
///
/// ```
/// use ambre_core::{Recounts, Count, CountKind};
/// enum Apples {}
/// impl ambre_core::NarrowCount for Apples {
///     const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("AppleCount");
/// }
/// enum Pears {}
/// impl ambre_core::NarrowCount for Pears {
///     const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("PearCount");
/// }
/// impl Recounts<Apples> for Pears {}
/// assert_eq!(Count::<Pears>::recount(Count::<Apples>::new(3)).get(), 3);
/// ```
pub trait Recounts<J: CountKind>: CountKind<Repr = J::Repr> {}

/// A count a sum is divided by, for an average.
///
/// A capability that a 64-bit kind opts in to: the division reads the count
/// as an `f64`, which holds every count below 2^53 exactly. A count that is
/// never a divisor has no `as_f64`.
///
/// ```compile_fail,E0599
/// use ambre_core::{Count, CountKind};
/// enum Rows {}
/// impl CountKind for Rows {
///     type Repr = u64;
///     const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("RowCount");
/// }
/// let _ = Count::<Rows>::new(3).as_f64();
/// ```
pub trait Divisor: CountKind<Repr = u64> {}

/// A 64-bit count that a store keeps in a signed 64-bit column, through
/// [`StoredAsI64`].
///
/// A capability that each kind opts in to, so a count that never reaches a
/// store has no store spelling.
pub trait CountColumn: CountKind<Repr = u64> {}

/// A 64-bit count that an index of [`IndexedAs::Axis`] reads as a length:
/// a size in bytes that a buffer is sliced or reserved by.
///
/// A capability that each kind opts in to. The count is 64 bits wide and a
/// [`Len`] is 32, so [`Count::saturating_len`] holds a count past `u32::MAX`
/// at `u32::MAX` and never truncates it. A count that indexes nothing has no
/// length:
///
/// ```compile_fail,E0599
/// use ambre_core::{Count, CountKind};
/// enum Rows {}
/// impl CountKind for Rows {
///     type Repr = u64;
///     const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("RowCount");
/// }
/// let _ = Count::<Rows>::new(3).saturating_len();
/// ```
pub trait IndexedAs: CountKind<Repr = u64> {
    /// The axis whose length the count reads as.
    type Axis: Axis;
}

/// A running count of the things `K` names, held at the top rather than
/// wrapping.
///
/// `R` is always `K::Repr`, which the default fills in: write `Count<K>`.
/// The parameter exists so that the arithmetic of each width is a `const
/// fn`. rustc refuses two inherent impls told apart by an associated type
/// alone (rust-lang/rust#20400), and accepts two told apart by a parameter.
/// The field still names `K::Repr`, the representation the primitive gate
/// reads.
///
/// Serde sees the bare number, so a record keeps its wire bytes.
pub struct Count<K: CountKind<Repr = R>, R: CountRepr = <K as CountKind>::Repr> {
    raw: <K as CountKind>::Repr,
    kind: PhantomData<fn() -> (K, R)>,
}

impl<K: CountKind> Count<K> {
    /// Nothing counted.
    pub const ZERO: Self = Self::new(K::Repr::ZERO);

    /// A count of `n`.
    #[must_use]
    pub const fn new(n: K::Repr) -> Self {
        Self {
            raw: n,
            kind: PhantomData,
        }
    }

    /// The count itself.
    #[must_use]
    pub const fn get(self) -> K::Repr {
        self.raw
    }

    /// A count of `len` things, held at the top of the width.
    #[must_use]
    pub fn of(len: usize) -> Self {
        Self::new(K::Repr::saturating_from_usize(len))
    }

    /// A count of `n` things, held at the top of the width. For the gap
    /// between two numbers of a series.
    pub(crate) fn saturating_from_u64(n: u64) -> Self {
        Self::new(K::Repr::saturating_from_u64(n))
    }

    /// The things a count of `J` counted, each one counted again as `K`.
    #[must_use]
    pub const fn recount<J: CountKind>(other: Count<J>) -> Self
    where
        K: Recounts<J>,
    {
        Self::new(other.raw)
    }
}

impl<K: CountKind<Repr = u32>> Count<K, u32> {
    /// Whether nothing was counted.
    #[must_use]
    pub const fn is_zero(self) -> bool {
        self.raw == 0
    }

    /// The count one more, held at the top.
    #[must_use]
    pub const fn incremented(self) -> Self {
        Self::new(self.raw.saturating_add(1))
    }

    /// The two counts together, held at the top.
    #[must_use]
    pub const fn plus(self, other: Self) -> Self {
        Self::new(self.raw.saturating_add(other.raw))
    }

    /// What is left of this count past `other`, held at zero.
    #[must_use]
    pub const fn minus(self, other: Self) -> Self {
        Self::new(self.raw.saturating_sub(other.raw))
    }
}

impl<K: CountKind<Repr = u64>> Count<K, u64> {
    /// Whether nothing was counted.
    #[must_use]
    pub const fn is_zero(self) -> bool {
        self.raw == 0
    }

    /// The count one more, held at the top.
    #[must_use]
    pub const fn incremented(self) -> Self {
        Self::new(self.raw.saturating_add(1))
    }

    /// The two counts together, held at the top.
    #[must_use]
    pub const fn plus(self, other: Self) -> Self {
        Self::new(self.raw.saturating_add(other.raw))
    }

    /// What is left of this count past `other`, held at zero.
    #[must_use]
    pub const fn minus(self, other: Self) -> Self {
        Self::new(self.raw.saturating_sub(other.raw))
    }
}

/// The counts together, held at the top, as [`Count::plus`] adds two.
impl<K: CountKind<Repr = u32>> std::iter::Sum for Count<K, u32> {
    fn sum<I: Iterator<Item = Self>>(counts: I) -> Self {
        counts.fold(Self::ZERO, Self::plus)
    }
}

/// The counts together, held at the top, as [`Count::plus`] adds two.
impl<K: CountKind<Repr = u64>> std::iter::Sum for Count<K, u64> {
    fn sum<I: Iterator<Item = Self>>(counts: I) -> Self {
        counts.fold(Self::ZERO, Self::plus)
    }
}

impl<K: Divisor> Count<K, u64> {
    /// The count as the divisor of a sum, for an average. A count past 2^53
    /// rounds to the nearest `f64`.
    #[must_use]
    pub const fn as_f64(self) -> f64 {
        self.raw as f64
    }
}

impl<K: IndexedAs> Count<K, u64> {
    /// The count as a length on its axis, held at `u32::MAX`, the top of a
    /// [`Len`]. A count past it saturates and is never truncated: a buffer
    /// that long is past every bound the workspace reserves or slices by.
    #[must_use]
    pub fn saturating_len(self) -> Len<K::Axis> {
        Len::new(u32::try_from(self.raw).unwrap_or(u32::MAX))
    }
}

/// The count as a signed 64-bit column holds it. A count past `i64::MAX`
/// saturates, and a negative column, which no `COUNT` returns, reads as
/// zero.
impl<K: CountColumn> StoredAsI64 for Count<K, u64> {
    fn stored_count(self) -> u64 {
        self.raw
    }

    fn from_stored_count(count: u64) -> Self {
        Self::new(count)
    }
}

// By hand, every impl below: a derive would bound the marker, which has no
// value to clone, compare or hash.

impl<K: CountKind> Clone for Count<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K: CountKind> Copy for Count<K> {}

impl<K: CountKind> PartialEq for Count<K> {
    fn eq(&self, other: &Self) -> bool {
        self.raw == other.raw
    }
}

impl<K: CountKind> Eq for Count<K> {}

impl<K: CountKind> PartialOrd for Count<K> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<K: CountKind> Ord for Count<K> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.raw.cmp(&other.raw)
    }
}

impl<K: CountKind> Hash for Count<K> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.raw.hash(state);
    }
}

impl<K: CountKind> Default for Count<K> {
    fn default() -> Self {
        Self::ZERO
    }
}

/// `NAME(n)`, as the derived `Debug` of the hand-written type printed it.
impl<K: CountKind> fmt::Debug for Count<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple(K::NAME.as_str()).field(&self.raw).finish()
    }
}

/// The bare number.
impl<K: CountKind> fmt::Display for Count<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.raw, f)
    }
}

/// The bare number, at the width of the marker.
impl<K: CountKind> Serialize for Count<K> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.raw.serialize(serializer)
    }
}

impl<'de, K: CountKind> Deserialize<'de> for Count<K> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        K::Repr::deserialize(deserializer).map(Self::new)
    }
}

/// How many elements a selection, a board or an import holds.
pub enum Elements {}

impl NarrowCount for Elements {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("ElementCount");
}

/// How many cells a selection or a sheet holds of some kind. A sheet's cells
/// run past 32 bits, rows times columns, so the count is 64 bits wide.
pub enum Cells {}

impl CountKind for Cells {
    type Repr = u64;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("CellCount");
}

/// An aggregate divides a sum of cells by their count.
impl Divisor for Cells {}

/// The unit tests of this module.
#[cfg(test)]
#[path = "count_tests.rs"]
mod tests;
