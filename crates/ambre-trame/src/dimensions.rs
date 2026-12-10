//! The sizes of a Trame grid: its row and column counts, and the default
//! and bounding sizes of a row and a column. The Logic thread clamps to them,
//! and the UI lays out the virtual scroll with them.

use ambre_bus::{Col, Row};
use ambre_core::index::{Len, Pos};
use ambre_core::{Doc, Px};

/// The width of a column never resized, before the zoom. The Logic thread fills
/// the viewport slice with it, and the UI lays out the columns past the slice.
pub const COL_WIDTH: Px<Doc> = Px::<Doc>::new(92.0);

/// The height of a row never resized, before the zoom.
pub const ROW_HEIGHT: Px<Doc> = Px::<Doc>::new(26.0);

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
