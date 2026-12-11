//! The scale between two pixel spaces: the zoom, and the display density.

use std::marker::PhantomData;

use crate::space::{Board, Doc, ScalesTo, Space, View};

/// The pixels of the space `B` per pixel of the space `A`: finite and
/// strictly positive, so a reader may divide by it.
///
/// A scale exists only for a pair that [`ScalesTo`] declares.
/// `Scale<Doc, View>` is the zoom of a document, `1.0` being 100%, and each
/// application builds it inside its own range. `Scale<Board, View>` is the
/// zoom of a board's camera. `Scale<Css, Device>` is the display density,
/// which `ambre-canvas` alone reads (`CANVAS-031`). A length of `A` times the
/// scale is a length of `B`. A length of `B` divided by the scale is a length
/// of `A` again.
///
/// The scale converts between float spaces only. A conversion into an
/// integer space names its rounding at the call.
pub struct Scale<A: ScalesTo<B>, B: Space>(f64, PhantomData<fn() -> (A, B)>);

impl<A: ScalesTo<B>, B: Space> Scale<A, B> {
    /// One pixel of `B` per pixel of `A`.
    pub const ONE: Self = Self(1.0, PhantomData);

    /// `z` clamped into `lo ..= hi`. A NaN reads as 1, clamped the same way.
    /// A bound that is not positive and finite is pulled back to one that is.
    #[must_use]
    pub const fn within(z: f64, lo: f64, hi: f64) -> Self {
        let lo = if lo.is_finite() {
            lo.max(f64::MIN_POSITIVE)
        } else {
            f64::MIN_POSITIVE
        };
        let hi = if hi.is_finite() { hi.max(lo) } else { lo };
        let z = if z.is_nan() { 1.0 } else { z };
        Self(z.clamp(lo, hi), PhantomData)
    }

    /// `z` as a scale with no range of its own beyond the invariant: finite
    /// and strictly positive. A NaN reads as 1.
    #[must_use]
    pub const fn positive(z: f64) -> Self {
        Self::within(z, f64::MIN_POSITIVE, f64::MAX)
    }

    /// The scale `z`, or `None` when it is not a positive finite number.
    #[must_use]
    pub fn new(z: f64) -> Option<Self> {
        (z.is_finite() && z > 0.0).then_some(Self(z, PhantomData))
    }

    /// This scale clamped into `lo ..= hi`.
    #[must_use]
    pub const fn clamped(self, lo: Self, hi: Self) -> Self {
        Self::within(self.0, lo.0, hi.0)
    }

    /// The scale as a number, for the arithmetic a foreign API or a
    /// rounding into an integer space takes.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }
}

impl Scale<Board, View> {
    /// The board camera's zoom, read as the zoom of a text a board lays out.
    ///
    /// The shared text engine measures in document pixels, and a board text
    /// lays out at one document pixel per board unit. Under that convention
    /// the camera scales the text as it scales the board. This method is the
    /// one place the two zooms meet.
    #[must_use]
    pub const fn text_zoom(self) -> Scale<Doc, View> {
        Scale(self.0, PhantomData)
    }
}

// By hand, as every impl below: a derive would ask the two markers for a
// trait they have no use for.
impl<A: ScalesTo<B>, B: Space> Clone for Scale<A, B> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A: ScalesTo<B>, B: Space> Copy for Scale<A, B> {}

impl<A: ScalesTo<B>, B: Space> PartialEq for Scale<A, B> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<A: ScalesTo<B>, B: Space> PartialOrd for Scale<A, B> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        self.0.partial_cmp(&other.0)
    }
}

/// The two spaces and the number, as `Scale<Doc, View>(2.0)`.
impl<A: ScalesTo<B>, B: Space> std::fmt::Debug for Scale<A, B> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Scale<{}, {}>({:?})",
            A::NAME.as_str(),
            B::NAME.as_str(),
            self.0
        )
    }
}

impl<A: ScalesTo<B>, B: Space> Default for Scale<A, B> {
    fn default() -> Self {
        Self::ONE
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "scale_tests.rs"]
mod tests;
