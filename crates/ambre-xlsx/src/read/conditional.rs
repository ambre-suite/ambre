//! The read of a sheet's `conditionalFormatting` elements into the model.

use ambre_core::{Count, Rgb, Weight};
use quick_xml::events::BytesStart;

use super::sheet::SheetContext;
use crate::cellref::CellRange;
use crate::conditional::{
    CellIs, Condition, ConditionalFormat, Highlight, RankEnd, RankUnit, unquoted,
};
use crate::model::Sheet;
use crate::report::{Outcome, Report, XlsxConstruct};
use crate::xml::{self, XmlError};

/// The most characters of formula text a rule keeps, as a cell's formula.
const MAX_RULE_TEXT: usize = 8_192;

/// The most ends or colours one scale keeps: the schema allows three.
const MAX_STOPS: usize = 4;

/// The style of a rule that names none.
const PLAIN: Highlight = Highlight {
    fg: None,
    bg: None,
    weight: Weight::Regular,
};

/// The reader of the conditional formats of one sheet.
#[derive(Debug, Default)]
pub(super) struct ConditionReader {
    /// The `sqref` of the `conditionalFormatting` the reader stands in. An
    /// extension's block states its ranges in a child the reader skips, so its
    /// rules have no range.
    sqref: Option<String>,
    rule: Option<PendingCondition>,
    /// The bars kept whose other half is still to come, each by the `id` that
    /// names it and with its colour. The extension of the sheet holds it.
    bars: Vec<(String, Rgb)>,
}

/// Whether an element closes at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Closing {
    AtOnce,
    Later,
}

impl ConditionReader {
    /// Take the start of the element `e` in. An element of no conditional
    /// format changes nothing.
    pub(super) fn open(
        &mut self,
        e: &BytesStart<'_>,
        closing: Closing,
        context: &SheetContext<'_>,
        sheet: &mut Sheet,
        report: &mut Report,
    ) -> Result<(), XmlError> {
        match (e.local_name().as_ref(), &mut self.rule) {
            ("conditionalFormatting", _) if closing == Closing::Later => {
                self.sqref = Some(xml::attr(e, "sqref")?.unwrap_or_default());
            }
            ("cfRule", _) => {
                self.rule = Some(PendingCondition::start(e)?);
                if closing == Closing::AtOnce {
                    self.finish(context, sheet, report);
                }
            }
            ("formula", Some(rule)) if closing == Closing::Later => rule.open_formula(),
            ("id", Some(rule)) if closing == Closing::Later => rule.place = RuleText::BarId,
            ("dataBar", Some(rule)) => rule.solid = Solid::read(e)?,
            ("negativeFillColor", Some(rule)) => {
                rule.below = context.palette.color(&xml::Element::of(e)?);
            }
            ("cfvo", Some(rule)) if rule.ends.len() < MAX_STOPS => {
                rule.ends.push(End::read(e)?);
            }
            ("color", Some(rule)) if rule.colours.len() < MAX_STOPS => {
                let element = xml::Element::of(e)?;
                rule.colours.extend(context.palette.color(&element));
            }
            _ => {}
        }
        Ok(())
    }

    /// Take the end of the element `name` in.
    pub(super) fn close(
        &mut self,
        name: &str,
        context: &SheetContext<'_>,
        sheet: &mut Sheet,
        report: &mut Report,
    ) {
        match name {
            "formula" | "id" => {
                if let Some(rule) = &mut self.rule {
                    rule.place = RuleText::Outside;
                }
            }
            "cfRule" => self.finish(context, sheet, report),
            "conditionalFormatting" => self.sqref = None,
            _ => {}
        }
    }

    /// Append `text` to what the reader stands in.
    pub(super) fn push(&mut self, text: &str) {
        if let Some(rule) = &mut self.rule {
            rule.push(text);
        }
    }

    /// Keep the rule closed, or count it dropped when its kind is one Trame
    /// does not draw. One that lost a part is counted approximated. A bar is
    /// counted with its other half, which says how Excel draws it.
    fn finish(&mut self, context: &SheetContext<'_>, sheet: &mut Sheet, report: &mut Report) {
        let Some(rule) = self.rule.take() else {
            return;
        };
        if let Some(at) = self
            .bars
            .iter()
            .position(|(id, _)| rule.id.as_ref() == Some(id))
        {
            let (_, colour) = self.bars.swap_remove(at);
            report.record(XlsxConstruct::ConditionalFormat, rule.bar_outcome(colour));
            return;
        }
        let half = (!rule.other_half.is_empty()).then(|| rule.other_half.clone());
        let Some((kept, outcome)) = rule.finish(self.sqref.as_deref(), context.dxfs) else {
            report.record(XlsxConstruct::ConditionalFormat, Outcome::Dropped);
            return;
        };
        match (half, &kept.test) {
            (Some(id), Condition::Bar(colour)) => self.bars.push((id, *colour)),
            _ => report.record(XlsxConstruct::ConditionalFormat, outcome),
        }
        sheet.conditional_formats.push(kept);
    }

    /// Count the bars whose other half never came.
    pub(super) fn end(&mut self, report: &mut Report) {
        for _ in self.bars.drain(..) {
            report.record(XlsxConstruct::ConditionalFormat, Outcome::Approximated);
        }
    }
}

/// Where the text of a rule goes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum RuleText {
    #[default]
    Outside,
    Formula,
    /// The `id` of the other half of a bar.
    BarId,
}

/// Where a scale puts a colour, or a bar one of its ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    /// The lowest number.
    Lowest,
    /// The highest number.
    Highest,
    /// The median.
    Median,
    /// The lower of zero and the lowest number.
    AutoLowest,
    /// The higher of zero and the highest number.
    AutoHighest,
    /// A number, a formula or another share, which Trame does not keep.
    Other,
}

impl End {
    fn read(e: &BytesStart<'_>) -> Result<Self, XmlError> {
        let half = |val: Option<String>| val.and_then(|v| v.parse::<f64>().ok()) == Some(50.0);
        Ok(match xml::attr(e, "type")?.as_deref() {
            Some("min") => Self::Lowest,
            Some("max") => Self::Highest,
            Some("autoMin") => Self::AutoLowest,
            Some("autoMax") => Self::AutoHighest,
            Some("percentile") if half(xml::attr(e, "val")?) => Self::Median,
            _ => Self::Other,
        })
    }
}

/// How Excel fills a bar.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Solid {
    /// In a gradient, or without the number beside it.
    #[default]
    No,
    /// Of one colour, and another one below zero unless both are the same.
    Above,
    /// Of one colour, below zero too, as Trame does.
    Throughout,
}

impl Solid {
    fn read(e: &BytesStart<'_>) -> Result<Self, XmlError> {
        let off = |v: Option<String>| matches!(v.as_deref(), Some("0" | "false"));
        let solid = off(xml::attr(e, "gradient")?) && !off(xml::attr(e, "showValue")?);
        let same = is_on(xml::attr(e, "negativeBarColorSameAsPositive")?.as_deref());
        Ok(match (solid, same) {
            (false, _) => Self::No,
            (true, false) => Self::Above,
            (true, true) => Self::Throughout,
        })
    }
}

/// Whether a flag of the schema is set.
fn is_on(value: Option<&str>) -> bool {
    matches!(value, Some("1" | "true"))
}

/// A `cfRule` element being read: its attributes, then its children.
#[derive(Debug, Default)]
struct PendingCondition {
    kind: Option<String>,
    /// The name of an extension's rule, which its other half states.
    id: Option<String>,
    op: Option<String>,
    text: Option<String>,
    dxf: Option<usize>,
    priority: Option<u32>,
    bottom: Option<String>,
    percent: Option<String>,
    rank: Option<u32>,
    formulas: Vec<String>,
    ends: Vec<End>,
    colours: Vec<Rgb>,
    solid: Solid,
    /// The colour of a bar below zero.
    below: Option<Rgb>,
    /// The `id` of the other half of a bar, empty for none.
    other_half: String,
    place: RuleText,
}

impl PendingCondition {
    /// The rule `e` opens.
    fn start(e: &BytesStart<'_>) -> Result<Self, XmlError> {
        Ok(Self {
            kind: xml::attr(e, "type")?,
            id: xml::attr(e, "id")?,
            op: xml::attr(e, "operator")?,
            text: xml::attr(e, "text")?,
            dxf: xml::attr(e, "dxfId")?.and_then(|v| v.parse().ok()),
            priority: xml::attr(e, "priority")?.and_then(|v| v.parse().ok()),
            bottom: xml::attr(e, "bottom")?,
            percent: xml::attr(e, "percent")?,
            rank: xml::attr(e, "rank")?.and_then(|v| v.parse().ok()),
            ..Self::default()
        })
    }

    /// Open a `formula` of the rule.
    fn open_formula(&mut self) {
        self.place = RuleText::Formula;
        if self.formulas.len() < 3 {
            self.formulas.push(String::new());
        }
    }

    /// Append `text` to the part the reader stands in.
    fn push(&mut self, text: &str) {
        let slot = match self.place {
            RuleText::Outside => None,
            RuleText::Formula => self.formulas.last_mut(),
            RuleText::BarId => Some(&mut self.other_half),
        };
        if let Some(slot) = slot
            && slot.len() + text.len() <= MAX_RULE_TEXT
        {
            slot.push_str(text);
        }
    }

    /// How faithfully Trame draws the bar of `colour` whose extension this is.
    fn bar_outcome(&self, colour: Rgb) -> Outcome {
        let one_colour = match self.solid {
            Solid::No => false,
            Solid::Above => self.below == Some(colour),
            Solid::Throughout => true,
        };
        if one_colour && self.ends == [End::AutoLowest, End::AutoHighest] {
            Outcome::Carried
        } else {
            Outcome::Approximated
        }
    }

    /// The scale of the rule, and how faithfully it read. A scale with an end
    /// on another number than Trame's is approximated.
    fn scale(&self) -> Option<(Condition, Outcome)> {
        let (low, middle, high, ends): (_, _, _, &[End]) = match self.colours[..] {
            [low, high] => (low, None, high, &[End::Lowest, End::Highest]),
            [low, middle, high] => (
                low,
                Some(middle),
                high,
                &[End::Lowest, End::Median, End::Highest],
            ),
            _ => return None,
        };
        let outcome = if self.ends == ends {
            Outcome::Carried
        } else {
            Outcome::Approximated
        };
        Some((Condition::Scale { low, middle, high }, outcome))
    }

    /// The rule read over `sqref`, its style taken from `dxfs`, and how
    /// faithfully it read. `None` for a kind Trame does not draw, or a rule
    /// with no range: the caller reports it dropped.
    fn finish(
        self,
        sqref: Option<&str>,
        dxfs: &[(Highlight, Outcome)],
    ) -> Option<(ConditionalFormat, Outcome)> {
        let ranges: Vec<CellRange> = sqref?
            .split_whitespace()
            .map(CellRange::parse)
            .collect::<Option<_>>()?;
        if ranges.is_empty() {
            return None;
        }
        let first = self.formulas.first().cloned().unwrap_or_default();
        let literal = |text: Option<String>| text.or_else(|| unquoted(&first));
        let (highlight, styled) = self
            .dxf
            .and_then(|id| dxfs.get(id).copied())
            .unwrap_or((PLAIN, Outcome::Carried));
        // Excel reads the numbers of every range as one list, and Trame makes
        // one rule per range.
        let over_ranges = |outcome| {
            if ranges.len() > 1 {
                Outcome::Approximated
            } else {
                outcome
            }
        };
        let (test, outcome) = match self.kind.as_deref()? {
            "cellIs" => {
                let op = CellIs::parse(self.op.as_deref()?)?;
                let second = self.formulas.get(1).cloned().unwrap_or_default();
                if first.is_empty() || (op.is_range() && second.is_empty()) {
                    return None;
                }
                (Condition::Compare { op, first, second }, styled)
            }
            "containsText" => (Condition::Contains(literal(self.text)?), styled),
            "beginsWith" => (Condition::BeginsWith(literal(self.text)?), styled),
            "expression" if !first.is_empty() => (Condition::Expression(first), styled),
            "containsBlanks" => (Condition::Blank, styled),
            "notContainsBlanks" => (Condition::NotBlank, styled),
            "containsErrors" => (Condition::Error, styled),
            "colorScale" => {
                let (scale, outcome) = self.scale()?;
                (scale, over_ranges(outcome))
            }
            // Without its other half, a bar starts at the lowest number, in a
            // gradient.
            "dataBar" => (
                Condition::Bar(*self.colours.first()?),
                Outcome::Approximated,
            ),
            "top10" => {
                let ranking = Condition::Ranking {
                    end: if is_on(self.bottom.as_deref()) {
                        RankEnd::Lowest
                    } else {
                        RankEnd::Highest
                    },
                    unit: if is_on(self.percent.as_deref()) {
                        RankUnit::Percent
                    } else {
                        RankUnit::Cells
                    },
                    rank: Count::new(self.rank?),
                };
                (ranking, over_ranges(styled))
            }
            _ => return None,
        };
        let highlight = match test {
            Condition::Scale { .. } | Condition::Bar(_) => PLAIN,
            _ => highlight,
        };
        let format = ConditionalFormat {
            ranges,
            priority: self.priority.unwrap_or(u32::MAX),
            test,
            highlight,
        };
        Some((format, outcome))
    }
}
