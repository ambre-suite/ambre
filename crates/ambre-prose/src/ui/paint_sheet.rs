//! The sheets of the pages and the line around them. A page is the sheet,
//! so the walk never draws one. The screen paints each sheet before the walk.

use super::walk::PagePalette;
use crate::message::Page;
use ambre_core::index::{Len, Pos};
use ambre_core::{Px, Surface};
use ambre_draw::{Affine, DrawSurface, Rect};

/// Which edges of a sheet meet the ground, and so take the line
/// (`PROSE-UI-414`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Outline {
    /// The sheet stands apart: the line runs round it.
    Round,
    /// The first of sheets that touch: no line under it.
    OpenBelow,
    /// The last of sheets that touch: no line over it.
    OpenAbove,
    /// A sheet between two it touches: its two sides alone.
    Sides,
}

impl Outline {
    /// The outline of `page` among `count` pages. Sheets that touch read as
    /// one sheet, so the line runs over the first and under the last alone.
    pub(super) fn of(page: Pos<Page>, count: Len<Page>, touching: Touching) -> Self {
        let first = page == Pos::<Page>::ZERO;
        let last = count.last().is_none_or(|last| page >= last);
        match (touching, first, last) {
            (Touching::Apart, ..) | (Touching::Touch, true, true) => Self::Round,
            (Touching::Touch, true, false) => Self::OpenBelow,
            (Touching::Touch, false, true) => Self::OpenAbove,
            (Touching::Touch, false, false) => Self::Sides,
        }
    }
}

/// Whether the sheets of the column stand apart or touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Touching {
    /// A gutter of ground between two sheets.
    Apart,
    /// No gutter: hidden page breaks, or the slices of a flow.
    Touch,
}

/// A sheet and the line around it, at `top` down the column. The page
/// itself is the sheet, so the walk never draws one. The line lies outside
/// the sheet, `hair` wide: one pixel of the canvas at the zoom in force
/// (`PROSE-UI-413`). No shadow falls on the ground or on the next sheet.
pub(super) fn paint_sheet<S: DrawSurface>(
    surface: &mut S,
    palette: &PagePalette,
    (top, width, height): (Px<Surface>, Px<Surface>, Px<Surface>),
    outline: Outline,
    hair: Px<Surface>,
) {
    let (w, h, hair) = (width.get(), height.get(), hair.get());
    surface.push_transform(Affine::translate((0.0, top.get())));
    surface.fill_rect(Rect::new(0.0, 0.0, w, h), palette.sheet);
    let line = palette.sheet_border;
    surface.fill_rect(Rect::new(-hair, 0.0, 0.0, h), line);
    surface.fill_rect(Rect::new(w, 0.0, w + hair, h), line);
    if matches!(outline, Outline::Round | Outline::OpenBelow) {
        surface.fill_rect(Rect::new(-hair, -hair, w + hair, 0.0), line);
    }
    if matches!(outline, Outline::Round | Outline::OpenAbove) {
        surface.fill_rect(Rect::new(-hair, h, w + hair, h + hair), line);
    }
    surface.pop_transform();
}
