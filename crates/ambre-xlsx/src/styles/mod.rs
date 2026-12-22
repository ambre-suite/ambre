//! The styles part: fonts, fills, borders, number formats and the cell
//! formats that combine them, read into Trame's cell style and written back.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use ambre_core::{
    Bounded, FontFamily, FontSize, Grouping, Rgb, Slant, Strikethrough, Underline, Validated,
    Weight, Wrapping,
};

use crate::conditional::Highlight;
use crate::model::{
    BorderStyle, Borders, CellBorder, CellStyle, Decimals, FormatCode, HAlign, NumberFormat, VAlign,
};
use crate::report::{Outcome, Report, XlsxConstruct};
use crate::xml::{self, Element};

/// The number format codes: the built-in ids, read and written.
mod number_format;
/// The default font, the theme colours and the palette a read resolves against.
mod palette;
/// The read of the styles part into the style of each cell format.
mod read;
/// The write of the styles part from the styles of a workbook.
mod write;
use number_format::{builtin_code, builtin_id};
pub(crate) use number_format::{code_of, is_calendar_date, number_format_of};

use palette::written_default_font;
pub(crate) use palette::{DefaultFont, Palette, Theme};
pub(crate) use read::read;
pub(crate) use write::write;

/// The tests of the styles part.
#[cfg(test)]
#[path = "styles_tests.rs"]
mod tests;
