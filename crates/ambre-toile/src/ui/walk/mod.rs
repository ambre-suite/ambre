// ambre-toile/src/ui/walk/mod.rs
// ============================================================================
// The board walk (`CANVAS-074`): what the screen and the page both draw.
//
// It walks the culled, z-ordered `DisplayViewport` in board units and emits
// abstract `DrawSurface` calls. The shapes, paths, strokes and connectors come
// first, then the sticky and text bodies, then the connector captions. The
// screen pushes its camera before the call. The page pushes the transform that
// fits its frame. So the walk never reads a zoom, a density or a pointer. The text is
// laid out in board units too, and the surface scales the glyphs with the
// transform it draws them under.
//
// Screen-only layers live in `render.rs`: the grid, the frame titles, the
// selection and its handles. This module imports no screen module, which
// `crate_boundaries.py` holds.
// ============================================================================

use ambre_draw::{BezPath, Point, Rect};
pub(crate) use paths::{drawn_path, ellipse_path, polyline_path, rect_path, roundrect_path};

/// The board walk, its pictures and its ink.
mod board;
/// A body with the looks of its runs, its paragraphs and its markers.
mod body;
/// The charts, laid out once and painted in the inks of their ground.
mod chart;
/// The ink of a line that carries no colour, on the ground it lies on.
mod ground;
/// The ink of a body on its card, and the contrast that picks it.
mod ink;
/// The card of a note: its shadow, and the size its body fits at.
mod note;
/// The paths of the shapes, from the rectangle to the polyline.
mod paths;

pub use board::{
    BoardView, BoardWalk, DecodedImage, StoredPicture, StoredPictures, TextHost, triangle_path,
};
#[cfg(test)]
pub(crate) use board::{STICKY_FONT_FLOOR, anim_transform, sticky_font_size};
pub(crate) use board::{
    TEXT_PAD, paint_label_plate, resolved_text_ink, rotate_about, sticky_or_style_font_size,
    style_color, text_rotation,
};
pub(crate) use body::{
    MarkerPen, PlacedMarker, body_alignment, body_drop, body_spans, paint_markers, placed_markers,
};
pub use chart::ChartLayouts;
pub(crate) use chart::{BoardWords, board_inks, lay_chart};
#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) use ink::STICKY_INK_ON_DARK;
#[cfg(test)]
pub(crate) use ink::{STICKY_INK, contrast};
pub(crate) use note::fitted_body_size;
#[cfg(test)]
pub(crate) use note::{SHADOW_LAYER, sticky_shadow_layers};
