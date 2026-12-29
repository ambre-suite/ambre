//! The text sizes and the padding of a cell and a header, before the zoom.

use ambre_core::FontSize;
use ambre_core::{Doc, Px};

/// Cell text left padding (also the caret's x origin inside a cell).
pub const CELL_PAD_X: Px<Doc> = Px::<Doc>::new(4.0);

/// The room between a bar and the edges of its cell (`TRAME-UI-347`).
pub(super) const BAR_INSET: Px<Doc> = Px::<Doc>::new(2.0);

/// The room above and below the text of a row that fits it. The default row
/// is one line of the default font and this room twice (`TRAME-UI-197`).
pub const ROW_PAD_Y: Px<Doc> = Px::<Doc>::new(3.0);

/// Body font size of a cell that carries none, in points: the `Noto Sans 11`
/// of the mockup's panel (`TRAME-327`).
pub const BODY_FONT: FontSize = FontSize::from_whole_points(11);

/// Body font size in px, shared by the cell renderer and the edit overlay. It
/// is [`BODY_FONT`] laid out, 96 px to 72 points.
pub const BODY_SIZE: Px<Doc> = Px::<Doc>::new(11.0 * (96.0 / 72.0));

/// The px size parley lays a cell's text out in, before the zoom. The bus
/// carries points, so an explicit size goes through [`FontSize::to_px`] as in
/// every other view.
#[must_use]
pub fn cell_font_size(size: Option<FontSize>) -> Px<Doc> {
    size.map_or(BODY_SIZE, FontSize::to_px)
}

/// Header label font size (column letters + row numbers), before the zoom.
pub const HEADER_SIZE: Px<Doc> = Px::<Doc>::new(11.0);
