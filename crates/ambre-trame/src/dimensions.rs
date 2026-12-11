//! The sizes of a Trame grid: its row and column counts, and the default
//! and bounding sizes of a row and a column. The Logic thread clamps to them,
//! and the UI lays out the virtual scroll with them.

use ambre_bus::{Col, Row};
use ambre_core::index::{Len, Pos};
use ambre_core::{Doc, Px};

/// The width of a column never resized, before the zoom. The Logic thread fills
/// the viewport slice with it, and the UI lays out the columns past the slice.
pub const COL_WIDTH: Px<Doc> = Px::<Doc>::new(92.0);

/// The line the default body font takes, before the zoom: Noto Sans sets its
/// ascent and descent on 2789 units of a 2048-unit em (`TRAME-UI-197`).
pub const BODY_LINE: Px<Doc> = Px::<Doc>::new(crate::render::BODY_SIZE.get() * 2789.0 / 2048.0);
/// The advance of one digit of the header face before the zoom: every digit
/// of Noto Sans takes 1171 units of a 2048-unit em (`TRAME-UI-198`).
pub const HEADER_DIGIT: Px<Doc> =
    Px::<Doc>::new(crate::render::HEADER_SIZE.get() * 1171.0 / 2048.0);
/// The padding above and below the line of a row never resized. 3 px keeps
/// the 26 px row of the mockup at the 11 point default (`TRAME-UI-197`).
pub const CELL_PAD_Y: Px<Doc> = Px::<Doc>::new(3.0);
/// The height of a row never resized, before the zoom: the line of the default
/// font and its padding, rounded to a whole pixel (`TRAME-UI-197`). A change
/// of the default font moves the row with it.
pub const ROW_HEIGHT: Px<Doc> = Px::<Doc>::new((BODY_LINE.get() + 2.0 * CELL_PAD_Y.get()).round());

/// The narrowest a resize leaves a column. The UI preview and the stored width
/// clamp to the same value.
pub const MIN_COL_WIDTH: Px<Doc> = Px::<Doc>::new(24.0);

/// The shortest a resize leaves a row.
pub const MIN_ROW_HEIGHT: Px<Doc> = Px::<Doc>::new(12.0);

/// The widest a column gets, from a local resize or from a peer. The bound
/// keeps the sum of every width finite.
pub const MAX_COL_WIDTH: Px<Doc> = Px::<Doc>::new(4096.0);

/// The tallest a row gets, from a local resize or from a peer.
pub const MAX_ROW_HEIGHT: Px<Doc> = Px::<Doc>::new(2048.0);

/// Total number of rows in a Trame grid (0-based indices `0..TOTAL_ROWS`).
pub const TOTAL_ROWS: Len<Row> = Len::<Row>::new(100_000);

/// Total number of columns in a Trame grid (0-based indices `0..TOTAL_COLS`).
pub const TOTAL_COLS: Len<Col> = Len::<Col>::new(1_000);

/// The last row of a Trame grid.
pub const LAST_ROW: Pos<Row> = Pos::<Row>::new(TOTAL_ROWS.get() - 1);

/// The last column of a Trame grid.
pub const LAST_COL: Pos<Col> = Pos::<Col>::new(TOTAL_COLS.get() - 1);
