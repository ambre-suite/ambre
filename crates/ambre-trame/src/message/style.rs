//! Shared filter definitions and the manual cell-formatting vocabulary
//! (`trame-shared-filter`, `trame-cell-styles`): filter kinds, alignment, number
//! formats, borders, and the resolved [`CellStyle`] / sparse [`StylePatch`].

pub use ambre_core::{BorderLine, BorderPen, BorderPreset, CellHAlign, CellVAlign};
use ambre_core::{Bounded, Bounds, FontFamily, FontSize, Refusal, Rgb};
pub use ambre_core::{Grouping, Slant, Strikethrough, Underline, Weight, Wrapping};
use serde::{Deserialize, Serialize};

// -----------------------------------------------------------------------------
// Shared filter -- definition (UI -> Logic)
// -----------------------------------------------------------------------------

/// How a shared filter decides whether a row's value in the filtered column is
/// kept (visible) or hidden (`trame-shared-filter`). MVP covers
/// the "by values" and "by condition" modes; colour filters are Phase 2.
///
/// `Serialize` / `Deserialize` back the one whole register the Logic thread
/// persists (`TRAME-FEAT-025`). Column and kind encode together, so two
/// concurrent filters race once, never field by field.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub enum FilterKind {
    /// Keep only rows whose filtered-column display text is one of these values
    /// (Google Sheets "filter by values": the listed values are the *checked*,
    /// visible ones).
    Values(Vec<String>),
    /// Keep only rows whose filtered-column value satisfies the condition.
    Condition {
        op: FilterOp,
        /// Comparison operand (parsed as a number when both sides are numeric,
        /// compared as text otherwise). Ignored by the unary operators
        /// ([`IsEmpty`](FilterOp::IsEmpty) / [`IsNotEmpty`](FilterOp::IsNotEmpty)).
        value: String,
    },
}

// A kept value and an operand are cell text, and print their length alone.
impl std::fmt::Debug for FilterKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use ambre_core::RedactedChars;
        match self {
            Self::Values(values) => f
                .debug_tuple("Values")
                .field(
                    &values
                        .iter()
                        .map(|text| RedactedChars::of(text))
                        .collect::<Vec<_>>(),
                )
                .finish(),
            Self::Condition { op, value } => f
                .debug_struct("Condition")
                .field("op", op)
                .field("value", &RedactedChars::of(value))
                .finish(),
        }
    }
}

/// Condition operators for a [`FilterKind::Condition`]
/// (`trame-shared-filter`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilterOp {
    Eq,
    Ne,
    Gt,
    Lt,
    Gte,
    Lte,
    Contains,
    NotContains,
    StartsWith,
    IsEmpty,
    IsNotEmpty,
}

// ----------------------------------------------------------------------------- Manual cell
// formatting (`trame-cell-styles`)
//
// The toolbar's typed style vocabulary. `CellStyle` is the resolved formatting of a single
// cell, the one the toolbar reflects for the active cell. `StylePatch` is the sparse delta
// a control emits over the selection (`SetCellStyle`). Both travel by move inside
// `AppCommand::Trame` / `AppEvent::Trame` -- no `serde`, like the rest of the data plane.
// Colours are packed `0xRRGGBB`.
// -----------------------------------------------------------------------------

/// A cell number-format family (`trame-number-formats`). The decimal places
/// rides alongside in [`CellStyle::decimals`]; [`Custom`](Self::Custom) carries
/// its own pattern string (applied verbatim by the Logic thread).
#[derive(Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CellFormat {
    /// No reformatting: the raw value / formula result is shown as-is.
    #[default]
    General,
    Number,
    Currency,
    Percent,
    Scientific,
    Fraction,
    /// Date (ISO `YYYY-MM-DD`) -- the numeric value is a day serial (MVP stub
    /// keeps the raw text when it is not numeric).
    Date,
    /// Time (`HH:MM:SS`).
    Time,
    /// Force textual interpretation (no numeric coercion).
    Text,
    Custom(String),
}

// A custom pattern is the author's, and prints its length alone.
impl std::fmt::Debug for CellFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::General => "General",
            Self::Number => "Number",
            Self::Currency => "Currency",
            Self::Percent => "Percent",
            Self::Scientific => "Scientific",
            Self::Fraction => "Fraction",
            Self::Date => "Date",
            Self::Time => "Time",
            Self::Text => "Text",
            Self::Custom(pattern) => {
                return f
                    .debug_tuple("Custom")
                    .field(&ambre_core::RedactedChars::of(pattern))
                    .finish();
            }
        })
    }
}

/// A count of decimal places a number format renders, from zero to fifteen.
/// An `f64` holds no more significant digits than that. A count travels as one
/// bare byte, and a decoded count past fifteen is refused.
pub enum Decimals {}

impl Bounds for Decimals {
    type Repr = u8;
    const MIN: u8 = 0;
    const MAX: u8 = 15;
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("Decimals");
    const REFUSAL: Refusal = Refusal::new("a cell carries at most 15 decimal places, not ", "");
}

/// A signed number of decimal places to add to a count: what one press of
/// the Increase or Decrease decimals control asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DecimalsStep(i8);

impl DecimalsStep {
    /// One place more.
    pub const MORE: Self = Self(1);
    /// One place fewer.
    pub const FEWER: Self = Self(-1);

    /// A step of `places`, negative for fewer.
    pub const fn new(places: i8) -> Self {
        Self(places)
    }

    /// The count `count` moved by this step, held between zero and fifteen.
    #[must_use]
    pub fn apply_to(self, count: Bounded<Decimals>) -> Bounded<Decimals> {
        Bounded::new(count.get().saturating_add_signed(self.0)).unwrap_or(Bounded::MAX)
    }
}

impl CellFormat {
    /// Whether this format honours a decimal-places count (that is, the
    /// Increase/Decrease-decimals controls are meaningful). Only the numeric
    /// families render with [`CellStyle::decimals`]; `General`, `Fraction`,
    /// `Date`, `Time`, `Text` and `Custom` ignore it (see `format_number`).
    pub fn has_decimals(&self) -> bool {
        self.default_decimals().is_some()
    }

    /// What a cell of this format shows when its room cannot hold its text. A
    /// number typed as text is a name, a phone number or a reference: it is
    /// cut as a text is.
    pub fn overwide(&self, kind: super::CellValueKind) -> super::Overwide {
        match (kind, self) {
            (super::CellValueKind::Text, _) | (_, CellFormat::Text) => super::Overwide::Cut,
            (_, CellFormat::General) => super::Overwide::Round,
            _ => super::Overwide::Marks,
        }
    }

    /// Whether this format can group the digits of a number's whole part:
    /// the families Excel spells with `#,##0`.
    pub fn has_grouping(&self) -> bool {
        self.default_grouping().is_some()
    }

    /// The grouping the family renders when a cell carries none, or `None`
    /// for a family that never groups. A currency groups, as it always drew,
    /// so a record written before the grouping existed reads unchanged
    /// (`SCHEMA-017`).
    pub fn default_grouping(&self) -> Option<Grouping> {
        match self {
            CellFormat::Currency => Some(Grouping::Grouped),
            CellFormat::Number | CellFormat::Percent => Some(Grouping::Ungrouped),
            CellFormat::General
            | CellFormat::Scientific
            | CellFormat::Fraction
            | CellFormat::Date
            | CellFormat::Time
            | CellFormat::Text
            | CellFormat::Custom(_) => None,
        }
    }

    /// The decimal count the family renders when a cell carries none, or `None`
    /// for a family that renders no decimals.
    pub fn default_decimals(&self) -> Option<Bounded<Decimals>> {
        match self {
            CellFormat::Number | CellFormat::Currency | CellFormat::Scientific => {
                Some(Bounded::of_u8::<2>())
            }
            CellFormat::Percent => Some(Bounded::MIN),
            CellFormat::General
            | CellFormat::Fraction
            | CellFormat::Date
            | CellFormat::Time
            | CellFormat::Text
            | CellFormat::Custom(_) => None,
        }
    }
}

/// The four independent edges of a cell border (`trame-cell-styles`). Each edge
/// carries its own pen, so a cell can mix a thick red top with a dotted blue
/// left. `None` on an edge means no border there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Borders {
    pub top: Option<BorderPen>,
    pub right: Option<BorderPen>,
    pub bottom: Option<BorderPen>,
    pub left: Option<BorderPen>,
}

/// What a cell with no fill of its own stands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CellGround {
    #[default]
    Sheet,
    /// The titles of a pivot table, on the ground of the headers.
    Header,
}

/// The resolved manual formatting of a single cell, the value the toolbar
/// reflects (`trame-cell-styles`). Bold/italic are tracked by their dedicated
/// toggle commands and reported separately
/// ([`TrameEvent::StyleApplied`](super::TrameEvent::StyleApplied)); the
/// underline run lives here with the rest of the patchable attributes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellStyle {
    pub underline: Underline,
    /// Strikethrough run drawn through the glyphs (`trame-cell-styles`).
    pub strikethrough: Strikethrough,
    /// [`CellHAlign::Auto`] by default: a number to the right.
    pub h_align: CellHAlign,
    /// [`CellVAlign::Bottom`] by default, as the mockup draws it (`TRAME-326`).
    pub v_align: CellVAlign,
    /// Whether a line wider than the cell overflows, wraps or is clipped.
    pub wrap: Wrapping,
    /// Text colour, packed `0xRRGGBB`. `None` = theme default (adapts to the
    /// light/dark theme).
    pub fg: Option<Rgb>,
    /// Fill colour, packed `0xRRGGBB`. `None` = transparent (shows the themed
    /// sheet background).
    pub bg: Option<Rgb>,
    /// Font family. `None` = the grid default font.
    pub font: Option<FontFamily>,
    /// Font size. `None` = the grid default size. Stored as whole points, the
    /// steps the size picker offers. A stored size past
    /// [`CELL_FONT_SIZE_MAX`] reads as it (`CANVAS-088`).
    #[serde(with = "capped_whole_points")]
    pub size: Option<FontSize>,
    pub format: CellFormat,
    /// Decimal places for the active number format. `None` = the format default.
    pub decimals: Option<Bounded<Decimals>>,
    /// Per-edge border (style + colour each), resolved per cell by the Logic
    /// thread from the selection-level [`StylePatch::border`] edit.
    pub borders: Borders,
    /// Whether the number groups its whole part. `None` = the family default
    /// ([`CellFormat::default_grouping`]). A record of schema version 9 lacks
    /// it and the currency below (`TRAME-334`).
    pub grouping: Option<Grouping>,
    /// The ISO 4217 code of the currency a Currency cell shows, kept when the
    /// format is set (`TRAME-338`). `None` = the currency of the workbook's
    /// locale. The last field, so a record of schema version 10 is the record
    /// of the same style without its last byte (`TRAME-339`).
    pub currency: Option<ambre_core::Validated<ambre_client_core::CurrencyCode>>,
}

impl Default for CellStyle {
    fn default() -> Self {
        Self {
            underline: Underline::default(),
            strikethrough: Strikethrough::default(),
            h_align: CellHAlign::Auto,
            v_align: CellVAlign::Bottom,
            wrap: Wrapping::default(),
            fg: None,
            bg: None,
            font: None,
            size: None,
            format: CellFormat::default(),
            decimals: None,
            borders: Borders::default(),
            grouping: None,
            currency: None,
        }
    }
}

impl CellStyle {
    /// The grouping this style renders a number with, or `None` for a family
    /// that never groups.
    pub fn shown_grouping(&self) -> Option<Grouping> {
        self.format
            .default_grouping()
            .map(|default| self.grouping.unwrap_or(default))
    }
}

/// The smallest font size a style command may set on a cell.
pub const CELL_FONT_SIZE_MIN: FontSize = FontSize::from_whole_points(1);

/// The largest font size a cell carries: 409 points, the cap of the
/// spreadsheet formats (`CANVAS-088`). A style command past it is refused.
pub const CELL_FONT_SIZE_MAX: FontSize = FontSize::from_whole_points(409);

/// The whole-point layout of [`CellStyle::size`], read back at most
/// [`CELL_FONT_SIZE_MAX`]. The bytes stay those of `ambre_core::font::whole_points`.
mod capped_whole_points {
    use ambre_core::FontSize;
    use ambre_core::font::whole_points;
    use serde::{Deserializer, Serializer};

    pub(super) fn serialize<S: Serializer>(
        size: &Option<FontSize>,
        out: S,
    ) -> Result<S::Ok, S::Error> {
        whole_points::serialize(size, out)
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        input: D,
    ) -> Result<Option<FontSize>, D::Error> {
        Ok(whole_points::deserialize(input)?.map(|size| size.at_most(super::CELL_FONT_SIZE_MAX)))
    }
}

/// A sparse formatting delta emitted by a toolbar control over the current
/// selection ([`TrameCommand::SetCellStyle`](super::TrameCommand::SetCellStyle),
/// `trame-cell-styles`). Every `None`
/// field leaves the existing cell value intact; a `Some` overwrites it. The
/// nested `Option<Option<_>>` colour/font/size fields distinguish "leave alone"
/// (`None`) from "clear" (`Some(None)`) and "set" (`Some(Some(v))`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StylePatch {
    pub bold: Option<Weight>,
    pub italic: Option<Slant>,
    pub underline: Option<Underline>,
    pub strikethrough: Option<Strikethrough>,
    pub h_align: Option<CellHAlign>,
    pub v_align: Option<CellVAlign>,
    pub wrap: Option<Wrapping>,
    pub fg: Option<Option<Rgb>>,
    pub bg: Option<Option<Rgb>>,
    pub font: Option<Option<FontFamily>>,
    pub size: Option<Option<FontSize>>,
    pub format: Option<CellFormat>,
    pub decimals: Option<Option<Bounded<Decimals>>>,
    /// Add this many places to the count each cell already carries, or its
    /// family's default when it carries none (`TRAME-105`). Applied after
    /// `format` and `decimals`, per cell, so a mixed selection steps each count
    /// from its own value. A family that renders no decimals is left alone.
    pub decimals_step: Option<DecimalsStep>,
    /// Set the grouping of each cell whose family groups. A number in
    /// `General` turns to `Number` first, as a decimal step turns it
    /// (`TRAME-332`).
    pub grouping: Option<Grouping>,
    pub border: Option<BorderEdit>,
}

/// The style a toggle turns: the Logic thread reads which way from the active
/// cell (`TRAME-440`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StyleToggle {
    Bold,
    Italic,
    /// The grouping of the thousands.
    Grouping,
}

/// A border edit emitted by the toolbar's borders popover. It applies the chosen
/// `pen` to the edges named by `preset`, or clears every edge for
/// [`BorderPreset::None`]. Resolved per cell, merge-aware, by the Logic thread
/// (`trame-cell-styles`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BorderEdit {
    pub preset: BorderPreset,
    pub pen: BorderPen,
}

/// The unit tests of the style module.
#[cfg(test)]
#[path = "style_tests.rs"]
mod tests;
