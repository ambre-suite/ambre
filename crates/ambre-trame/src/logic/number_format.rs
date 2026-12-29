//! The number formats of a cell that read its value as a calendar or through a
//! pattern (`trame-number-formats`). `packing::format_number` dispatches here.
//! The pattern language is in `ambre-client-core`, which a chart reads too.

pub(crate) use ambre_client_core::number_pattern::{
    ShownAs, check_pattern, format_custom, format_date, format_time,
};

use crate::message::CellFormat;

/// What `format` shows a number as.
pub(crate) fn shown_as(format: &CellFormat) -> ShownAs {
    match format {
        CellFormat::Date => ShownAs::Date,
        CellFormat::Custom(pattern) => ShownAs::of_pattern(pattern),
        _ => ShownAs::Number,
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "number_format_tests.rs"]
mod tests;
