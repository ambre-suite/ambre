//! The value types and the fold helper several built-ins share: the rounding
//! direction, the rank end, and the parsed SUMIF/COUNTIF criterion.

use crate::logic::formula::types::{CellValue, finite_number};

/// Which way a rounding function moves a value it does not keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Rounding {
    /// Away from zero, or to the next multiple above.
    Up,
    /// Toward zero, or to the next multiple below.
    Down,
}

/// Which end of the sorted values LARGE or SMALL counts its `k` from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Rank {
    Largest,
    Smallest,
}

/// Whether a criterion holds where its comparison does, or where it fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Polarity {
    Match,
    /// The `<>`, `>=` and `<=` operators: the comparison negated.
    NotMatch,
}

/// A parsed SUMIF/COUNTIF criterion: a comparison operator plus an operand.
pub(super) enum Criterion {
    Num(std::cmp::Ordering, f64, Polarity),
    Text(std::cmp::Ordering, String, Polarity),
}

impl Criterion {
    pub(super) fn parse(value: &CellValue) -> Self {
        // A bare number/boolean criterion means strict equality.
        let raw = match value {
            CellValue::Text(s) => s.clone(),
            other => return Self::eq_value(other),
        };
        let (op_str, rest) = if let Some(r) = raw.strip_prefix(">=") {
            (">=", r)
        } else if let Some(r) = raw.strip_prefix("<=") {
            ("<=", r)
        } else if let Some(r) = raw.strip_prefix("<>") {
            ("<>", r)
        } else if let Some(r) = raw.strip_prefix('>') {
            (">", r)
        } else if let Some(r) = raw.strip_prefix('<') {
            ("<", r)
        } else if let Some(r) = raw.strip_prefix('=') {
            ("=", r)
        } else {
            ("=", raw.as_str())
        };
        use std::cmp::Ordering::*;
        let (ord, negated) = match op_str {
            ">" => (Greater, Polarity::Match),
            "<" => (Less, Polarity::Match),
            ">=" => (Less, Polarity::NotMatch),    // not Less
            "<=" => (Greater, Polarity::NotMatch), // not Greater
            "<>" => (Equal, Polarity::NotMatch),
            _ => (Equal, Polarity::Match),
        };
        match finite_number(rest) {
            Some(n) => Criterion::Num(ord, n, negated),
            None => Criterion::Text(ord, rest.to_string(), negated),
        }
    }

    fn eq_value(value: &CellValue) -> Self {
        match value.as_number() {
            Ok(n) => Criterion::Num(std::cmp::Ordering::Equal, n, Polarity::Match),
            Err(_) => Criterion::Text(
                std::cmp::Ordering::Equal,
                value.to_display(),
                Polarity::Match,
            ),
        }
    }

    pub(super) fn matches(&self, value: &CellValue) -> bool {
        match self {
            Criterion::Num(ord, operand, negated) => match value.as_number() {
                Ok(n) => {
                    let hit = n.partial_cmp(operand) == Some(*ord);
                    match negated {
                        Polarity::Match => hit,
                        Polarity::NotMatch => !hit,
                    }
                }
                // A cell that does not coerce to a number cannot be ordered
                // against one, so `>5` and `>=5` reject it. `<>5` is the sole
                // exception: "different from 5" holds of any non-number.
                Err(_) => *negated == Polarity::NotMatch && *ord == std::cmp::Ordering::Equal,
            },
            Criterion::Text(ord, operand, negated) => {
                let hit =
                    crate::logic::formula::collation::text_order(&value.to_display(), operand)
                        == *ord;
                match negated {
                    Polarity::Match => hit,
                    Polarity::NotMatch => !hit,
                }
            }
        }
    }
}

/// Trait extension to turn f64::NAN into a default on folds.
pub(super) trait NanDefault {
    fn let_ok_or(self, default: CellValue) -> CellValue;
}

impl NanDefault for f64 {
    fn let_ok_or(self, default: CellValue) -> CellValue {
        if self.is_nan() {
            default
        } else {
            CellValue::Number(self)
        }
    }
}
