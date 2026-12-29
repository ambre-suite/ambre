//! The sum of a set of numbers, rounded once from the exact total.

use ambre_core::{Cells, Count};

/// 2^64. A term divided by it sits far below the largest number, so no
/// partial of the exact sum overflows. The product undoes the division.
const SUM_SCALE: f64 = 18_446_744_073_709_551_616.0;

/// The sum of `nums`, rounded once from the exact total of the terms it sums,
/// so no order of the terms gives another answer (`TRAME-199`). It is not
/// finite only when a term is not, or when the exact total is past the
/// largest number.
///
/// A partial can pass the largest number while the total does not, for two
/// terms near it that a third cancels. The terms are scaled when the largest
/// one is above the largest number over twice the count. Each is divided by
/// 2^64 first, and the total is scaled back. The test reads only the largest term and the
/// count, so it does not depend on the order. Under it, the sum of the
/// magnitudes is at most half the largest number, and no partial overflows.
///
/// The scaled terms are what is summed. A term below about 4.1e-289 then
/// loses its last bits, and one at or below about 4.6e-305 is lost entirely.
/// A total below 4.1e-289 is rounded as coarsely. This loss happens only on
/// the scaled path, and the same way in any order.
pub(crate) fn exact_sum(nums: impl IntoIterator<Item = f64>) -> f64 {
    let nums: Vec<f64> = nums.into_iter().collect();
    if nums.iter().any(|n| !n.is_finite()) {
        return nums.iter().sum();
    }
    let largest = nums.iter().fold(0.0_f64, |m, n| m.max(n.abs()));
    if largest <= f64::MAX / 2.0 / nums.len() as f64 {
        return exact_partials(nums.iter().copied());
    }
    exact_partials(nums.iter().map(|n| n / SUM_SCALE)) * SUM_SCALE
}

/// Shewchuk's partials over finite terms. They are numbers that do not
/// overlap, in increasing magnitude. Their exact sum is the one of the terms
/// read so far. A partial that overflows leaves a total that is not finite.
#[derive(Debug, Clone, Default)]
struct Partials(Vec<f64>);

impl Partials {
    fn add(&mut self, mut x: f64) {
        let mut kept = 0;
        for at in 0..self.0.len() {
            let Some(&partial) = self.0.get(at) else {
                break;
            };
            let mut y = partial;
            if x.abs() < y.abs() {
                std::mem::swap(&mut x, &mut y);
            }
            let hi = x + y;
            let lo = y - (hi - x);
            // At most one term is kept for each one read, so the write never
            // passes the read.
            if lo != 0.0
                && let Some(slot) = self.0.get_mut(kept)
            {
                *slot = lo;
                kept += 1;
            }
            x = hi;
        }
        self.0.truncate(kept);
        self.0.push(x);
    }

    /// The total, finished as CPython's `math.fsum` does.
    fn total(&self) -> f64 {
        // Add the partials from the largest down, and stop at the first rounding.
        let mut left = self.0.iter().rev();
        let Some(&largest) = left.next() else {
            return 0.0;
        };
        let mut hi = largest;
        let mut lo = 0.0;
        for &y in left.by_ref() {
            let x = hi;
            hi = x + y;
            lo = y - (hi - x);
            if lo != 0.0 {
                break;
            }
        }
        // Round half to even across the partials the loop left. When `lo` and
        // the next partial share a sign, the true total sits past the halfway.
        if let Some(&next) = left.next()
            && ((lo < 0.0 && next < 0.0) || (lo > 0.0 && next > 0.0))
        {
            let y = lo * 2.0;
            let x = hi + y;
            if y == x - hi {
                hi = x;
            }
        }
        hi
    }
}

fn exact_partials(nums: impl IntoIterator<Item = f64>) -> f64 {
    let mut partials = Partials::default();
    for x in nums {
        partials.add(x);
    }
    partials.total()
}

/// The sum [`exact_sum`] gives, fed one number at a time. It keeps a few
/// numbers however many it reads, so each group of a pivot table can hold one.
///
/// The two agree on every set of numbers but one kind. A set can hold a term
/// near the largest number and one below 4.1e-289. The small term then loses
/// its last bits at a different time.
#[derive(Debug, Clone, Default)]
pub(crate) struct ExactSum {
    partials: Partials,
    largest: f64,
    count: Count<Cells>,
    scale: Scale,
    /// The sum of the terms that are not finite, once there is one.
    unbounded: Option<f64>,
}

/// What the partials of a sum are divided by.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Scale {
    #[default]
    One,
    /// 2^64.
    Large,
}

impl ExactSum {
    pub(crate) fn add(&mut self, x: f64) {
        if !x.is_finite() {
            self.unbounded = Some(self.unbounded.unwrap_or(0.0) + x);
            return;
        }
        self.largest = self.largest.max(x.abs());
        self.count = self.count.incremented();
        if self.scale == Scale::One && self.largest > f64::MAX / 2.0 / self.count.as_f64() {
            self.scale = Scale::Large;
            for partial in &mut self.partials.0 {
                *partial /= SUM_SCALE;
            }
        }
        self.partials.add(match self.scale {
            Scale::One => x,
            Scale::Large => x / SUM_SCALE,
        });
    }

    pub(crate) fn total(&self) -> f64 {
        let total = self.partials.total();
        self.unbounded.unwrap_or(match self.scale {
            Scale::One => total,
            Scale::Large => total * SUM_SCALE,
        })
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "exact_sum_tests.rs"]
mod tests;
