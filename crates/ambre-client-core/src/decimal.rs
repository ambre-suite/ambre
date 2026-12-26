//! The decimal a reader sees in a binary number, and the one way to round it.
//!
//! `2.675` is stored a hair under itself, so a rounding of the binary value
//! gives `2.67`. A reader, `ROUND` and Excel all give `2.68`. Every text and
//! every function that rounds a number goes through [`Decimal`].

use ambre_core::index::{Axis, Delta, Len};
use ambre_core::{DebugNames, StaticKey};

/// The places of a decimal number, counted from its point.
#[derive(Debug, PartialEq, Eq)]
pub enum DecimalPlace {}

impl Axis for DecimalPlace {
    const NAME: StaticKey<DebugNames> = StaticKey::new("DecimalPlace");
}

/// Where a rounding sends the digits it drops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dropped {
    /// To the nearest, and a half away from zero.
    Nearest,
    /// Away from zero.
    Away,
    /// Toward zero.
    Toward,
}

/// A number read as the decimal its digits spell.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Decimal(f64);

/// `coefficient * 10^exponent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Scaled {
    coefficient: i64,
    exponent: Delta<DecimalPlace>,
}

/// The digits after the first of the fifteen Excel reads in a number.
const READ_AFTER_FIRST: Len<DecimalPlace> = Len::new(14);

impl Decimal {
    /// Reads `value`.
    #[must_use]
    pub const fn new(value: f64) -> Self {
        Self(value)
    }

    /// The canonical text with `places` decimals, of the number times ten to
    /// the power `moved`. A percentage moves its point by two, since a binary
    /// product by 100 rounds once more. A number that rounds to zero shows no
    /// sign.
    #[must_use]
    pub fn fixed(self, moved: Delta<DecimalPlace>, places: Len<DecimalPlace>) -> String {
        if !self.0.is_finite() {
            return self.0.to_string();
        }
        let kept = self.cut(moved, Delta::from_len(places), Dropped::Nearest);
        let zeros = (kept.exponent + Delta::from_len(places)).get().max(0);
        let zeros = usize::try_from(zeros).unwrap_or(0);
        let places = places.to_usize();
        // One digit stands before the point, whatever the number.
        let width = (places + 1).saturating_sub(zeros) + usize::from(kept.coefficient < 0);
        let mut text = format!("{:0width$}", kept.coefficient);
        text.extend(std::iter::repeat_n('0', zeros));
        if places > 0 {
            text.insert(text.len() - places, '.');
        }
        text
    }

    /// The canonical text with an exponent, and `places` decimals before it.
    #[must_use]
    pub fn scientific(self, places: Len<DecimalPlace>) -> String {
        if !self.0.is_finite() {
            return self.0.to_string();
        }
        let first =
            self.scaled(Some(READ_AFTER_FIRST)).exponent + Delta::from_len(READ_AFTER_FIRST);
        let kept = self.cut(
            Delta::ZERO,
            Delta::from_len(places) + first.reversed(),
            Dropped::Nearest,
        );
        let digits = kept.coefficient.to_string();
        let whole = 1 + usize::from(kept.coefficient < 0);
        let exponent = match kept.coefficient {
            0 => Delta::ZERO,
            _ => kept.exponent + Delta::from_len(Len::of(digits.len() - whole)),
        };
        // A carry leaves one digit too many, a zero.
        let width = whole + places.to_usize();
        let mut text = format!("{digits:0<width$.width$}");
        if !places.is_zero() {
            text.insert(whole, '.');
        }
        format!("{text}e{}", exponent.get())
    }

    /// The number rounded at `places`, to the left of the point when negative.
    #[must_use]
    pub fn rounded(self, places: Delta<DecimalPlace>, dropped: Dropped) -> f64 {
        if !self.0.is_finite() {
            return self.0;
        }
        let kept = self.cut(Delta::ZERO, places, dropped);
        // The parse gives the binary number nearest to the decimal. A quotient
        // by a power of ten would round once more.
        format!("{}e{}", kept.coefficient, kept.exponent.get())
            .parse()
            .unwrap_or(self.0)
    }

    /// The number times ten to the power `moved`, cut at `places` decimals.
    ///
    /// A cut within fifteen digits reads fifteen, as Excel does, so a product
    /// a hair under its decimal rounds as the decimal. A cut past them reads
    /// every digit, so no digit of a long whole number is lost.
    fn cut(
        self,
        moved: Delta<DecimalPlace>,
        places: Delta<DecimalPlace>,
        dropped: Dropped,
    ) -> Scaled {
        // The last place kept, in the number before the move.
        let end = (places + moved).reversed();
        let fifteen = self.scaled(Some(READ_AFTER_FIRST));
        let read = if fifteen.exponent < end {
            fifteen
        } else {
            self.scaled(None)
        };
        let kept = if read.exponent < end {
            let drop = (end + read.exponent.reversed()).get();
            // Past the range of the power, every digit is dropped.
            let unit = u32::try_from(drop)
                .ok()
                .and_then(|count| 10_i64.checked_pow(count))
                .unwrap_or(i64::MAX);
            let rest = (read.coefficient % unit).unsigned_abs();
            let carries = match dropped {
                Dropped::Nearest => rest >= unit.unsigned_abs().div_ceil(2),
                Dropped::Away => rest > 0,
                Dropped::Toward => false,
            };
            Scaled {
                coefficient: read.coefficient / unit
                    + read.coefficient.signum() * i64::from(carries),
                exponent: end,
            }
        } else {
            read
        };
        Scaled {
            exponent: kept.exponent + moved,
            ..kept
        }
    }

    /// The digits the formatter writes: `after_first` of them after the
    /// first, or the fewest that read back as the same number.
    fn scaled(self, after_first: Option<Len<DecimalPlace>>) -> Scaled {
        let text = match after_first {
            Some(count) => format!("{:.*e}", count.to_usize(), self.0),
            None => format!("{:e}", self.0),
        };
        let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
        let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        Scaled {
            coefficient: [whole, fraction].concat().parse().unwrap_or(0),
            exponent: Delta::new(exponent.parse().unwrap_or(0))
                + Delta::from_len(Len::of(fraction.len())).reversed(),
        }
    }
}

/// The unit tests of the decimal.
#[cfg(test)]
#[path = "decimal_tests.rs"]
mod tests;
