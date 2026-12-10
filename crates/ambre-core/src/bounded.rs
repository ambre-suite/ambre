//! A number held between two bounds.
//!
//! Every bounded number is one generic type, [`Bounded<K>`], over a marker
//! `K` that names its quantity. The marker carries the two bounds as
//! constants, since a float cannot be a const generic on stable. An opacity
//! never stands in for a fraction of a side, though both lie in `0..=1`:
//!
//! ```compile_fail
//! use ambre_core::{Bounded, Opacity, UnitFraction};
//! let _: Bounded<Opacity> = Bounded::<UnitFraction>::MAX;
//! ```
//!
//! A value enters through [`Bounded::new`] or [`Bounded::try_new`] alone. A
//! decode goes through the same check. A value outside the bounds, NaN
//! included, is refused with an [`OutOfRange`]. The wire form is the bare
//! number.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

use crate::space::Board;
use crate::unit::Px;

mod sealed {
    /// Closes [`super::BoundedRepr`]: a bounded number is an `f32`, an `f64`,
    /// a `u8`, a `u16`, an `i16` or a `u32`.
    pub trait Sealed {}
}

/// The number a bounded value holds. Sealed: an `f32`, an `f64`, a `u8`, a
/// `u16`, an `i16` or a `u32`. A float refuses NaN, which lies outside every
/// pair of bounds, since it compares false with each.
pub trait BoundedRepr:
    sealed::Sealed
    + Copy
    + PartialOrd
    + fmt::Debug
    + fmt::Display
    + Serialize
    + DeserializeOwned
    + 'static
{
}

impl sealed::Sealed for f32 {}
impl BoundedRepr for f32 {}
impl sealed::Sealed for f64 {}
impl BoundedRepr for f64 {}
impl sealed::Sealed for u8 {}
impl BoundedRepr for u8 {}
impl sealed::Sealed for u16 {}
impl BoundedRepr for u16 {}
impl sealed::Sealed for i16 {}
impl BoundedRepr for i16 {}
impl sealed::Sealed for u32 {}
impl BoundedRepr for u32 {}

/// The words a refusal prints around the refused value, so each quantity
/// keeps the message a person reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refusal {
    before: &'static str,
    after: &'static str,
}

impl Refusal {
    /// The words `before` and `after` the refused value.
    #[must_use]
    pub const fn new(before: &'static str, after: &'static str) -> Self {
        Self { before, after }
    }
}

/// The marker of one bounded quantity.
///
/// The marker is an uninhabited type: it names the quantity and holds no
/// value. The trait is open, because a quantity may live in the crate that
/// reads it.
pub trait Bounds: 'static {
    /// The number a value of the quantity holds.
    type Repr: BoundedRepr;
    /// The lowest value, admitted.
    const MIN: Self::Repr;
    /// The highest value, admitted.
    const MAX: Self::Repr;
    /// The name `Debug` prints, as the hand-written type printed its own.
    const NAME: crate::StaticKey<crate::DebugNames>;
    /// The words a refused value prints with.
    const REFUSAL: Refusal;
}

/// A quantity whose value without a choice is not its lowest one.
pub trait Defaulted: Bounds + Sized {
    /// The value `Default` gives.
    const DEFAULT: Bounded<Self>;
}

/// A number of the quantity `K`, from `K::MIN` to `K::MAX`.
pub struct Bounded<K: Bounds> {
    raw: K::Repr,
    kind: PhantomData<fn() -> K>,
}

impl<K: Bounds> Bounded<K> {
    /// The lowest value.
    pub const MIN: Self = Self::at(K::MIN);

    /// The highest value.
    pub const MAX: Self = Self::at(K::MAX);

    /// The value `raw`, unchecked: the module of each marker alone names a
    /// constant through it.
    pub(crate) const fn at(raw: K::Repr) -> Self {
        Self {
            raw,
            kind: PhantomData,
        }
    }

    /// The value `raw`, or `None` outside the bounds. A NaN lies outside.
    #[must_use]
    pub fn new(raw: K::Repr) -> Option<Self> {
        (K::MIN <= raw && raw <= K::MAX).then_some(Self::at(raw))
    }

    /// The value `raw`.
    ///
    /// # Errors
    ///
    /// [`OutOfRange`] outside the bounds, carrying `raw`.
    pub fn try_new(raw: K::Repr) -> Result<Self, OutOfRange<K>> {
        Self::new(raw).ok_or(OutOfRange { raw })
    }

    /// The number itself.
    #[must_use]
    pub const fn get(self) -> K::Repr {
        self.raw
    }
}

/// A quantity that serves the nearest value instead of a refusal. The
/// capability is opt-in: a quantity with a rule refuses a value outside its
/// bounds. Only a quantity whose callers may name anything takes it, such as
/// the page size of a request. A weight without it refuses instead:
///
/// ```compile_fail
/// use ambre_core::{Bounded, FontWeight};
/// let _ = Bounded::<FontWeight>::saturating_from(5000);
/// ```
pub trait Saturates: Bounds {}

impl<K: Saturates> Bounded<K>
where
    K::Repr: Ord + TryFrom<i64> + Into<i64>,
{
    /// The value nearest `wide`: below the lowest is the lowest, past the
    /// highest is the highest.
    #[must_use]
    pub fn saturating_from(wide: i64) -> Self {
        if wide <= K::MIN.into() {
            return Self::MIN;
        }
        K::Repr::try_from(wide)
            .ok()
            .filter(|raw| *raw <= K::MAX)
            .map_or(Self::MAX, Self::at)
    }
}

/// The `const` door of a quantity outside this crate, which cannot call
/// [`Bounded::at`]. A bound check in a `const` block compares a concrete
/// integer only. Rust refuses two inherent impls that differ by an
/// associated type alone (rust-lang/rust#20400). So each representation
/// that carries a door names it apart: `of` for `u32`, `of_u8` for `u8`.
impl<K: Bounds<Repr = u32>> Bounded<K> {
    /// The value `N`, checked while the crate compiles: a constant outside
    /// the bounds fails the build. A `const` item names a value through it.
    ///
    /// ```compile_fail
    /// use ambre_core::{Bounded, Bounds, Refusal};
    /// enum Page {}
    /// impl Bounds for Page {
    ///     type Repr = u32;
    ///     const MIN: u32 = 1;
    ///     const MAX: u32 = 1000;
    ///     const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Page");
    ///     const REFUSAL: Refusal = Refusal::new("", "");
    /// }
    /// const NONE: Bounded<Page> = Bounded::<Page>::of::<0>();
    /// ```
    ///
    /// # Panics
    ///
    /// Never at run time: the check runs in a `const` block, so a value
    /// outside the bounds is a compile error.
    #[must_use]
    pub const fn of<const N: u32>() -> Self {
        const {
            assert!(K::MIN <= N && N <= K::MAX, "a constant outside its bounds");
        }
        Self::at(N)
    }
}

/// The `const` door of a quantity over a `u8`, as [`Bounded::of`] is for a
/// `u32`.
impl<K: Bounds<Repr = u8>> Bounded<K> {
    /// The value `N`, checked while the crate compiles: a constant outside
    /// the bounds fails the build.
    ///
    /// ```compile_fail
    /// use ambre_core::{Bounded, Bounds, Refusal};
    /// enum Digits {}
    /// impl Bounds for Digits {
    ///     type Repr = u8;
    ///     const MIN: u8 = 0;
    ///     const MAX: u8 = 15;
    ///     const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Digits");
    ///     const REFUSAL: Refusal = Refusal::new("", "");
    /// }
    /// const TOO_MANY: Bounded<Digits> = Bounded::<Digits>::of_u8::<16>();
    /// ```
    ///
    /// The same constant inside the bounds compiles:
    ///
    /// ```
    /// use ambre_core::{Bounded, Bounds, Refusal};
    /// enum Digits {}
    /// impl Bounds for Digits {
    ///     type Repr = u8;
    ///     const MIN: u8 = 0;
    ///     const MAX: u8 = 15;
    ///     const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Digits");
    ///     const REFUSAL: Refusal = Refusal::new("", "");
    /// }
    /// const TWO: Bounded<Digits> = Bounded::<Digits>::of_u8::<2>();
    /// assert_eq!(TWO.get(), 2);
    /// ```
    ///
    /// # Panics
    ///
    /// Never at run time: the check runs in a `const` block, so a value
    /// outside the bounds is a compile error.
    #[must_use]
    pub const fn of_u8<const N: u8>() -> Self {
        const {
            assert!(K::MIN <= N && N <= K::MAX, "a constant outside its bounds");
        }
        Self::at(N)
    }
}

/// The `const` door of a quantity over a `u16`, as [`Bounded::of`] is for a
/// `u32`.
impl<K: Bounds<Repr = u16>> Bounded<K> {
    /// The value `N`, checked while the crate compiles: a constant outside
    /// the bounds fails the build.
    ///
    /// ```compile_fail
    /// use ambre_core::{Bounded, Bounds, Refusal};
    /// enum Code {}
    /// impl Bounds for Code {
    ///     type Repr = u16;
    ///     const MIN: u16 = 1000;
    ///     const MAX: u16 = 4999;
    ///     const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Code");
    ///     const REFUSAL: Refusal = Refusal::new("", "");
    /// }
    /// const LOW: Bounded<Code> = Bounded::<Code>::of_u16::<999>();
    /// ```
    ///
    /// # Panics
    ///
    /// Never at run time: the check runs in a `const` block, so a value
    /// outside the bounds is a compile error.
    #[must_use]
    pub const fn of_u16<const N: u16>() -> Self {
        const {
            assert!(K::MIN <= N && N <= K::MAX, "a constant outside its bounds");
        }
        Self::at(N)
    }
}

// By hand, every impl below: a derive would bound the marker, which has no
// value to clone, compare or hash.

impl<K: Bounds> Clone for Bounded<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K: Bounds> Copy for Bounded<K> {}

impl<K: Bounds> PartialEq for Bounded<K> {
    fn eq(&self, other: &Self) -> bool {
        self.raw == other.raw
    }
}

/// Total for an integer. A float is never NaN here, since every constructor
/// refuses it, but the representation alone decides.
impl<K: Bounds> Eq for Bounded<K> where K::Repr: Eq {}

impl<K: Bounds> PartialOrd for Bounded<K> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.raw.partial_cmp(&other.raw)
    }
}

impl<K: Bounds> Ord for Bounded<K>
where
    K::Repr: Ord,
{
    fn cmp(&self, other: &Self) -> Ordering {
        self.raw.cmp(&other.raw)
    }
}

impl<K: Bounds> Hash for Bounded<K>
where
    K::Repr: Hash,
{
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.raw.hash(state);
    }
}

impl<K: Defaulted> Default for Bounded<K> {
    fn default() -> Self {
        K::DEFAULT
    }
}

/// `NAME(n)`, as the derived `Debug` of the hand-written type printed it.
impl<K: Bounds> fmt::Debug for Bounded<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple(K::NAME.as_str()).field(&self.raw).finish()
    }
}

/// The bare number, without a unit.
impl<K: Bounds> fmt::Display for Bounded<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.raw, f)
    }
}

impl<K: Bounds> Serialize for Bounded<K> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.raw.serialize(serializer)
    }
}

/// The bare number, refused outside the bounds with the message of
/// [`OutOfRange`].
impl<'de, K: Bounds> Deserialize<'de> for Bounded<K> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = K::Repr::deserialize(deserializer)?;
        Self::try_new(raw).map_err(serde::de::Error::custom)
    }
}

/// The error of a number outside the bounds of the quantity `K`.
pub struct OutOfRange<K: Bounds> {
    raw: K::Repr,
}

impl<K: Bounds> OutOfRange<K> {
    /// The refused number, as the error echoes it.
    #[must_use]
    pub const fn refused(&self) -> K::Repr {
        self.raw
    }
}

impl<K: Bounds> Clone for OutOfRange<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K: Bounds> Copy for OutOfRange<K> {}

impl<K: Bounds> PartialEq for OutOfRange<K> {
    fn eq(&self, other: &Self) -> bool {
        self.raw == other.raw
    }
}

impl<K: Bounds> fmt::Debug for OutOfRange<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OutOfRange")
            .field("quantity", &K::NAME.as_str())
            .field("refused", &self.raw)
            .finish()
    }
}

/// The words of the quantity around the refused number.
impl<K: Bounds> fmt::Display for OutOfRange<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}{}", K::REFUSAL.before, self.raw, K::REFUSAL.after)
    }
}

impl<K: Bounds> std::error::Error for OutOfRange<K> {}

/// A fraction from 0 to 1: of a box's side, from its top or left edge to the
/// other, or of a pen's full pressure. Anything else, NaN included, is
/// refused.
pub enum UnitFraction {}

impl Bounds for UnitFraction {
    type Repr = f32;
    const MIN: f32 = 0.0;
    const MAX: f32 = 1.0;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("UnitFraction");
    const REFUSAL: Refusal = Refusal::new("a fraction of a side lies in 0..=1, not ", "");
}

impl Bounded<UnitFraction> {
    /// The middle of the side.
    pub const HALF: Self = Self::at(0.5);

    /// The whole of it: the far edge of a side, a full pressure.
    pub const ONE: Self = Self::MAX;

    /// The point this fraction of the way from `start` to `end`, on a board.
    #[must_use]
    pub fn along(self, start: Px<Board>, end: Px<Board>) -> Px<Board> {
        start + (end - start) * f64::from(self.raw)
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "bounded_tests.rs"]
mod tests;
