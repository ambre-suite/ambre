//! The dashed outline of the margins of a sheet, while the ruler shows.

use super::walk::PagePalette;
use ambre_core::{Px, Surface};
use ambre_draw::{Affine, DrawSurface, Line, Point, Rect};

/// The length of one dash of the margin box, and of the gap after it.
const MARGIN_DASH: Px<Surface> = Px::<Surface>::new(4.0);
const MARGIN_GAP: Px<Surface> = Px::<Surface>::new(3.0);

/// The content box of a sheet, from its top-left corner: what the four
/// margins leave.
pub(super) fn margin_box(layout: &crate::logic::layout::pass::PageLayout) -> Rect {
    let x0 = f64::from(layout.margin_left.get());
    let y0 = f64::from(layout.margin_top.get());
    Rect::new(
        x0,
        y0,
        x0 + f64::from(layout.content_width.get()),
        y0 + f64::from(layout.content_height.get()),
    )
}

/// The colour of the margin box: the accent, at a third.
pub(crate) fn margin_ink(palette: &PagePalette) -> ambre_draw::Color {
    palette.accent.multiply_alpha(0.33)
}

/// The dashed outline of the margins on a sheet, at `top` down the column
/// (`PROSE-UI-288`). The screen draws it while the ruler shows, so a bare
/// page reads clean. A print walks no sheet of this pass, so the paper never
/// carries it.
pub(super) fn paint_margins<S: DrawSurface>(
    surface: &mut S,
    palette: &PagePalette,
    top: Px<Surface>,
    margins: Rect,
) {
    if margins.width() <= 0.0 || margins.height() <= 0.0 {
        return;
    }
    let ink = margin_ink(palette);
    let hair = Px::<Surface>::new(1.0);
    surface.push_transform(Affine::translate((0.0, top.get())));
    let edges = [
        (margins.origin(), (1.0, 0.0), margins.width()),
        (
            Point::new(margins.x0, margins.y1),
            (1.0, 0.0),
            margins.width(),
        ),
        (margins.origin(), (0.0, 1.0), margins.height()),
        (
            Point::new(margins.x1, margins.y0),
            (0.0, 1.0),
            margins.height(),
        ),
    ];
    for (from, (dx, dy), length) in edges {
        let mut at = 0.0;
        while at < length {
            let end = (at + MARGIN_DASH.get()).min(length);
            surface.stroke_line(
                Line::new(
                    (from.x + dx * at, from.y + dy * at),
                    (from.x + dx * end, from.y + dy * end),
                ),
                ink,
                hair,
            );
            at = end + MARGIN_GAP.get();
        }
    }
    surface.pop_transform();
}
