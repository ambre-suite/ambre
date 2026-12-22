//! The read of a sheet's `conditionalFormatting` elements into the model.

use quick_xml::events::BytesStart;

use crate::cellref::CellRange;
use crate::conditional::{CellIs, Condition, ConditionalFormat, Highlight, unquoted};
use crate::report::Outcome;
use crate::xml::{self, XmlError};

/// The most characters of formula text a rule keeps, as a cell's formula.
const MAX_RULE_TEXT: usize = 8_192;

/// A `cfRule` element being read: its attributes, then its formulas.
#[derive(Debug, Default)]
pub(super) struct PendingCondition {
    kind: Option<String>,
    op: Option<String>,
    text: Option<String>,
    dxf: Option<usize>,
    priority: Option<u32>,
    formulas: Vec<String>,
    /// Whether the reader stands in a `formula` of the rule.
    pub(super) in_formula: bool,
}

impl PendingCondition {
    /// The rule `e` opens.
    pub(super) fn start(e: &BytesStart<'_>) -> Result<Self, XmlError> {
        Ok(Self {
            kind: xml::attr(e, "type")?,
            op: xml::attr(e, "operator")?,
            text: xml::attr(e, "text")?,
            dxf: xml::attr(e, "dxfId")?.and_then(|v| v.parse().ok()),
            priority: xml::attr(e, "priority")?.and_then(|v| v.parse().ok()),
            ..Self::default()
        })
    }

    /// Open a `formula` of the rule.
    pub(super) fn open_formula(&mut self) {
        self.in_formula = true;
        if self.formulas.len() < 3 {
            self.formulas.push(String::new());
        }
    }

    /// Append `text` to the formula the reader stands in.
    pub(super) fn push(&mut self, text: &str) {
        if !self.in_formula {
            return;
        }
        if let Some(slot) = self.formulas.last_mut()
            && slot.len() + text.len() <= MAX_RULE_TEXT
        {
            slot.push_str(text);
        }
    }

    /// The rule read over `sqref`, its style taken from `dxfs`, and how
    /// faithfully its style read. `None` for a kind Trame does not draw, or a
    /// rule with no range: the caller reports it dropped.
    pub(super) fn finish(
        self,
        sqref: &str,
        dxfs: &[(Highlight, Outcome)],
    ) -> Option<(ConditionalFormat, Outcome)> {
        let ranges: Vec<CellRange> = sqref
            .split_whitespace()
            .map(CellRange::parse)
            .collect::<Option<_>>()?;
        if ranges.is_empty() {
            return None;
        }
        let first = self.formulas.first().cloned().unwrap_or_default();
        let literal = |text: Option<String>| text.or_else(|| unquoted(&first));
        let test = match self.kind.as_deref()? {
            "cellIs" => {
                let op = CellIs::parse(self.op.as_deref()?)?;
                let second = self.formulas.get(1).cloned().unwrap_or_default();
                if first.is_empty() || (op.is_range() && second.is_empty()) {
                    return None;
                }
                Condition::Compare { op, first, second }
            }
            "containsText" => Condition::Contains(literal(self.text)?),
            "beginsWith" => Condition::BeginsWith(literal(self.text)?),
            "expression" if !first.is_empty() => Condition::Expression(first),
            "containsBlanks" => Condition::Blank,
            "notContainsBlanks" => Condition::NotBlank,
            "containsErrors" => Condition::Error,
            _ => return None,
        };
        let (highlight, outcome) = self.dxf.and_then(|id| dxfs.get(id).copied()).unwrap_or((
            Highlight {
                fg: None,
                bg: None,
                weight: ambre_core::Weight::Regular,
            },
            Outcome::Carried,
        ));
        Some((
            ConditionalFormat {
                ranges,
                priority: self.priority.unwrap_or(u32::MAX),
                test,
                highlight,
            },
            outcome,
        ))
    }
}
