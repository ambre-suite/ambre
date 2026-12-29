//! The figures of one cell of a pivot table, fed one source cell at a time.

use ambre_core::{Cells, Count};

use super::settings::Figure;
use crate::logic::formula::functions::ExactSum;
use crate::logic::formula::types::{CellValue, FormulaError};

/// What the source cells of one group give for one figure.
///
/// A sum is the exact one of `SUM`, in any order of the rows (`TRAME-199`).
/// The pivot table and a `SUMIF` over the same rows so give one answer.
#[derive(Debug, Clone, Default)]
pub(super) struct Total {
    sum: ExactSum,
    /// The numbers fed.
    numbers: Count<Cells>,
    /// The filled cells fed.
    filled: Count<Cells>,
    smallest: Option<f64>,
    largest: Option<f64>,
    /// The first error of the group, in the order of the rows.
    error: Option<FormulaError>,
}

impl Total {
    /// Take one cell. A text or a truth value counts as filled, and enters no
    /// other figure.
    pub(super) fn feed(&mut self, value: &CellValue) {
        if is_empty(value) {
            return;
        }
        self.filled = self.filled.incremented();
        match value {
            CellValue::Number(n) => {
                self.sum.add(*n);
                self.numbers = self.numbers.incremented();
                self.smallest = Some(self.smallest.map_or(*n, |m| m.min(*n)));
                self.largest = Some(self.largest.map_or(*n, |m| m.max(*n)));
            }
            CellValue::Error(error) => {
                self.error.get_or_insert_with(|| error.clone());
            }
            _ => {}
        }
    }

    /// The figure of the group, or `None` when no cell gives one. An error
    /// among the numbers is the figure, as in a formula over them. A count
    /// counts it instead.
    pub(super) fn figure(&self, figure: Figure) -> Option<CellValue> {
        if figure == Figure::Count {
            return (self.filled > Count::ZERO).then_some(CellValue::Number(self.filled.as_f64()));
        }
        if let Some(error) = &self.error {
            return Some(CellValue::Error(error.clone()));
        }
        let number = match figure {
            Figure::Sum => (self.numbers > Count::ZERO).then(|| self.sum.total()),
            Figure::Average => {
                (self.numbers > Count::ZERO).then(|| self.sum.total() / self.numbers.as_f64())
            }
            Figure::Smallest => self.smallest,
            Figure::Largest => self.largest,
            Figure::Count => None,
        }?;
        Some(if number.is_finite() {
            CellValue::Number(number)
        } else {
            CellValue::Error(FormulaError::NumError)
        })
    }
}

/// Whether a cell counts as empty: it holds nothing, or a formula in it gives
/// an empty text.
pub(super) fn is_empty(value: &CellValue) -> bool {
    match value {
        CellValue::Empty => true,
        CellValue::Text(text) => text.is_empty(),
        _ => false,
    }
}

/// `part` as a share of `whole`. No whole, or a whole of zero, gives no share.
pub(super) fn share(part: CellValue, whole: Option<CellValue>) -> Option<CellValue> {
    match (part, whole?) {
        (CellValue::Error(error), _) | (_, CellValue::Error(error)) => {
            Some(CellValue::Error(error))
        }
        (CellValue::Number(part), CellValue::Number(whole)) if whole != 0.0 => {
            Some(CellValue::Number(part / whole))
        }
        _ => None,
    }
}
