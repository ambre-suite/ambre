//! Read the range a person types in a field, pure for the host tier.
//!
//! The formula parser stays out of the first download: a field of the panel
//! names plain cells, never a sheet or an expression.

use ambre_bus::{CellPos, CellRect, Col, Row};
use ambre_core::index::Pos;

use crate::logic::document::columns::alpha_to_col;

/// The range `text` names: `C2`, `C2:C8`, whole columns as `C:D`, or whole
/// rows as `2:4`. Case, spaces and `$` marks count for nothing. `None` for
/// any other text, and for a cell past the end of the sheet.
pub fn typed_range(text: &str) -> Option<CellRect> {
    let text = text.replace([' ', '$'], "").to_ascii_uppercase();
    let (from, to) = match text.split_once(':') {
        Some((from, to)) => (corner(from)?, corner(to)?),
        None => {
            let (Some(col), Some(row)) = corner(&text)? else {
                return None;
            };
            return Some(CellRect::cell(CellPos::new(row, col)));
        }
    };
    let (first, last) = match (from, to) {
        ((Some(c0), Some(r0)), (Some(c1), Some(r1))) => {
            (CellPos::new(r0, c0), CellPos::new(r1, c1))
        }
        ((Some(c0), None), (Some(c1), None)) => (
            CellPos::new(Pos::ZERO, c0.min(c1)),
            CellPos::new(crate::LAST_ROW, c0.max(c1)),
        ),
        ((None, Some(r0)), (None, Some(r1))) => (
            CellPos::new(r0.min(r1), Pos::ZERO),
            CellPos::new(r0.max(r1), crate::LAST_COL),
        ),
        _ => return None,
    };
    Some(CellRect::spanning(first, last))
}

/// The column and the row of a corner, each absent for a whole line.
type Corner = (Option<Pos<Col>>, Option<Pos<Row>>);

/// The column and the row a corner names, each absent when the text gives
/// none. `None` when a part names no line of the sheet.
fn corner(text: &str) -> Option<Corner> {
    let split = text
        .find(|c: char| !c.is_ascii_uppercase())
        .unwrap_or(text.len());
    let (letters, digits) = text.split_at(split);
    let col = match letters {
        "" => None,
        letters => Some(
            alpha_to_col(letters)
                .ok()
                .filter(|c| *c <= crate::LAST_COL)?,
        ),
    };
    let row = match digits {
        "" => None,
        digits if digits.starts_with('+') => return None,
        digits => {
            let row = Pos::<Row>::new(digits.parse::<u32>().ok()?.checked_sub(1)?);
            Some((row <= crate::LAST_ROW).then_some(row)?)
        }
    };
    Some((col, row))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::data_forms::a1;

    /// `TRAME-UI-310`: a field reads the cells as a person writes them.
    #[test]
    fn a_field_reads_cells_columns_and_rows() {
        for (typed, read) in [
            ("C2", "C2"),
            (" $c$2 : c8 ", "C2:C8"),
            ("C8:C2", "C2:C8"),
            ("AA10:AB12", "AA10:AB12"),
        ] {
            assert_eq!(typed_range(typed).map(a1).as_deref(), Some(read), "{typed}");
        }
        let columns = typed_range("d:c").expect("two columns");
        assert_eq!(columns.top_left, CellPos::new(Pos::ZERO, Pos::new(2)));
        assert_eq!(
            columns.bottom_right,
            CellPos::new(crate::LAST_ROW, Pos::new(3))
        );
        let rows = typed_range("2:4").expect("three rows");
        assert_eq!(rows.top_left, CellPos::new(Pos::new(1), Pos::ZERO));
        assert_eq!(
            rows.bottom_right,
            CellPos::new(Pos::new(3), crate::LAST_COL)
        );
    }

    /// `TRAME-UI-310`: a text that names no cell of the sheet reads as none.
    #[test]
    fn a_field_refuses_what_names_no_cell() {
        for typed in [
            "",
            "C",
            "2",
            "C0",
            "C2:",
            ":C8",
            "C2:D",
            "2C",
            "C2:C8:C9",
            "C+2",
            "Prices",
            "ZZZZZZ1",
            "A99999999999",
            "é2",
        ] {
            assert_eq!(typed_range(typed), None, "{typed}");
        }
    }
}
