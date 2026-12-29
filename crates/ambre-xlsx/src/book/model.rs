//! The book: the workbook as Trame stores it, with its sheets, its cells and
//! its styles.

use ambre_core::index::IdxVec;
use ambre_core::{
    Bounded, FontFamily, FontSize, Grouping, Payload, PayloadKind, Rgb, Slant, Strikethrough,
    Underline, Validated, Weight, Wrapping,
};
use serde::{Deserialize, Serialize};

use crate::cellref::{CellRange, CellRef};
use crate::formula::{AmbreFormula, ExcelFormula};
use crate::model::{
    Borders, ColumnWidth, Decimals, FrozenPane, HAlign, Link, Note, RowHeight, StyleId, VAlign,
    Value, Visibility,
};

/// A workbook in Trame's terms: its sheets in tab order, and the styles
/// their cells name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Book {
    pub sheets: Vec<BookSheet>,
    /// The distinct styles, each the bytes of a [`TrameStyle`]: the bytes
    /// Trame stores in a cell style register. A cell names one by its place,
    /// and the first entry is the default style.
    pub styles: Vec<Payload<StyleBytes>>,
    /// The files of the pictures over the cells, each once. `None` is a file
    /// that is not here: a picture that shows it is dropped, and the report
    /// says so.
    pub media: IdxVec<crate::picture::MediaSlot, Option<Payload<crate::picture::PictureBytes>>>,
}

/// The role of a style as Trame stores it: the postcard bytes of a
/// [`TrameStyle`]. `Payload<StyleBytes>`.
pub enum StyleBytes {}

impl PayloadKind for StyleBytes {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("StyleBytes");
}

/// One sheet: its name as Trame shows it, whether its tab shows, and what it
/// holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BookSheet {
    /// The name as Trame shows it. The export brings it to Excel's rule.
    pub name: String,
    pub visibility: Visibility,
    pub cells: Vec<BookCell>,
    pub merges: Vec<CellRange>,
    /// One entry per column, its first and last the same column.
    pub column_widths: Vec<ColumnWidth>,
    pub row_heights: Vec<RowHeight>,
    /// The leading rows and columns that stay on screen while the rest
    /// scrolls.
    pub frozen: FrozenPane,
    /// The notes of the sheet, at most one per cell.
    pub notes: Vec<Note>,
    /// The links of the sheet, at most one per cell.
    pub links: Vec<Link>,
    /// The data validations, as the model holds them.
    pub validations: Vec<crate::rules::DataValidation>,
    /// The conditional formats, as the model holds them.
    pub conditional_formats: Vec<crate::conditional::ConditionalFormat>,
    /// The charts and the pictures over the cells, from the back to the
    /// front.
    pub floating: Vec<super::BookObject>,
    /// The pivot tables over the cells.
    pub pivots: Vec<BookPivot>,
}

/// A pivot table of a sheet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BookPivot {
    pub pivot: crate::pivot::FilePivot,
    /// The cells the file shows it in, taken off the sheet by an import. They
    /// land as cells when the table cannot live on. An export leaves them on
    /// the sheet, and this list empty.
    pub figures: Vec<BookCell>,
}

/// One cell: where it is, what it holds, and the place of its style in
/// [`Book::styles`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BookCell {
    pub at: CellRef,
    pub content: BookContent,
    pub style: StyleId,
}

/// What a cell holds, in Trame's terms.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum BookContent {
    /// The raw text Trame stores for a value: a number written in full, a
    /// text, `TRUE` or `FALSE`. Empty for a cell that carries a style alone.
    Literal(String),
    /// A formula. An import carries both texts the codec has, the Trame one
    /// when the translation reached it. An export carries one: the Trame
    /// text of a formula Trame runs, or the Excel text Trame kept verbatim.
    Formula {
        trame: Option<Validated<AmbreFormula>>,
        excel: Option<Validated<ExcelFormula>>,
        cached: Value,
    },
}

/// The layout twin of Trame's cell style record: field for field, variant
/// for variant, so its postcard bytes are the bytes Trame stores. A test of
/// `ambre-trame` holds the two layouts to one.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TrameStyle {
    pub bold: Weight,
    pub italic: Slant,
    pub style: TrameCellStyle,
}

/// The layout twin of Trame's `CellStyle`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TrameCellStyle {
    pub underline: Underline,
    pub strikethrough: Strikethrough,
    pub h_align: HAlign,
    pub v_align: VAlign,
    pub wrap: Wrapping,
    pub fg: Option<Rgb>,
    pub bg: Option<Rgb>,
    pub font: Option<FontFamily>,
    #[serde(with = "ambre_core::font::whole_points")]
    pub size: Option<FontSize>,
    pub format: TrameFormat,
    pub decimals: Option<Bounded<Decimals>>,
    pub borders: Borders,
    pub grouping: Option<Grouping>,
    /// The ISO 4217 code a Currency cell keeps. A file names none, so an
    /// import leaves the cell on the currency of the workbook's locale.
    pub currency: Option<String>,
}

/// The layout twin of Trame's `CellFormat`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TrameFormat {
    #[default]
    General,
    Number,
    Currency,
    Percent,
    Scientific,
    Fraction,
    Date,
    Time,
    Text,
    Custom(String),
}

/// The mark before a stored text that keeps it a text. Trame reads the rest
/// as a text, whatever it holds, as a spreadsheet reads a text typed after an
/// apostrophe. Main reads it, so it stands outside the codec.
pub const QUOTE_PREFIX: char = '\'';
