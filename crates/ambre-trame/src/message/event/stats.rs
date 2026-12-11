//! The numeric statistics of a selection: the count, the sum, the mean and
//! the bounds the status band shows.

use ambre_core::Cells;
use ambre_core::{Bounded, Bounds, Count, Refusal};
use std::cmp::Ordering;

/// A number a cell holds, as it crosses a public struct or the bus:
/// `Bounded<CellFloat>`, always finite. The formula engine computes in
/// `f64`, and a NaN or an infinity it yields, or a literal it parses, is no
/// cell number (`trame-status-bar`).
///
/// The bounds are the lowest and the highest finite `f64`. `Bounded::new`
/// refuses a NaN, which compares false with both, and each infinity, which
/// lies past one. So the bounds check is the finite check. `Debug` keeps the
/// name of the hand-written `CellNumber`, and a refusal keeps its message.
pub enum CellFloat {}

impl Bounds for CellFloat {
    type Repr = f64;
    const MIN: f64 = f64::MIN;
    const MAX: f64 = f64::MAX;
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("CellNumber");
    const REFUSAL: Refusal = Refusal::new("", " is not a finite number");
}

/// The totals of the numeric cells of a selection (`trame-status-bar`). There
/// is always at least one number: a selection with none has no totals, so no
/// aggregate is ever an empty one's zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NumericStats {
    count: Count<Cells>,
    /// The total `of_all` was handed. Its caller passes the exact total of
    /// the numbers, `None` when it is past the largest finite number.
    sum: Option<Bounded<CellFloat>>,
    min: Bounded<CellFloat>,
    max: Bounded<CellFloat>,
}

impl NumericStats {
    /// The totals of `numbers`, `None` when there is none.
    ///
    /// The caller passes in `sum` the exact total of `numbers`, as the Logic
    /// thread's formulas compute it. It passes `None` for a total past the
    /// largest finite number. The band and a formula over the same cells then read
    /// one total (`TRAME-FEAT-029`). This crate cannot see that sum, so the
    /// type does not check it: `of_all` keeps the `sum` it is handed.
    #[must_use]
    pub fn of_all(numbers: &[Bounded<CellFloat>], sum: Option<Bounded<CellFloat>>) -> Option<Self> {
        let (&first, rest) = numbers.split_first()?;
        // A cell number is never NaN, so `partial_cmp` always orders two.
        let (min, max) = rest.iter().fold((first, first), |(min, max), &n| {
            (
                if n.partial_cmp(&min) == Some(Ordering::Less) {
                    n
                } else {
                    min
                },
                if n.partial_cmp(&max) == Some(Ordering::Greater) {
                    n
                } else {
                    max
                },
            )
        });
        Some(Self {
            count: Count::<Cells>::of(numbers.len()),
            sum,
            min,
            max,
        })
    }

    /// How many numbers were totalled, never zero.
    #[must_use]
    pub const fn count(&self) -> Count<Cells> {
        self.count
    }

    /// The sum, `None` when it overflows past the largest finite number.
    #[must_use]
    pub const fn sum(&self) -> Option<Bounded<CellFloat>> {
        self.sum
    }

    /// The sum over the count, `None` when the sum overflows. A finite sum
    /// over a count of at least one stays finite.
    #[must_use]
    pub fn avg(&self) -> Option<Bounded<CellFloat>> {
        self.sum
            .and_then(|sum| Bounded::new(sum.get() / self.count.as_f64()))
    }

    #[must_use]
    pub const fn min(&self) -> Bounded<CellFloat> {
        self.min
    }

    #[must_use]
    pub const fn max(&self) -> Bounded<CellFloat> {
        self.max
    }
}
