// ambre-trame/src/logic/xlsx_rules.rs
// The data validations across the Excel import and export
// (`trame-import-export`, `TRAME-IO-117` to `TRAME-IO-119`).
//
// Excel states a rule as an operator and one or two operands; Trame stores a
// range with its two limits. Each direction maps one onto the other, and says
// what it could not keep. A list from a reference names its sheet by its
// display name in the file and by its id in Trame (`TRAME-IO-126`).

use super::validations::Validation;
use super::xlsx_export::excel_ref;
use super::{CellPos, CellRect, TrameState};
use crate::message::SheetName;
use crate::message::{NumberBounds, RangeBounds, ValidationKind, ValidationOnInvalid};
use crate::message::{TrameConstruct, TrameReport};
use crate::{TOTAL_COLS, TOTAL_ROWS};
use ambre_bus::interop::{Occurrences, Outcome};
use ambre_core::Count;
use ambre_core::id::{Id, Sheet};
use ambre_core::index::{Len, Pos};
use ambre_core::{Bounded, Char};
use ambre_core::{Instant, SheetDateTime};
use ambre_xlsx::cellref::CellRange;
use ambre_xlsx::report::XlsxConstruct;
use ambre_xlsx::rules::{CompareOp, Comparison, DataValidation, ErrorStyle, ValidationRule};

/// The sheet and the range the reference of an Excel list names, or `None`
/// for a text that names no cell of this workbook.
type SourcePlace<'a> = &'a dyn Fn(&str) -> Option<(Id<Sheet>, CellRect)>;

impl TrameState {
    /// Write up to `room` of the validations of a running import, then of
    /// its conditional formats with the room left. Answers how many it took.
    /// The caller commits.
    pub(super) fn import_rules(
        &mut self,
        validations: &mut Vec<Validation>,
        conditions: &mut Vec<super::xlsx_conditions::ImportedCondition>,
        room: usize,
    ) -> usize {
        let rules: Vec<_> = validations.drain(..validations.len().min(room)).collect();
        let formats: Vec<_> = conditions
            .drain(..conditions.len().min(room - rules.len()))
            .collect();
        let count = rules.len() + formats.len();
        for rule in rules {
            self.import_validation(rule);
        }
        for rule in formats {
            self.import_cond_format(rule);
        }
        count
    }
}

/// How an exported rule reached the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Fidelity {
    /// Excel states the rule as Trame does.
    Exact,
    /// Excel has no exclusive range: the rule leaves with its ends admitted.
    EndsAdmitted,
}

/// The data validations and the conditional formats of the Excel sheet
/// `sheet`, read into Trame as the sheet `own` (`TRAME-IO-117`,
/// `TRAME-IO-122`).
pub(super) fn sheet_rules(
    sheet: &ambre_xlsx::book::BookSheet,
    own: &Id<Sheet>,
    name_to_id: &dyn Fn(&SheetName) -> Option<Id<Sheet>>,
    report: &mut TrameReport,
) -> (
    Vec<Validation>,
    Vec<super::xlsx_conditions::ImportedCondition>,
) {
    let place = |text: &str| list_place(text, own, name_to_id);
    let validations = sheet_validations(&sheet.validations, &place, report);
    let conditions = super::xlsx_conditions::sheet_conditions(&sheet.conditional_formats, report);
    (validations, conditions)
}

/// The Trame validations of an Excel sheet, in the order the file states
/// them, so a later rule replaces an earlier one it overlaps. Each Excel rule
/// becomes one per range of its `sqref`, clipped to the grid. A range that
/// starts past the grid is dropped, and so is every range of a rule whose
/// operands state no range Trame stores. The report counts each one
/// (`TRAME-IO-117`). `place` reads the reference of a list from a range
/// (`TRAME-IO-126`).
pub(super) fn sheet_validations(
    rules: &[DataValidation],
    place: SourcePlace<'_>,
    report: &mut TrameReport,
) -> Vec<Validation> {
    let mut placed = Vec::new();
    for rule in rules {
        let Some(kind) = kind_of(&rule.rule, place) else {
            continue;
        };
        // Excel moves an unanchored list source with each cell; Trame reads
        // one source for the whole rule.
        if let ValidationRule::ListRef(reference) = &rule.rule
            && !anchored(reference)
            && rule.ranges.iter().any(|r| !r.is_single())
        {
            report.record(
                TrameConstruct::Excel(XlsxConstruct::DataValidation),
                Outcome::Approximated,
            );
        }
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
/// (`TRAME-IO-118`). `sheet_name` names the sheet of a list from a range.
pub(super) fn excel_validation(
    rule: &Validation,
    sheet_name: &dyn Fn(&Id<Sheet>) -> Option<String>,
) -> Option<(DataValidation, Fidelity)> {
    let (excel, fidelity) = match &rule.kind {
        ValidationKind::ListRange { sheet, range } => (
            ValidationRule::ListRef(anchored_reference(&sheet_name(sheet)?, *range)?),
            Fidelity::Exact,
        ),
        ValidationKind::DateRange { min, max } => {
            let serial = |at: &Instant<SheetDateTime>| at.get();
            let cmp = match (min, max) {
                (Some(min), Some(max)) => between(serial(min), serial(max)),
                (Some(min), None) => single(CompareOp::GreaterOrEqual, serial(min)),
                (None, Some(max)) => single(CompareOp::LessOrEqual, serial(max)),
                (None, None) => return None,
            };
            (ValidationRule::Date(cmp), Fidelity::Exact)
        }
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
/// `None` too for a list source `place` cannot read, or one past
/// `LIST_RANGE_MAX_CELLS`.
fn kind_of(rule: &ValidationRule, place: SourcePlace<'_>) -> Option<ValidationKind> {
    Some(match rule {
        ValidationRule::ListRef(reference) => {
            let (sheet, range) = place(reference)?;
            let cells = u64::from(range.row_count().get()) * u64::from(range.col_count().get());
            if cells > super::validation_gate::LIST_RANGE_MAX_CELLS {
                return None;
            }
            ValidationKind::ListRange { sheet, range }
        }
        ValidationRule::Date(cmp) => {
            let (min, max) = date_range(*cmp);
            ValidationKind::DateRange {
                min: min.map(Instant::new),
                max: max.map(Instant::new),
            }
        }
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

/// The serials a date comparison states, a missing one open. A strict
/// operator reads in whole days, as Excel's date rule does.
fn date_range(cmp: Comparison) -> (Option<f64>, Option<f64>) {
    match cmp.op {
        CompareOp::Between => (Some(cmp.first), Some(cmp.second)),
        CompareOp::Equal => (Some(cmp.first), Some(cmp.first)),
        CompareOp::Greater => (Some(cmp.first.floor() + 1.0), None),
        CompareOp::Less => (None, Some(cmp.first.ceil() - 1.0)),
        CompareOp::GreaterOrEqual => (Some(cmp.first), None),
        CompareOp::LessOrEqual => (None, Some(cmp.first)),
    }
}

/// Whether every corner of an Excel reference anchors its row and its
/// column, so the reference names the same cells from every cell.
fn anchored(reference: &str) -> bool {
    let cells = reference.rsplit('!').next().unwrap_or(reference);
    cells.split(':').all(|corner| {
        let mut parts = corner.split('$');
        // `$A$1` splits into "", "A", "1".
        parts.next() == Some("") && parts.count() == 2
    })
}

/// The sheet name and the range an Excel list reference spells, its anchors
/// dropped: `'My Sheet'!$A$1:$A$9` reads `My Sheet` and `A1:A9`. The name is
/// `None` for a reference to its own sheet.
pub(super) fn split_reference(reference: &str) -> Option<(Option<String>, CellRange)> {
    let (sheet, cells) = match reference.rsplit_once('!') {
        Some((sheet, cells)) => {
            let name = match sheet.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
                Some(quoted) => quoted.replace("''", "'"),
                None => sheet.to_owned(),
            };
            (Some(name), cells)
        }
        None => (None, reference),
    };
    Some((sheet, CellRange::parse(&cells.replace('$', ""))?))
}

/// The sheet and the grid range of an Excel list reference written on the
/// sheet `own`, its sheet name read through `name_to_id`.
pub(super) fn list_place(
    reference: &str,
    own: &Id<Sheet>,
    name_to_id: &dyn Fn(&SheetName) -> Option<Id<Sheet>>,
) -> Option<(Id<Sheet>, CellRect)> {
    let (name, range) = split_reference(reference)?;
    let sheet = match name {
        Some(name) => name_to_id(&SheetName::new(&name).ok()?)?,
        None => own.clone(),
    };
    Some((sheet, clipped(range)?))
}

/// The Excel reference to `range` on the sheet named `name`, every corner
/// anchored, the name quoted: `'Data'!$A$1:$A$9`.
fn anchored_reference(name: &str, range: CellRect) -> Option<String> {
    let corner = |at: CellPos| -> Option<String> {
        let cell = excel_ref(at)?.to_string();
        let digits = cell.find(|c: char| c.is_ascii_digit())?;
        Some(format!("${}${}", &cell[..digits], &cell[digits..]))
    };
    let first = corner(range.top_left)?;
    let last = corner(range.bottom_right)?;
    let quoted = name.replace('\'', "''");
    Some(format!("'{quoted}'!{first}:{last}"))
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
