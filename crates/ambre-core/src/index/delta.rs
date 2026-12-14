//! The signed gap between two positions on an axis.

use super::*;

/// The signed gap between two positions on the axis `A`.
#[derive(PartialEq, Eq)]
pub struct Delta<A: Axis> {
    pub(super) raw: i64,
    axis: PhantomData<fn() -> A>,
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
