//! The sheets of the pages and their soft shadow. A page is the sheet, so
//! the walk never draws one. The screen paints each sheet before the walk.

use super::walk::PagePalette;
use ambre_core::{Px, Surface};
use ambre_draw::{Affine, DrawSurface, Rect};

/// How far the shadow falls below the sheet.
const SHADOW_DROP: Px<Surface> = Px::<Surface>::new(2.0);
/// How far the shadow spreads past the sheet, in rings of one pixel. The
/// rings overlap, so the shadow is darkest at the sheet's edge and fades out.
const SHADOW_SPREAD: Px<Surface> = Px::<Surface>::new(6.0);
/// How far the shadow reaches past the sheet, on any side.
pub(super) const SHADOW_REACH: Px<Surface> =
    Px::<Surface>::new(SHADOW_SPREAD.get() + SHADOW_DROP.get());

/// The colour of one ring of a sheet's shadow.
pub(crate) fn shadow_ring(palette: &PagePalette) -> ambre_draw::Color {
    // One ring at three hundredths: six of them reach about a sixth.
    palette.shadow.multiply_alpha(0.03)
}

/// A sheet and its soft shadow, at `top` down the column. The page itself is
/// the sheet, so the walk never draws one. The sheet is paper on the ground:
/// the shadow alone sets it off, with no outline.
pub(super) fn paint_sheet<S: DrawSurface>(
    surface: &mut S,
    palette: &PagePalette,
    top: Px<Surface>,
    width: Px<Surface>,
    height: Px<Surface>,
) {
    let sheet = Rect::new(0.0, 0.0, width.get(), height.get());
    surface.push_transform(Affine::translate((0.0, top.get())));
    let ring = shadow_ring(palette);
    let drop = SHADOW_DROP.get();
    let mut spread = 1.0;
    while spread <= SHADOW_SPREAD.get() {
        surface.fill_rect(
            Rect::new(
                -spread,
                drop - spread,
                width.get() + spread,
                height.get() + drop + spread,
            ),
            ring,
        );
        spread += 1.0;
    }
    surface.fill_rect(sheet, palette.sheet);
    surface.pop_transform();
}

/// One slice of the sheet of a flow, at `top` down the column
/// (`PROSE-UI-354`). The slices touch, so the sheet reads as one: the shadow
/// falls on its two sides alone, and no margin is outlined.
pub(super) fn paint_flow_slice<S: DrawSurface>(
    surface: &mut S,
    palette: &PagePalette,
    top: Px<Surface>,
    width: Px<Surface>,
    height: Px<Surface>,
) {
    surface.push_transform(Affine::translate((0.0, top.get())));
    let ring = shadow_ring(palette);
    let mut spread = 1.0;
    while spread <= SHADOW_SPREAD.get() {
        surface.fill_rect(
            Rect::new(-spread, 0.0, width.get() + spread, height.get()),
            ring,
        );
        spread += 1.0;
    }
    surface.fill_rect(
        Rect::new(0.0, 0.0, width.get(), height.get()),
        palette.sheet,
    );
    surface.pop_transform();
}
