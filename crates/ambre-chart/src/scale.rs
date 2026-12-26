//! The scale of an axis: its ends, its step and its ticks.

use ambre_client_core::CellFloat;
use ambre_core::Bounded;
use serde::{Deserialize, Serialize};

use crate::look::AxisLook;
use crate::table::finite;

/// The parts an automatic step cuts the values in, at most.
const PARTS: f64 = 5.0;

/// The ticks an axis draws, at most. A step the user set that asks for more is
/// replaced by the automatic one.
const TICKS_AT_MOST: f64 = 100.0;

/// The lowest and the highest value an axis holds.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Extent {
    lowest: Bounded<CellFloat>,
    highest: Bounded<CellFloat>,
}

impl Extent {
    /// The extent of one value.
    #[must_use]
    pub const fn at(value: Bounded<CellFloat>) -> Self {
        Self {
            lowest: value,
            highest: value,
        }
    }

    /// The extent of `values`, or `None` when there is none.
    pub fn of(values: impl IntoIterator<Item = Bounded<CellFloat>>) -> Option<Self> {
        values.into_iter().fold(None, |held: Option<Self>, value| {
            Some(held.map_or(Self::at(value), |held| held.holding(value)))
        })
    }

    /// This extent, widened to hold `value`.
    #[must_use]
    pub fn holding(self, value: Bounded<CellFloat>) -> Self {
        Self {
            lowest: if value.get() < self.lowest.get() {
                value
            } else {
                self.lowest
            },
            highest: if value.get() > self.highest.get() {
                value
            } else {
                self.highest
            },
        }
    }

    #[must_use]
    pub const fn lowest(self) -> Bounded<CellFloat> {
        self.lowest
    }

    #[must_use]
    pub const fn highest(self) -> Bounded<CellFloat> {
        self.highest
    }
}

/// Whether an axis must hold zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Baseline {
    /// A length carries the value, so a cut foot would lie (`CHART-012`).
    Zero,
    /// A height carries it: the axis starts near the values when they are far
    /// from zero.
    Free,
}

/// The scale of one axis.
#[derive(Clone, Debug, PartialEq)]
pub struct ValueScale {
    lowest: Bounded<CellFloat>,
    highest: Bounded<CellFloat>,
    ticks: Vec<Bounded<CellFloat>>,
}

/// A step written as a digit and a power of ten, so that a tick is the double
/// nearest its decimal: 0.3, never 0.30000000000000004.
#[derive(Clone, Copy)]
enum Step {
    Decimal { digit: f64, power: i32 },
    Set(f64),
}

impl Step {
    /// The smallest of 1, 2 or 5 times a power of ten that cuts `length` in
    /// five parts or fewer (`CHART-011`).
    fn for_length(fifth: f64) -> Self {
        // The slack takes a length such as 0.5 / 5, one bit above 0.1.
        let least = fifth * (1.0 - 1e-9);
        let power = least.log10().floor();
        // Bounded by the exponents of a double, so the cast is exact.
        let power = if power.is_finite() { power as i32 } else { 0 };
        [(1.0, 0), (2.0, 0), (5.0, 0), (1.0, 1), (2.0, 1)]
            .into_iter()
            .map(|(digit, more)| Self::Decimal {
                digit,
                power: power.saturating_add(more),
            })
            .find(|step| step.size() >= least)
            .unwrap_or(Self::Set(fifth))
    }

    fn size(self) -> f64 {
        self.times(1.0)
    }

    fn times(self, n: f64) -> f64 {
        match self {
            Self::Set(size) => n * size,
            Self::Decimal { digit, power } if power < 0 && power > -300 => {
                n * digit / 10f64.powi(-power)
            }
            Self::Decimal { digit, power } => n * digit * 10f64.powi(power),
        }
    }
}

impl ValueScale {
    /// The scale of the values in `extent`, under the settings of the user.
    #[must_use]
    pub fn over(extent: Extent, axis: &AxisLook, base: Baseline) -> Self {
        let (mut low, mut high) = (extent.lowest.get(), extent.highest.get());
        // A line whose values lie far from zero may start near them. Values
        // that are all one number have no height of their own.
        let far = (low > 0.0 && low >= high * 0.6) || (high < 0.0 && high <= low * 0.6);
        if base == Baseline::Zero || !far || low >= high {
            low = low.min(0.0);
            high = high.max(0.0);
        }
        // Two bounds that cross leave no axis, so neither holds.
        let crossed = matches!((axis.lowest, axis.highest),
            (Some(least), Some(most)) if least.get() >= most.get());
        let set_low = axis
            .lowest
            .filter(|_| !crossed)
            .map(Bounded::<CellFloat>::get);
        let set_high = axis
            .highest
            .filter(|_| !crossed)
            .map(Bounded::<CellFloat>::get);
        low = set_low.unwrap_or(low);
        high = set_high.unwrap_or(high);
        if low >= high {
            // One bound lies past every value, or each value is zero.
            let room = low.abs().max(high.abs()).max(1.0);
            match (set_low, set_high) {
                (None, Some(_)) => {
                    low = finite(high - room).map_or(f64::MIN, Bounded::<CellFloat>::get)
                }
                _ => high = finite(low + room).map_or(f64::MAX, Bounded::<CellFloat>::get),
            }
        }
        // Halved first: the length of the widest extent is no double.
        let fifth = (high / PARTS - low / PARTS).max(f64::MIN_POSITIVE);
        let step = axis
            .step
            .map(Bounded::<CellFloat>::get)
            .filter(|step| *step > 0.0 && fifth * PARTS / step <= TICKS_AT_MOST)
            .map_or_else(|| Step::for_length(fifth), Step::Set);
        // A thousandth of a step: a bound on a tick stays on it.
        let size = step.size();
        let first = (low / size + 1e-3).floor();
        let last = (high / size - 1e-3).ceil();
        let from = set_low.map_or(first, |low| (low / size - 1e-3).ceil());
        let to = set_high.map_or(last, |high| (high / size + 1e-3).floor());
        let count = (to - from).clamp(0.0, TICKS_AT_MOST + 2.0) as u32;
        let mut ticks: Vec<Bounded<CellFloat>> = (0..=count)
            .filter_map(|n| finite(step.times(from + f64::from(n))))
            // Minus zero reads as zero.
            .map(|tick| {
                if tick.get() == 0.0 {
                    finite(0.0).unwrap_or(tick)
                } else {
                    tick
                }
            })
            .collect();
        ticks.dedup_by(|a, b| a.get() <= b.get());
        let end = |set: Option<f64>, tick: Option<&Bounded<CellFloat>>, value: f64| {
            set.or(tick.map(|tick| tick.get())).unwrap_or(value)
        };
        let lowest = end(set_low, ticks.first(), low).min(low);
        let highest = end(set_high, ticks.last(), high).max(high);
        ticks.retain(|tick| tick.get() >= lowest && tick.get() <= highest);
        Self {
            lowest: finite(lowest).unwrap_or(extent.lowest),
            highest: finite(highest).unwrap_or(extent.highest),
            ticks,
        }
    }

    #[must_use]
    pub const fn lowest(&self) -> Bounded<CellFloat> {
        self.lowest
    }

    #[must_use]
    pub const fn highest(&self) -> Bounded<CellFloat> {
        self.highest
    }

    #[must_use]
    pub fn ticks(&self) -> &[Bounded<CellFloat>] {
        &self.ticks
    }

    /// Where `value` falls between the two ends: 0 at the lowest, 1 at the
    /// highest, past them for a value a set bound leaves out.
    #[must_use]
    pub fn part(&self, value: Bounded<CellFloat>) -> f64 {
        let (low, high) = (self.lowest.get() / 2.0, self.highest.get() / 2.0);
        let part = (value.get() / 2.0 - low) / (high - low);
        // A hundred plots away is out of sight, and still a sane coordinate.
        if part.is_finite() {
            part.clamp(-100.0, 100.0)
        } else {
            0.0
        }
    }

    /// Where the foot of a bar stands: at zero, or at the nearest end.
    #[must_use]
    pub fn foot(&self) -> f64 {
        finite(0.0).map_or(0.0, |zero| self.part(zero).clamp(0.0, 1.0))
    }
}

#[cfg(test)]
#[path = "scale_tests.rs"]
mod tests;
