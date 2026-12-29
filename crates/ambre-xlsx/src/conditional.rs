//! The conditional formats of a sheet as Excel states them, and the formula
//! text Excel needs beside each text test
//! (`2-Trame/features/ambre-spec-trame-import-export.md`).
//!
//! The model keeps the tests Trame draws: a comparison of the cell's value,
//! a text search, a formula, and the blank and error tests. It keeps the
//! colour scales, the bars and the rankings too. A reader drops the icon sets
//! and counts each.

use ambre_core::{Count, NarrowCount, Rgb, Weight};
use serde::{Deserialize, Serialize};

use crate::cellref::{CellRange, CellRef};

/// One conditional format: the ranges it covers, its rank among the rules of
/// its sheet, its test and the style it draws.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConditionalFormat {
    /// The ranges of its `sqref`, each a rectangle, in the order Excel wrote.
    /// A formula is written for the top-left cell of the first one.
    pub ranges: Vec<CellRange>,
    /// Excel's `priority`: the lowest rules first.
    pub priority: u32,
    pub test: Condition,
    pub highlight: Highlight,
}

/// What a conditional format tests. Each operand is the text of an Excel
/// formula, without its `=`: a number, a quoted text or an expression.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Condition {
    /// A `cellIs` rule: the cell's value against one operand, or two for
    /// the two range operators.
    Compare {
        op: CellIs,
        first: String,
        /// The upper operand of a range; empty otherwise.
        second: String,
    },
    /// The cell's text holds this text, whatever its case.
    Contains(String),
    /// The cell's text starts with this text, whatever its case.
    BeginsWith(String),
    /// An `expression` rule: a formula that holds, written for the top-left
    /// cell of the first range.
    Expression(String),
    /// The cell holds nothing but blanks.
    Blank,
    /// The cell holds more than blanks.
    NotBlank,
    /// The cell holds an error.
    Error,
    /// A `colorScale` rule: a colour on the lowest number, one on the highest,
    /// and one on the median for a scale of three.
    Scale {
        low: Rgb,
        middle: Option<Rgb>,
        high: Rgb,
    },
    /// A `dataBar` rule: a bar from zero to the number.
    Bar(Rgb),
    /// A `top10` rule: the highest or the lowest numbers.
    Ranking {
        end: RankEnd,
        unit: RankUnit,
        rank: Count<ExcelRanks>,
    },
}

/// The numbers a ranking marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RankEnd {
    Highest,
    Lowest,
}

/// What the rank of a ranking counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RankUnit {
    Cells,
    /// A share of the numbers, in percent.
    Percent,
}

/// The rank of a `top10` rule, in the unit of the rule.
pub enum ExcelRanks {}

impl NarrowCount for ExcelRanks {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ExcelRanks");
}

/// The operators of a `cellIs` rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CellIs {
    Between,
    NotBetween,
    Equal,
    NotEqual,
    Greater,
    Less,
    GreaterOrEqual,
    LessOrEqual,
}

impl CellIs {
    /// The operator an `operator` attribute names, or `None` for a word the
    /// schema does not list.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        Some(match word {
            "between" => Self::Between,
            "notBetween" => Self::NotBetween,
            "equal" => Self::Equal,
            "notEqual" => Self::NotEqual,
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
            Self::NotBetween => "notBetween",
            Self::Equal => "equal",
            Self::NotEqual => "notEqual",
            Self::Greater => "greaterThan",
            Self::Less => "lessThan",
            Self::GreaterOrEqual => "greaterThanOrEqual",
            Self::LessOrEqual => "lessThanOrEqual",
        }
    }

    /// Whether the operator takes two operands.
    #[must_use]
    pub const fn is_range(self) -> bool {
        matches!(self, Self::Between | Self::NotBetween)
    }
}

/// The style a matching rule draws: Excel's differential format, of which
/// Trame keeps the text colour, the fill and the weight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Highlight {
    pub fg: Option<Rgb>,
    pub bg: Option<Rgb>,
    pub weight: Weight,
}

impl Condition {
    /// The formula Excel evaluates for a text or a blank test, written for
    /// the cell `at`. Excel reads the formula, not the `text` attribute, so
    /// the writer must spell it. `None` for the tests whose operands are
    /// their formulas.
    #[must_use]
    pub fn implied_formula(&self, at: CellRef) -> Option<String> {
        Some(match self {
            Self::Contains(text) => format!("NOT(ISERROR(SEARCH({},{at})))", quoted(text)),
            Self::BeginsWith(text) => {
                let text = quoted(text);
                format!("LEFT({at},LEN({text}))={text}")
            }
            Self::Blank => format!("LEN(TRIM({at}))=0"),
            Self::NotBlank => format!("LEN(TRIM({at}))>0"),
            Self::Error => format!("ISERROR({at})"),
            Self::Compare { .. }
            | Self::Expression(_)
            | Self::Scale { .. }
            | Self::Bar(_)
            | Self::Ranking { .. } => return None,
        })
    }
}

/// `text` as an Excel string literal: in quotes, each quote doubled.
#[must_use]
pub fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\"\""))
}

/// The text an Excel string literal spells, or `None` for a formula that is
/// no single literal.
#[must_use]
pub fn unquoted(formula: &str) -> Option<String> {
    let inner = formula.trim().strip_prefix('"')?.strip_suffix('"')?;
    // A lone quote inside would end the literal early: the text is more.
    let lone = inner.replace("\"\"", "").contains('"');
    (!lone).then(|| inner.replace("\"\"", "\""))
}

/// The tests of the conditional formats.
#[cfg(test)]
#[path = "conditional_tests.rs"]
mod tests;
