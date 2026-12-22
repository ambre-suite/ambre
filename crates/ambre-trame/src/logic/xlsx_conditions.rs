// ambre-trame/src/logic/xlsx_conditions.rs
// The conditional formats across the Excel import and export
// (`trame-import-export`, `TRAME-IO-136` to `TRAME-IO-138`).
//
// Excel tests a cell with an operator and formulas written for the top-left
// cell of the rule's first range. Trame tests it with a kind and operands
// written for the top-left cell of its one rectangle. Each direction maps one
// onto the other, and says what it could not keep.

use super::CellRect;
use super::cond_formats::Conditional;
use super::xlsx_export::excel_ref;
use super::xlsx_rules::clipped;
use crate::logic::formula::text::{CellText, SourceForm};
use crate::logic::formula::types::finite_number;
use crate::message::{CondFormatKind, CondFormatPriority, CondStyle, literal_of};
use crate::message::{TrameConstruct, TrameReport};
use ambre_bus::interop::{Occurrences, Outcome};
use ambre_core::index::Delta;
use ambre_core::{Count, Rank};
use ambre_xlsx::book::QUOTE_PREFIX;
use ambre_xlsx::cellref::{CellRange, CellRef};
use ambre_xlsx::conditional::{CellIs, Condition, ConditionalFormat, Highlight, quoted, unquoted};
use ambre_xlsx::formula::{Formula, shift};
use ambre_xlsx::report::XlsxConstruct;

/// One conditional format an Excel sheet brings, placed on the grid, its
/// formula operands in the form a user types.
#[derive(Debug, Clone)]
pub(super) struct ImportedCondition {
    pub(super) rect: CellRect,
    pub(super) rule: CondFormatKind,
    pub(super) style: CondStyle,
    pub(super) priority: Rank<CondFormatPriority>,
}

/// The Trame conditional formats of an Excel sheet. Each Excel rule becomes
/// one per range of its `sqref`, clipped to the grid, its formulas moved to
/// that range's top-left cell. A range that starts past the grid is dropped,
/// and so is every range of a rule whose formula Trame cannot run. The
/// report counts each one (`TRAME-IO-136`). A `$` anchor is dropped, as a
/// cell's is, and counted once per rule.
pub(super) fn sheet_conditions(
    rules: &[ConditionalFormat],
    report: &mut TrameReport,
) -> Vec<ImportedCondition> {
    let mut placed = Vec::new();
    for rule in rules {
        let Some(origin) = rule.ranges.first().map(|r| r.first()) else {
            continue;
        };
        let style = CondStyle {
            fg: rule.highlight.fg,
            bg: rule.highlight.bg,
            bold: rule.highlight.weight,
        };
        let priority = Rank::new(i64::from(rule.priority));
        let anchored = std::cell::Cell::new(Outcome::Carried);
        placed.extend(rule.ranges.iter().filter_map(|range| {
            Some(ImportedCondition {
                rect: clipped(*range)?,
                rule: trame_kind(&rule.test, origin, range.first(), &anchored)?,
                style,
                priority,
            })
        }));
        if anchored.get() == Outcome::Approximated {
            report.record(
                TrameConstruct::Excel(XlsxConstruct::AbsoluteReference),
                Outcome::Approximated,
            );
        }
    }
    let ranges = Count::<Occurrences>::of(rules.iter().map(|rule| rule.ranges.len()).sum());
    report.record_count(
        TrameConstruct::Excel(XlsxConstruct::ConditionalFormat),
        Outcome::Dropped,
        ranges.minus(Count::of(placed.len())),
    );
    placed
}

/// The Trame kind of the Excel test `test`, written for `origin` and moved
/// to `at`. An operator Trame has no kind for becomes the formula it
/// stands for. `None` when a formula is one Trame cannot run. `anchored`
/// turns approximated when a formula lost a `$` anchor.
fn trame_kind(
    test: &Condition,
    origin: CellRef,
    at: CellRef,
    anchored: &std::cell::Cell<Outcome>,
) -> Option<CondFormatKind> {
    let moved = |formula: &str| {
        shift(
            formula,
            Delta::new(i64::from(at.row.get()) - i64::from(origin.row.get())),
            Delta::new(i64::from(at.col.get()) - i64::from(origin.col.get())),
        )
    };
    let operand = |formula: &str| -> Option<String> {
        if finite_number(formula.trim()).is_some() {
            return Some(formula.trim().to_owned());
        }
        match unquoted(formula) {
            Some(text) => Some(literal(&text)),
            None => trame_formula(&moved(formula), anchored),
        }
    };
    let expression = |excel: String| {
        Some(CondFormatKind::Formula(CellText::<SourceForm>::new(
            trame_formula(&moved(&excel), anchored)?,
        )))
    };
    Some(match test {
        Condition::Compare { op, first, second } => match op {
            CellIs::Greater => CondFormatKind::GreaterThan(operand(first)?),
            CellIs::Less => CondFormatKind::LessThan(operand(first)?),
            CellIs::Equal => CondFormatKind::Equal(operand(first)?),
            CellIs::Between => CondFormatKind::Between {
                low: operand(first)?,
                high: operand(second)?,
            },
            CellIs::NotEqual => expression(format!("{origin}<>({first})"))?,
            CellIs::GreaterOrEqual => expression(format!("{origin}>=({first})"))?,
            CellIs::LessOrEqual => expression(format!("{origin}<=({first})"))?,
            CellIs::NotBetween => expression(format!(
                "OR({origin}<MIN({first},{second}),{origin}>MAX({first},{second}))"
            ))?,
        },
        Condition::Contains(text) => CondFormatKind::Contains(literal(text)),
        Condition::BeginsWith(text) => CondFormatKind::StartsWith(literal(text)),
        Condition::Expression(excel) => expression(excel.clone())?,
        Condition::Blank => CondFormatKind::IsEmpty,
        Condition::NotBlank => CondFormatKind::IsNotEmpty,
        Condition::Error => CondFormatKind::IsError,
    })
}

/// The Trame text of the Excel formula `excel`, `=` first, or `None` for a
/// formula Trame cannot run. `anchored` turns approximated when a `$`
/// anchor was dropped on the way.
fn trame_formula(excel: &str, anchored: &std::cell::Cell<Outcome>) -> Option<String> {
    let mut scratch = ambre_xlsx::Report::default();
    let formula = Formula::from_excel(excel, None, &mut scratch).ok()?;
    let lost = scratch
        .count(
            XlsxConstruct::AbsoluteReference,
            ambre_xlsx::report::Outcome::Approximated,
        )
        .get();
    if lost > 0 {
        anchored.set(Outcome::Approximated);
    }
    formula.ambre().map(str::to_owned)
}

/// `text` as a literal operand. A text that opens with `=` or with the quote
/// prefix gains the prefix, so no reader takes it for a formula.
fn literal(text: &str) -> String {
    if text.starts_with('=') || text.starts_with(QUOTE_PREFIX) {
        format!("{QUOTE_PREFIX}{text}")
    } else {
        text.to_owned()
    }
}

/// The Excel conditional format of `rule`, the `rank`-th of its sheet.
/// `excel_formula` gives the Excel text of a stored formula, or `None` when
/// it no longer parses. `None` for a rule Excel cannot state
/// (`TRAME-IO-137`).
pub(super) fn excel_condition(
    rule: &Conditional,
    rank: u32,
    excel_formula: &dyn Fn(&str) -> Option<String>,
) -> Option<ConditionalFormat> {
    let anchor = excel_ref(rule.rect.top_left)?;
    let range = CellRange::spanning(anchor, excel_ref(rule.rect.bottom_right)?);
    let operand = |text: &str| -> Option<String> {
        if text.starts_with('=') {
            return excel_formula(text);
        }
        let text = literal_of(text);
        if finite_number(text).is_some() {
            return Some(text.trim().to_owned());
        }
        Some(quoted(text))
    };
    let compare = |op, first: &str, second: &str| -> Option<Condition> {
        Some(Condition::Compare {
            op,
            first: operand(first)?,
            second: if op.is_range() {
                operand(second)?
            } else {
                String::new()
            },
        })
    };
    // A text test on a formula operand has no `text` attribute: it leaves
    // as the expression Excel would imply.
    let search = |needle: &str, starts: bool| -> Option<Condition> {
        if !needle.starts_with('=') {
            let text = literal_of(needle).to_owned();
            return Some(if starts {
                Condition::BeginsWith(text)
            } else {
                Condition::Contains(text)
            });
        }
        let needle = excel_formula(needle)?;
        Some(Condition::Expression(if starts {
            format!("LEFT({anchor},LEN({needle}))={needle}")
        } else {
            format!("NOT(ISERROR(SEARCH({needle},{anchor})))")
        }))
    };
    let test = match &rule.rule {
        CondFormatKind::GreaterThan(v) => compare(CellIs::Greater, v, "")?,
        CondFormatKind::LessThan(v) => compare(CellIs::Less, v, "")?,
        CondFormatKind::Equal(v) => compare(CellIs::Equal, v, "")?,
        CondFormatKind::Between { low, high } => compare(CellIs::Between, low, high)?,
        CondFormatKind::Contains(v) => search(v, false)?,
        CondFormatKind::StartsWith(v) => search(v, true)?,
        CondFormatKind::Formula(source) => Condition::Expression(excel_formula(source.as_str())?),
        CondFormatKind::IsEmpty => Condition::Blank,
        CondFormatKind::IsNotEmpty => Condition::NotBlank,
        CondFormatKind::IsError => Condition::Error,
        _ => return None,
    };
    Some(ConditionalFormat {
        ranges: vec![range],
        priority: rank,
        test,
        highlight: Highlight {
            fg: rule.style.fg,
            bg: rule.style.bg,
            weight: rule.style.bold,
        },
    })
}

#[cfg(test)]
#[path = "xlsx_conditions_tests.rs"]
mod tests;
