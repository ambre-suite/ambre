// ambre-trame/src/logic/xlsx_rules.rs
// The data validations across the Excel import and export
// (`trame-import-export`, `TRAME-IO-128` to `TRAME-IO-130`).
//
// Excel states a rule as an operator and one or two operands; Trame stores a
// range with its two limits. Each direction maps one onto the other, and says
// what it could not keep.

use super::validations::Validation;
use super::xlsx_export::excel_ref;
use super::{CellPos, CellRect};
use crate::message::{NumberBounds, RangeBounds, ValidationKind, ValidationOnInvalid};
use crate::message::{TrameConstruct, TrameReport};
use crate::{TOTAL_COLS, TOTAL_ROWS};
use ambre_bus::interop::{Occurrences, Outcome};
use ambre_core::Count;
use ambre_core::index::{Len, Pos};
use ambre_core::{Bounded, Char};
use ambre_xlsx::cellref::CellRange;
use ambre_xlsx::report::XlsxConstruct;
use ambre_xlsx::rules::{CompareOp, Comparison, DataValidation, ErrorStyle, ValidationRule};

/// How an exported rule reached the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Fidelity {
    /// Excel states the rule as Trame does.
    Exact,
    /// Excel has no exclusive range: the rule leaves with its ends admitted.
    EndsAdmitted,
}

/// The Trame validations of an Excel sheet, in the order the file states
/// them, so a later rule replaces an earlier one it overlaps. Each Excel rule
/// becomes one per range of its `sqref`, clipped to the grid. A range that
/// starts past the grid is dropped, and so is every range of a rule whose
/// operands state no range Trame stores. The report counts each one
/// (`TRAME-IO-128`).
pub(super) fn sheet_validations(
    rules: &[DataValidation],
    report: &mut TrameReport,
) -> Vec<Validation> {
    let mut placed = Vec::new();
    for rule in rules {
        let Some(kind) = kind_of(&rule.rule) else {
            continue;
        };
        let on_invalid = match rule.on_invalid {
            ErrorStyle::Stop => ValidationOnInvalid::Reject,
            ErrorStyle::Warning => ValidationOnInvalid::Warn,
            ErrorStyle::Information => ValidationOnInvalid::Info,
        };
        placed.extend(rule.ranges.iter().filter_map(|range| {
            Some(Validation {
                rect: clipped(*range)?,
                kind: kind.clone(),
                on_invalid,
                message: rule.message.clone(),
            })
        }));
    }
    let ranges = Count::<Occurrences>::of(rules.iter().map(|rule| rule.ranges.len()).sum());
    report.record_count(
        TrameConstruct::Excel(XlsxConstruct::DataValidation),
        Outcome::Dropped,
        ranges.minus(Count::of(placed.len())),
    );
    placed
}

/// The Excel validation a Trame validation leaves as, and how faithfully.
/// `None` for a rule that admits every value, which Excel need not carry
/// (`TRAME-IO-129`).
pub(super) fn excel_validation(rule: &Validation) -> Option<(DataValidation, Fidelity)> {
    let (excel, fidelity) = match &rule.kind {
        ValidationKind::List(values) => (ValidationRule::List(values.clone()), Fidelity::Exact),
        ValidationKind::NumberRange { limits, bounds } => {
            let (cmp, fidelity) = comparison(*limits, *bounds);
            (ValidationRule::Decimal(cmp), fidelity)
        }
        ValidationKind::NumberInteger { limits, bounds } => {
            let (cmp, fidelity) = comparison(*limits, *bounds);
            (ValidationRule::Whole(cmp), fidelity)
        }
        ValidationKind::TextLength { min, max } => {
            let len = |n: Len<Char>| n.get() as f64;
            let cmp = match (min, max) {
                (Some(min), Some(max)) => between(len(*min), len(*max)),
                (Some(min), None) => single(CompareOp::GreaterOrEqual, len(*min)),
                (None, Some(max)) => single(CompareOp::LessOrEqual, len(*max)),
                (None, None) => return None,
            };
            (ValidationRule::TextLength(cmp), Fidelity::Exact)
        }
        _ => return None,
    };
    let first = excel_ref(rule.rect.top_left)?;
    let last = excel_ref(rule.rect.bottom_right)?;
    let on_invalid = match rule.on_invalid {
        ValidationOnInvalid::Reject => ErrorStyle::Stop,
        ValidationOnInvalid::Warn => ErrorStyle::Warning,
        ValidationOnInvalid::Info => ErrorStyle::Information,
    };
    Some((
        DataValidation {
            ranges: vec![CellRange::spanning(first, last)],
            rule: excel,
            on_invalid,
            message: rule.message.clone(),
        },
        fidelity,
    ))
}

/// The Trame kind of an Excel rule. `None` for operands that state no range:
/// a `between` whose upper operand is the lower, or a length no text has.
fn kind_of(rule: &ValidationRule) -> Option<ValidationKind> {
    Some(match rule {
        ValidationRule::List(values) => ValidationKind::List(values.clone()),
        ValidationRule::Decimal(cmp) => {
            let (limits, bounds) = number_range(*cmp)?;
            ValidationKind::NumberRange { limits, bounds }
        }
        ValidationRule::Whole(cmp) => {
            let (limits, bounds) = number_range(*cmp)?;
            ValidationKind::NumberInteger { limits, bounds }
        }
        ValidationRule::TextLength(cmp) => {
            let (min, max) = length_range(*cmp)?;
            ValidationKind::TextLength { min, max }
        }
    })
}

/// The limits a numeric comparison states. An open side runs to the widest
/// finite number; a strict operator makes both ends exclusive, which the
/// open side never reaches anyway.
fn number_range(cmp: Comparison) -> Option<(NumberBounds, RangeBounds)> {
    let (min, max, bounds) = match cmp.op {
        CompareOp::Between => (cmp.first, cmp.second, RangeBounds::Inclusive),
        CompareOp::Equal => (cmp.first, cmp.first, RangeBounds::Inclusive),
        CompareOp::Greater => (cmp.first, f64::MAX, RangeBounds::Exclusive),
        CompareOp::Less => (f64::MIN, cmp.first, RangeBounds::Exclusive),
        CompareOp::GreaterOrEqual => (cmp.first, f64::MAX, RangeBounds::Inclusive),
        CompareOp::LessOrEqual => (f64::MIN, cmp.first, RangeBounds::Inclusive),
    };
    let limits = NumberBounds::new(Bounded::new(min)?, Bounded::new(max)?).ok()?;
    Some((limits, bounds))
}

/// One end of a length range: a count of characters, or none for an open end.
type LengthLimit = Option<Len<Char>>;

/// The lengths a length comparison states, in whole characters.
fn length_range(cmp: Comparison) -> Option<(LengthLimit, LengthLimit)> {
    // The fewest characters a length of at least `n` admits, and the most
    // one of at most `n` admits.
    let at_least = |n: f64| Some(Len::<Char>::of(n.ceil().max(0.0) as usize));
    let at_most = |n: f64| (n >= 0.0).then(|| Len::<Char>::of(n.floor() as usize));
    let (min, max) = match cmp.op {
        CompareOp::Between => (at_least(cmp.first), Some(at_most(cmp.second)?)),
        CompareOp::Equal => (at_least(cmp.first), Some(at_most(cmp.first)?)),
        CompareOp::Greater => (at_least(cmp.first.floor() + 1.0), None),
        CompareOp::Less => (None, Some(at_most(cmp.first.ceil() - 1.0)?)),
        CompareOp::GreaterOrEqual => (at_least(cmp.first), None),
        CompareOp::LessOrEqual => (None, Some(at_most(cmp.first)?)),
    };
    let crossed = matches!((min, max), (Some(min), Some(max)) if min > max);
    (!crossed).then_some((min, max))
}

/// The comparison Excel states a number range with. An exclusive range open
/// on one side is a strict operator; closed on both, Excel's `between`
/// admits its ends.
fn comparison(limits: NumberBounds, bounds: RangeBounds) -> (Comparison, Fidelity) {
    let (min, max) = (limits.min().get(), limits.max().get());
    let (low_open, high_open) = (min == f64::MIN, max == f64::MAX);
    let strict = bounds == RangeBounds::Exclusive;
    match (low_open, high_open, strict) {
        (true, true, _) => (between(min, max), Fidelity::Exact),
        (true, false, true) => (single(CompareOp::Less, max), Fidelity::Exact),
        (true, false, false) => (single(CompareOp::LessOrEqual, max), Fidelity::Exact),
        (false, true, true) => (single(CompareOp::Greater, min), Fidelity::Exact),
        (false, true, false) => (single(CompareOp::GreaterOrEqual, min), Fidelity::Exact),
        (false, false, false) if min == max => (single(CompareOp::Equal, min), Fidelity::Exact),
        (false, false, false) => (between(min, max), Fidelity::Exact),
        (false, false, true) => (between(min, max), Fidelity::EndsAdmitted),
    }
}

/// A `between` comparison, both ends admitted.
const fn between(first: f64, second: f64) -> Comparison {
    Comparison {
        op: CompareOp::Between,
        first,
        second,
    }
}

/// A comparison against one operand.
const fn single(op: CompareOp, first: f64) -> Comparison {
    Comparison {
        op,
        first,
        second: first,
    }
}

/// The grid rectangle of an Excel range, its far corner clipped to the grid.
/// `None` for a range that starts past it.
pub(super) fn clipped(range: CellRange) -> Option<CellRect> {
    let (first, last) = (range.first(), range.last());
    if first.row.get() >= TOTAL_ROWS.get() || first.col.get() >= TOTAL_COLS.get() {
        return None;
    }
    let at = |row: u32, col: u32| CellPos::new(Pos::new(row), Pos::new(col));
    Some(CellRect::spanning(
        at(first.row.get(), first.col.get()),
        at(
            last.row.get().min(TOTAL_ROWS.get() - 1),
            last.col.get().min(TOTAL_COLS.get() - 1),
        ),
    ))
}

#[cfg(test)]
#[path = "xlsx_rules_tests.rs"]
mod tests;
