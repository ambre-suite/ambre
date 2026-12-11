//! An angle in radians.

use super::*;

/// An angle in radians, clockwise on a screen whose y axis points down.
///
/// No other unit of angle lives in the workspace: a writer whose format takes
/// degrees reads [`Radians::to_degrees`]. The serde form is the bare `f64`.
#[derive(Debug, Clone, Copy, Default, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Radians(f64);

impl Radians {
    /// The angle of zero.
    pub const ZERO: Self = Self(0.0);

    /// The angle of `value` radians.
    #[must_use]
    pub const fn new(value: f64) -> Self {
        Self(value)
    }

    /// The number of radians, for a foreign API that takes the float.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }

    /// The angle in degrees, for a writer whose format takes degrees.
    #[must_use]
    pub fn to_degrees(self) -> f64 {
        self.0.to_degrees()
    }

    /// Whether the angle is a finite number.
    #[must_use]
    pub fn is_finite(self) -> bool {
        self.0.is_finite()
    }
}

impl Add for Radians {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self(self.0 + other.0)
    }
}

impl Sub for Radians {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self(self.0 - other.0)
    }
}

impl Neg for Radians {
    type Output = Self;
    fn neg(self) -> Self {
        Self(-self.0)
    }
}

/// The angle scaled by a bare number.
impl Mul<f64> for Radians {
    type Output = Self;
    fn mul(self, factor: f64) -> Self {
        Self(self.0 * factor)
    }
}
