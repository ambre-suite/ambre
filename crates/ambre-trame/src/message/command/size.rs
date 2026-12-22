//! The size a user types in the Size group of the sheet panel, and why a
//! size can be refused (`TRAME-UI-221` to `TRAME-UI-223`).

use crate::{MAX_COL_WIDTH, MAX_ROW_HEIGHT, MIN_COL_WIDTH, MIN_ROW_HEIGHT};
use ambre_core::{Doc, Px};

/// A size typed for the lines the selection spans, in CSS pixels before the
/// zoom, as the document stores it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineSize {
    /// The width of each column the selection spans.
    ColWidth(Px<Doc>),
    /// The height of each row the selection spans.
    RowHeight(Px<Doc>),
}

/// Why a typed size is refused. The stored sizes stay as they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizeRefusal {
    /// The text names no number.
    NotANumber,
    /// A width outside the size range of a column.
    ColOutOfRange,
    /// A height outside the size range of a row.
    RowOutOfRange,
}

impl std::fmt::Display for SizeRefusal {
    /// The words the field shows beside the refused size.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NotANumber => ambre_commands::tr!(
                "a size is a number of pixels",
                "une taille est un nombre de pixels"
            ),
            Self::ColOutOfRange => ambre_commands::tr!(
                "a column is 24 to 4096 pixels wide",
                "une colonne fait de 24 \u{e0} 4096 pixels de large"
            ),
            Self::RowOutOfRange => ambre_commands::tr!(
                "a row is 12 to 2048 pixels high",
                "une ligne fait de 12 \u{e0} 2048 pixels de haut"
            ),
        })
    }
}

impl LineSize {
    /// The size, or why its axis refuses it. A size outside the range is
    /// refused, never clamped: the user typed it (`TRAME-UI-223`).
    ///
    /// # Errors
    ///
    /// [`SizeRefusal`] for a size that is no number, or out of its range.
    pub fn checked(self) -> Result<Self, SizeRefusal> {
        let (size, min, max, refusal) = match self {
            Self::ColWidth(w) => (w, MIN_COL_WIDTH, MAX_COL_WIDTH, SizeRefusal::ColOutOfRange),
            Self::RowHeight(h) => (
                h,
                MIN_ROW_HEIGHT,
                MAX_ROW_HEIGHT,
                SizeRefusal::RowOutOfRange,
            ),
        };
        if !size.is_finite() {
            return Err(SizeRefusal::NotANumber);
        }
        if size < min || size > max {
            return Err(refusal);
        }
        Ok(self)
    }
}
