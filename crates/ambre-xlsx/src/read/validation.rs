//! The read of a sheet's `dataValidation` elements into the model.

use quick_xml::events::BytesStart;

use crate::cellref::CellRange;
use crate::rules::{
    CompareOp, Comparison, DataValidation, ErrorStyle, ValidationRule, list_values,
};
use crate::xml::{self, XmlError};

/// The most characters of formula text a validation keeps. An operand
/// longer than any number or list Trame stores is no rule it reads.
const MAX_RULE_TEXT: usize = 8_192;

/// Which formula of a validation the reader stands in.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum RuleText {
    #[default]
    Outside,
    First,
    Second,
}

/// A `dataValidation` element being read: its attributes, then the text of
/// its two formulas.
#[derive(Debug, Default)]
pub(super) struct PendingValidation {
    kind: Option<String>,
    op: Option<String>,
    style: Option<String>,
    show_alert: Option<String>,
    message: String,
    sqref: String,
    first: String,
    second: String,
    pub(super) place: RuleText,
}

impl PendingValidation {
    /// The validation `e` opens.
    pub(super) fn start(e: &BytesStart<'_>) -> Result<Self, XmlError> {
        Ok(Self {
            kind: xml::attr(e, "type")?,
            op: xml::attr(e, "operator")?,
            style: xml::attr(e, "errorStyle")?,
            show_alert: xml::attr(e, "showErrorMessage")?,
            message: xml::attr(e, "error")?.unwrap_or_default(),
            sqref: xml::attr(e, "sqref")?.unwrap_or_default(),
            ..Self::default()
        })
    }

    /// Append `text` to the formula the reader stands in.
    pub(super) fn push(&mut self, text: &str) {
        let slot = match self.place {
            RuleText::Outside => return,
            RuleText::First => &mut self.first,
            RuleText::Second => &mut self.second,
        };
        if slot.len() + text.len() <= MAX_RULE_TEXT {
            slot.push_str(text);
        }
    }

    /// The validation read, or `None` for a kind, an operator, a range or an
    /// operand Trame does not keep. The caller reports it dropped.
    pub(super) fn finish(self) -> Option<DataValidation> {
        let ranges: Vec<CellRange> = self
            .sqref
            .split_whitespace()
            .map(CellRange::parse)
            .collect::<Option<_>>()?;
        if ranges.is_empty() {
            return None;
        }
        let compare = || -> Option<Comparison> {
            let op = CompareOp::parse(self.op.as_deref())?;
            let first = number(&self.first)?;
            let second = match op {
                CompareOp::Between => number(&self.second)?,
                _ => first,
            };
            (first <= second).then_some(Comparison { op, first, second })
        };
        let rule = match self.kind.as_deref()? {
            "list" => match list_values(&self.first) {
                Some(values) => ValidationRule::List(values),
                None => ValidationRule::ListRef(reference(&self.first)?),
            },
            "date" => ValidationRule::Date(compare()?),
            "decimal" => ValidationRule::Decimal(compare()?),
            "whole" => ValidationRule::Whole(compare()?),
            "textLength" => ValidationRule::TextLength(compare()?),
            _ => return None,
        };
        Some(DataValidation {
            ranges,
            rule,
            on_invalid: ErrorStyle::parse(self.style.as_deref(), self.show_alert.as_deref()),
            message: self.message,
        })
    }
}

/// The reference a list operand spells, without its `=`, or `None` for an
/// empty operand.
fn reference(text: &str) -> Option<String> {
    let text = text.trim();
    let text = text.strip_prefix('=').unwrap_or(text);
    (!text.is_empty()).then(|| text.to_owned())
}

/// The finite number an operand spells, or `None` for a formula.
fn number(text: &str) -> Option<f64> {
    text.trim().parse::<f64>().ok().filter(|n| n.is_finite())
}
