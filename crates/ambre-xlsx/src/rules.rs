//! The data rules of a sheet as Excel states them: the data validations, and
//! their read and write (`2-Trame/features/ambre-spec-trame-import-export.md`).
//!
//! The model keeps the kinds Trame stores: a list of values or from a
//! reference, a decimal, whole-number or date comparison, and a text length.
//! A reader drops any other kind and counts it; nothing here knows a Trame
//! document.

use serde::{Deserialize, Serialize};

use crate::cellref::CellRange;

/// One data validation: the ranges it covers, the values it admits, what a
/// refused value does and the message Excel shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DataValidation {
    /// The ranges of its `sqref`, each a rectangle, in the order Excel wrote.
    pub ranges: Vec<CellRange>,
    pub rule: ValidationRule,
    pub on_invalid: ErrorStyle,
    /// The text of the error alert, empty when the file holds none.
    pub message: String,
}

/// The values a validation admits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ValidationRule {
    /// One of the listed values, as `"a,b,c"` spells them.
    List(Vec<String>),
    /// A number that meets the comparison.
    Decimal(Comparison),
    /// A whole number that meets the comparison.
    Whole(Comparison),
    /// A text whose length in characters meets the comparison.
    TextLength(Comparison),
    /// A date whose serial meets the comparison.
    Date(Comparison),
    /// One of the values the cells of a reference hold, as the file spells
    /// the reference: `Sheet2!$A$1:$A$9`.
    ListRef(String),
}

/// A comparison against one operand, or two for `Between`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Comparison {
    pub op: CompareOp,
    pub first: f64,
    /// The upper operand of `Between`; the same as `first` otherwise.
    pub second: f64,
}

/// The operators of a validation Trame keeps. Excel's `notBetween` and
/// `notEqual` are dropped on a read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompareOp {
    /// From `first` to `second`, both ends admitted.
    Between,
    Equal,
    Greater,
    Less,
    GreaterOrEqual,
    LessOrEqual,
}

impl CompareOp {
    /// The operator an `operator` attribute names; Excel's default is
    /// `between`. `None` for an operator Trame does not keep.
    #[must_use]
    pub fn parse(word: Option<&str>) -> Option<Self> {
        Some(match word.unwrap_or("between") {
            "between" => Self::Between,
            "equal" => Self::Equal,
            "greaterThan" => Self::Greater,
            "lessThan" => Self::Less,
            "greaterThanOrEqual" => Self::GreaterOrEqual,
            "lessThanOrEqual" => Self::LessOrEqual,
            _ => return None,
        })
    }

    /// The word of the `operator` attribute.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Between => "between",
            Self::Equal => "equal",
            Self::Greater => "greaterThan",
            Self::Less => "lessThan",
            Self::GreaterOrEqual => "greaterThanOrEqual",
            Self::LessOrEqual => "lessThanOrEqual",
        }
    }
}

/// What Excel does with a value its validation refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ErrorStyle {
    /// Refuse the value.
    Stop,
    /// Ask, and keep the value on a yes.
    Warning,
    /// Inform, and keep the value.
    Information,
}

impl ErrorStyle {
    /// The style the `errorStyle` and `showErrorMessage` attributes name.
    /// Excel's default is `stop`. A validation that shows no alert refuses
    /// nothing, so it reads as `Information`.
    #[must_use]
    pub fn parse(word: Option<&str>, show_alert: Option<&str>) -> Self {
        let silent = matches!(show_alert, None | Some("0" | "false"));
        match word {
            _ if silent => Self::Information,
            Some("information") => Self::Information,
            Some("warning") => Self::Warning,
            _ => Self::Stop,
        }
    }

    /// The word of the `errorStyle` attribute.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Stop => "stop",
            Self::Warning => "warning",
            Self::Information => "information",
        }
    }
}

/// The text of a list rule's `formula1`: the values in quotes, comma
/// separated. A value that holds a comma or a quote cannot be spelled.
#[must_use]
pub fn list_formula(values: &[String]) -> Option<String> {
    values
        .iter()
        .all(|v| !v.contains([',', '"']))
        .then(|| format!("\"{}\"", values.join(",")))
}

/// The values a list rule's `formula1` spells, or `None` for a formula that
/// is no quoted list (a range or a name).
#[must_use]
pub fn list_values(formula: &str) -> Option<Vec<String>> {
    let inner = formula.trim().strip_prefix('"')?.strip_suffix('"')?;
    Some(inner.split(',').map(|v| v.trim().to_owned()).collect())
}

/// The tests of the data rules.
#[cfg(test)]
#[path = "rules_tests.rs"]
mod tests;
