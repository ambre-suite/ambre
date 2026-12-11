//! Print lengths: a length in points or millimetres.

use super::*;

mod sealed {
    /// Closes [`super::PrintUnit`] to the two units of print this module
    /// declares.
    pub trait Sealed {}

    impl Sealed for super::Pt {}
    impl Sealed for super::Mm {}
}

/// A unit of print length: the marker a [`PrintLength`] names, and the
/// fixed number of document pixels in one of it.
///
/// The trait is sealed. A page measures in points and millimetres, and in
/// nothing else.
pub trait PrintUnit: sealed::Sealed + 'static {
    /// The document pixels in one unit: a CSS pixel is 1/96 inch.
    const DOC_PX: f32;

    /// The name of the unit, as `Debug` prints a length of it.
    const NAME: crate::StaticKey<crate::DebugNames>;
}

/// A typographic point, 1/72 inch: an indent, a table column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pt {}

impl PrintUnit for Pt {
    const DOC_PX: f32 = PX_PER_PT;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Pt");
}

/// A millimetre: a page size, a margin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mm {}

impl PrintUnit for Mm {
    const DOC_PX: f32 = PX_PER_MM;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Mm");
}

/// A length of print, in the unit `U` names, as `PrintLength<Mm>`.
///
/// Two lengths of one unit add, subtract and divide into a bare ratio. A
/// length scales by a bare number. A product of two lengths does not
/// compile. A length of one unit meets a length of the other only through
/// [`PrintLength::in_unit`], and a pixel length only through a named method.
///
/// `new` wraps the number, and `get` unwraps it for a foreign API. No rule
/// bounds a length, so the type has no fallible constructor. The serde form
/// is the bare `f32`, as `#[serde(transparent)]` writes it.
pub struct PrintLength<U: PrintUnit>(f32, PhantomData<fn() -> U>);

impl<U: PrintUnit> PrintLength<U> {
    /// The length of zero.
    pub const ZERO: Self = Self(0.0, PhantomData);

    /// The length of `value` units.
    #[must_use]
    pub const fn new(value: f32) -> Self {
        Self(value, PhantomData)
    }

    /// The number of units, for a foreign API that takes the float.
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }

    /// The length of `value` units, as a geometry crate computes it in an
    /// `f64`, narrowed to the `f32` the family holds. A page or a slide is at
    /// most a few thousand points, so the narrowing loses nothing a reader
    /// sees.
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a print length fits an f32"
    )]
    pub const fn narrowed(value: f64) -> Self {
        Self(value as f32, PhantomData)
    }

    /// The same length in the unit `V`, through the document pixels both
    /// units are a fixed number of.
    #[must_use]
    pub const fn in_unit<V: PrintUnit>(self) -> PrintLength<V> {
        PrintLength::new(self.0 * U::DOC_PX / V::DOC_PX)
    }

    /// The length in document pixels.
    #[must_use]
    pub fn to_doc_px(self) -> Px<Doc> {
        Px::new(self.0 * U::DOC_PX)
    }

    /// The smaller of the two lengths.
    #[must_use]
    pub fn min(self, other: Self) -> Self {
        Self::new(self.0.min(other.0))
    }

    /// The larger of the two lengths.
    #[must_use]
    pub fn max(self, other: Self) -> Self {
        Self::new(self.0.max(other.0))
    }

    /// The length without its sign.
    #[must_use]
    pub fn abs(self) -> Self {
        Self::new(self.0.abs())
    }

    /// The length clamped into `lo ..= hi`, never a panic: a NaN reads as
    /// `lo`, and `hi` wins when the bounds cross.
    #[must_use]
    pub fn clamp(self, lo: Self, hi: Self) -> Self {
        Self::new(self.0.max(lo.0).min(hi.0))
    }

    /// The length rounded to a whole number of units.
    #[must_use]
    pub fn round(self) -> Self {
        Self::new(self.0.round())
    }

    /// The length rounded down to a whole number of units.
    #[must_use]
    pub fn floor(self) -> Self {
        Self::new(self.0.floor())
    }

    /// Whether the length is a finite number.
    #[must_use]
    pub fn is_finite(self) -> bool {
        self.0.is_finite()
    }
}

// Every impl below is written by hand, as for `Px`: a derive would bound
// the marker by a trait the marker has no use for.
impl<U: PrintUnit> Clone for PrintLength<U> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<U: PrintUnit> Copy for PrintLength<U> {}

impl<U: PrintUnit> Default for PrintLength<U> {
    fn default() -> Self {
        Self::ZERO
    }
}

impl<U: PrintUnit> PartialEq for PrintLength<U> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<U: PrintUnit> PartialOrd for PrintLength<U> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        self.0.partial_cmp(&other.0)
    }
}

/// The unit and the number, as `PrintLength<Mm>(210.0)`.
impl<U: PrintUnit> std::fmt::Debug for PrintLength<U> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PrintLength<{}>({:?})", U::NAME.as_str(), self.0)
    }
}

/// The bare number, as `#[serde(transparent)]` writes it.
impl<U: PrintUnit> Serialize for PrintLength<U> {
    fn serialize<W: Serializer>(&self, serializer: W) -> Result<W::Ok, W::Error> {
        self.0.serialize(serializer)
    }
}

/// The bare number, as `#[serde(transparent)]` reads it.
impl<'de, U: PrintUnit> Deserialize<'de> for PrintLength<U> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        f32::deserialize(deserializer).map(Self::new)
    }
}

impl<U: PrintUnit> Add for PrintLength<U> {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self::new(self.0 + other.0)
    }
}

impl<U: PrintUnit> Sub for PrintLength<U> {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self::new(self.0 - other.0)
    }
}

impl<U: PrintUnit> AddAssign for PrintLength<U> {
    fn add_assign(&mut self, other: Self) {
        self.0 += other.0;
    }
}

impl<U: PrintUnit> SubAssign for PrintLength<U> {
    fn sub_assign(&mut self, other: Self) {
        self.0 -= other.0;
    }
}

impl<U: PrintUnit> Neg for PrintLength<U> {
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(-self.0)
    }
}

/// The length scaled by a bare number.
impl<U: PrintUnit> Mul<f32> for PrintLength<U> {
    type Output = Self;
    fn mul(self, factor: f32) -> Self {
        Self::new(self.0 * factor)
    }
}

/// The length divided by a bare number.
impl<U: PrintUnit> Div<f32> for PrintLength<U> {
    type Output = Self;
    fn div(self, divisor: f32) -> Self {
        Self::new(self.0 / divisor)
    }
}

/// The ratio of two lengths, a bare number.
impl<U: PrintUnit> Div for PrintLength<U> {
    type Output = f32;
    fn div(self, other: Self) -> f32 {
        self.0 / other.0
    }
}

impl<U: PrintUnit> std::iter::Sum for PrintLength<U> {
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        Self::new(iter.map(|length| length.0).sum())
    }
}
