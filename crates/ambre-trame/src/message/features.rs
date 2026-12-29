//! Deferred feature payloads (Phase 2+): typed value types carried by the
//! deferred `TrameCommand` variants (fill/sort keys, conditional
//! formatting and data-validation predicates). Travel by move, no `serde`.

// ----------------------------------------------------------------------------- Deferred
// feature payloads (Phase 2+)
//
// Typed value types carried by the deferred `TrameCommand` variants above. They live in
// `ambre-bus` (re-exported by `ambre-trame`) and travel by move inside `AppCommand::Trame`
// -- no `serde`. Ranges are `CellRect`s in **grid coordinates**, because the
// engine-level `RangeDep` (`ambre-trame`) is not visible from the bus. The Logic thread
// resolves these positions to stable ids when each feature's handler lands.
// -----------------------------------------------------------------------------
use super::{CellFloat, CellRect, Col, SourceForm};
use crate::message::CellText;
use ambre_core::id::{FilterView, Id, Sheet};
use ambre_core::index::{Len, Pos};
use serde::{Deserialize, Serialize};

use ambre_core::{Bounded, Bounds, Count, Instant, Refusal, Rgb, SheetDateTime};

/// How [`TrameCommand::FillRange`](super::TrameCommand::FillRange) fills `dest \ src`
/// (`trame-autofill`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FillMode {
    /// The Logic thread extends each line that forms a series: several
    /// numbers or dates a constant step apart, or one date, by the day. It
    /// copies the others, with relative formula references reindexed by the
    /// tile offset. The fill handle default.
    #[default]
    Auto,
    /// The modifier is held: what `Auto` extends is copied, and one number,
    /// which `Auto` copies, is extended by one.
    Inverted,
}

/// One key of a multi-column sort
/// ([`TrameCommand::SortSelectionMulti`](super::TrameCommand::SortSelectionMulti),
/// `trame-sort`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SortKey {
    /// Column to sort on, as an offset within the range (`0` = `col_start`).
    pub col: Len<Col>,
    pub order: SortOrder,
}

/// Which way a sort orders the rows on one key (`trame-sort`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SortOrder {
    /// The smallest value first.
    #[default]
    Ascending,
    /// The largest value first.
    Descending,
}

/// Whether the first row of a range is a header (`trame-sort`). A sort leaves
/// it in place, and a CSV import reads it as column names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HeaderRow {
    /// Every row is data.
    #[default]
    Absent,
    /// The first row names the columns.
    Present,
}

/// A share of a whole, in percent, from 0 to 100 inclusive, kept as given
/// with no rounding (`TRAME-239`, `TRAME-240`). A top-N rule ranks the cells it covers by
/// it (`trame-cell-styles`). A number below 0, above 100, or NaN is refused.
pub enum Percent {}

impl Bounds for Percent {
    type Repr = f32;
    const MIN: f32 = 0.0;
    const MAX: f32 = 100.0;
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("Percent");
    const REFUSAL: Refusal = Refusal::new("", " is not a percentage between 0 and 100");
}

/// A conditional-formatting rule predicate (`trame-cell-styles`).
/// `String` operands are either a literal value or a cell reference, resolved at
/// evaluation. MVP+ kinds (value/text/formula/presets) land in Phase 2; the
/// gradient / data-bar / top-bottom kinds are Phase 3.
#[derive(Clone, PartialEq)]
pub enum CondFormatKind {
    GreaterThan(String),
    LessThan(String),
    /// Between two operands, `low` and `high`.
    Between {
        low: String,
        high: String,
    },
    Equal(String),
    Contains(String),
    StartsWith(String),
    /// Custom formula, for example `"=A1>AVERAGE(A:A)"` (relative refs resolved from
    /// the target cell), as the user typed it. The Logic thread parses it.
    Formula(CellText<SourceForm>),
    IsEmpty,
    IsNotEmpty,
    IsError,
    ColorScale2 {
        min_color: Rgb,
        max_color: Rgb,
    },
    ColorScale3 {
        min_color: Rgb,
        mid_color: Rgb,
        max_color: Rgb,
    },
    DataBar {
        color: Rgb,
    },
    TopN(Count<Ranks>),
    BottomN(Count<Ranks>),
    TopNPercent(Bounded<Percent>),
    BottomNPercent(Bounded<Percent>),
}

// An operand the author typed prints its length alone.
impl std::fmt::Debug for CondFormatKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use ambre_core::RedactedChars;
        let operand = |name: &str, f: &mut std::fmt::Formatter<'_>, text: &str| {
            f.debug_tuple(name).field(&RedactedChars::of(text)).finish()
        };
        match self {
            Self::GreaterThan(text) => operand("GreaterThan", f, text),
            Self::LessThan(text) => operand("LessThan", f, text),
            Self::Between { low, high } => f
                .debug_struct("Between")
                .field("low", &RedactedChars::of(low))
                .field("high", &RedactedChars::of(high))
                .finish(),
            Self::Equal(text) => operand("Equal", f, text),
            Self::Contains(text) => operand("Contains", f, text),
            Self::StartsWith(text) => operand("StartsWith", f, text),
            Self::Formula(source) => f.debug_tuple("Formula").field(source).finish(),
            Self::IsEmpty => f.write_str("IsEmpty"),
            Self::IsNotEmpty => f.write_str("IsNotEmpty"),
            Self::IsError => f.write_str("IsError"),
            Self::ColorScale2 {
                min_color,
                max_color,
            } => f
                .debug_struct("ColorScale2")
                .field("min_color", min_color)
                .field("max_color", max_color)
                .finish(),
            Self::ColorScale3 {
                min_color,
                mid_color,
                max_color,
            } => f
                .debug_struct("ColorScale3")
                .field("min_color", min_color)
                .field("mid_color", mid_color)
                .field("max_color", max_color)
                .finish(),
            Self::DataBar { color } => f.debug_struct("DataBar").field("color", color).finish(),
            Self::TopN(count) => f.debug_tuple("TopN").field(count).finish(),
            Self::BottomN(count) => f.debug_tuple("BottomN").field(count).finish(),
            Self::TopNPercent(share) => f.debug_tuple("TopNPercent").field(share).finish(),
            Self::BottomNPercent(share) => f.debug_tuple("BottomNPercent").field(share).finish(),
        }
    }
}

/// How many of the top or bottom values a rule marks.
pub enum Ranks {}

impl ambre_core::NarrowCount for Ranks {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("RankCount");
}

/// Style applied when a conditional-formatting rule matches
/// (`trame-cell-styles`). Layered on
/// top of the base style; absent fields leave the base intact, so a rule may
/// recolour the text alone, as Excel's often do. Colours are packed
/// `0xRRGGBB`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CondStyle {
    pub fg: Option<Rgb>,
    pub bg: Option<Rgb>,
    pub bold: super::Weight,
}

/// Whether a number range admits its two bounds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum RangeBounds {
    /// A value equal to `min` or `max` is refused.
    #[default]
    Exclusive,
    /// A value equal to `min` or `max` is admitted.
    Inclusive,
}

/// A pair of number limits refused: `min` exceeds `max`. A limit that is not
/// finite is no cell number, a `Bounded<CellFloat>`, so it is refused before.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
#[error("{min} to {max} is not a range lowest first")]
pub struct InvalidNumberBounds {
    pub min: Bounded<CellFloat>,
    pub max: Bounded<CellFloat>,
}

/// The two limits of a number range: two cell numbers, `min` at most `max`
/// (`trame-cell-editing`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumberBounds {
    min: Bounded<CellFloat>,
    max: Bounded<CellFloat>,
}

impl NumberBounds {
    /// The range from `min` to `max`.
    ///
    /// # Errors
    ///
    /// [`InvalidNumberBounds`] when `min` exceeds `max`.
    pub fn new(
        min: Bounded<CellFloat>,
        max: Bounded<CellFloat>,
    ) -> Result<Self, InvalidNumberBounds> {
        if min <= max {
            Ok(Self { min, max })
        } else {
            Err(InvalidNumberBounds { min, max })
        }
    }

    /// The lower limit.
    pub const fn min(self) -> Bounded<CellFloat> {
        self.min
    }

    /// The upper limit.
    pub const fn max(self) -> Bounded<CellFloat> {
        self.max
    }
}

/// A kind of validation the panel's form offers (`trame-cell-editing`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleKind {
    /// Values the author types.
    List,
    /// The values of a range.
    ListRange,
    /// A number between two bounds.
    Number,
    /// A whole number between two bounds.
    Whole,
    /// A text whose length lies between two bounds.
    TextLength,
    /// A date between two bounds.
    Date,
}

/// A validation as the panel's form holds it: the texts a person typed,
/// which the Logic thread reads in the reader's locale (`TRAME-FEAT-100`).
#[derive(Clone, PartialEq)]
pub struct ValidationForm {
    /// The kind of rule.
    pub kind: RuleKind,
    /// The values of a list, the reference of a source range, or the lower
    /// bound.
    pub first: String,
    /// The upper bound; unread by a list.
    pub second: String,
    /// What an invalid entry meets.
    pub on_invalid: ValidationOnInvalid,
    /// The message a refused or warned entry shows.
    pub message: String,
}

// A form holds what a person typed: its lengths alone print.
impl std::fmt::Debug for ValidationForm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use ambre_core::RedactedChars;
        f.debug_struct("ValidationForm")
            .field("kind", &self.kind)
            .field("first", &RedactedChars::of(&self.first))
            .field("second", &RedactedChars::of(&self.second))
            .field("on_invalid", &self.on_invalid)
            .field("message", &RedactedChars::of(&self.message))
            .finish()
    }
}

/// A data-validation predicate (`trame-cell-editing`). The Logic thread
/// stores the lists, the number ranges, the date range and the text length.
/// A pattern and a formula wait for the second pass of the data tools, and
/// are refused.
#[derive(Clone, PartialEq)]
pub enum ValidationKind {
    /// Dropdown over a fixed value set.
    List(Vec<String>),
    /// Dropdown over the values of a range on a sheet. The view resolves the
    /// A1 reference once, at input (the engine-level `RangeDep` is not
    /// visible from the bus).
    ListRange {
        sheet: Id<Sheet>,
        range: CellRect,
    },
    /// Numbers between two limits, each end admitted or refused by `bounds`.
    NumberRange {
        limits: NumberBounds,
        bounds: RangeBounds,
    },
    /// Whole numbers between two limits, each end admitted or refused by
    /// `bounds`.
    NumberInteger {
        limits: NumberBounds,
        bounds: RangeBounds,
    },
    /// Dates between two bounds, each as a serial; the view parses the
    /// ISO text once, at input.
    DateRange {
        min: Option<Instant<SheetDateTime>>,
        max: Option<Instant<SheetDateTime>>,
    },
    TextLength {
        min: Option<Len<ambre_core::Char>>,
        max: Option<Len<ambre_core::Char>>,
    },
    Regex(String),
    /// Custom formula that must return `TRUE`, as the user typed it. The Logic
    /// thread parses it.
    Formula(CellText<SourceForm>),
}

// A list entry and a pattern the author typed print their length alone.
impl std::fmt::Debug for ValidationKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use ambre_core::RedactedChars;
        match self {
            Self::List(values) => f
                .debug_tuple("List")
                .field(
                    &values
                        .iter()
                        .map(|text| RedactedChars::of(text))
                        .collect::<Vec<_>>(),
                )
                .finish(),
            Self::ListRange { sheet, range } => f
                .debug_struct("ListRange")
                .field("sheet", sheet)
                .field("range", range)
                .finish(),
            Self::NumberRange { limits, bounds } => f
                .debug_struct("NumberRange")
                .field("limits", limits)
                .field("bounds", bounds)
                .finish(),
            Self::NumberInteger { limits, bounds } => f
                .debug_struct("NumberInteger")
                .field("limits", limits)
                .field("bounds", bounds)
                .finish(),
            Self::DateRange { min, max } => f
                .debug_struct("DateRange")
                .field("min", min)
                .field("max", max)
                .finish(),
            Self::TextLength { min, max } => f
                .debug_struct("TextLength")
                .field("min", min)
                .field("max", max)
                .finish(),
            Self::Regex(pattern) => f
                .debug_tuple("Regex")
                .field(&RedactedChars::of(pattern))
                .finish(),
            Self::Formula(source) => f.debug_tuple("Formula").field(source).finish(),
        }
    }
}

/// What happens when a [`ValidationKind`] rejects an input (`trame-cell-editing`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidationOnInvalid {
    /// Block the local mutation -> [`TrameEvent::ValidationError`](super::TrameEvent::ValidationError).
    Reject,
    /// Allow the mutation but warn -> [`TrameEvent::ValidationWarning`](super::TrameEvent::ValidationWarning).
    Warn,
    /// Allow the mutation and show the message of the rule, as a plain notice.
    Info,
}

/// How loud a rule speaks of a value it let in (`trame-cell-editing`). The
/// louder tone is the greater.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ValidationTone {
    /// The message of a [`ValidationOnInvalid::Info`] rule.
    Information,
    /// The message of a [`ValidationOnInvalid::Warn`] rule.
    Warning,
}

/// The unit tests of the features module.
#[cfg(test)]
#[path = "features_tests.rs"]
mod tests;

/// One saved personal filter view, as the list names it
/// (`trame-shared-filter`).
#[derive(Clone, PartialEq)]
pub struct FilterViewEntry {
    pub id: Id<FilterView>,
    /// The name the user gave it.
    pub name: String,
    /// The column and the condition, or `None` once the column is gone.
    pub criterion: Option<ViewCriterion>,
}

// A view name the user typed prints its length alone.
impl std::fmt::Debug for FilterViewEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FilterViewEntry")
            .field("id", &self.id)
            .field("name", &ambre_core::RedactedChars::of(&self.name))
            .field("criterion", &self.criterion)
            .finish()
    }
}

/// What a filter view keeps: the column it tests and the condition
/// (`trame-shared-filter`). The condition's `Debug` redacts what was typed.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewCriterion {
    /// The grid column, 0-based.
    pub col: Pos<Col>,
    pub kind: super::FilterKind,
}

/// Which conditional formats the panel lists: those over the selection, or
/// every one of the sheet, as Excel's rule manager offers (`trame-cell-styles`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RuleScope {
    /// The rules whose range meets the selection.
    #[default]
    Selection,
    /// Every rule of the active sheet.
    Sheet,
}

/// The validation over the selection, as the panel shows it
/// (`trame-cell-editing`).
#[derive(Clone, PartialEq)]
pub struct ValidationEntry {
    /// The range the rule covers.
    pub range: CellRect,
    pub kind: ValidationKind,
    pub on_invalid: ValidationOnInvalid,
    /// The help text the user wrote, empty when none.
    pub message: String,
}

// The help text a person typed prints its length alone.
impl std::fmt::Debug for ValidationEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ValidationEntry")
            .field("range", &self.range)
            .field("kind", &self.kind)
            .field("on_invalid", &self.on_invalid)
            .field("message", &ambre_core::RedactedChars::of(&self.message))
            .finish()
    }
}

/// On which side of another conditional format one goes (`TRAME-423`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleSide {
    /// It draws first.
    Before,
    /// The other one draws first.
    After,
}

/// One conditional format, as the panel lists it (`trame-cell-styles`).
#[derive(Clone, Debug, PartialEq)]
pub struct CondFormatEntry {
    pub id: Id<ambre_core::id::CondFormat>,
    /// The range the rule covers.
    pub range: CellRect,
    /// The condition; its operands print redacted.
    pub rule: CondFormatKind,
    pub style: CondStyle,
}
