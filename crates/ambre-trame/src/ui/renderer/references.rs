//! The frames of the cells an open formula reads (`TRAME-UI-366`).

use super::covered::Covers;
use super::*;

/// The side of the grip on the corner of a frame, before the zoom.
const GRIP: f64 = 7.0;

/// Frame the cells of each reference of the open formula in its colour, with
/// a grip on the corner a drag resizes it by. The frame tells the cells apart
/// for a reader who does not see the colour.
pub(crate) fn draw_references<S: DrawSurface>(
    surface: &mut S,
    state: &TrameUiState,
    palette: &Palette,
    inks: &ambre_canvas::theme::ChromePalette,
) {
    let refs = &state.formula_refs;
    let covers = Covers::of(state);
    for (nth, found) in refs.iter().enumerate() {
        // Two that name the same cells share one frame, and one tint.
        if refs
            .iter()
            .take(nth)
            .any(|other| other.cells == found.cells)
        {
            continue;
        }
        let Some(rect) = state.range_pixel_rect(found.cells) else {
            continue;
        };
        let ink = found.ink.on_canvas(inks);
        covers.show(surface, rect.inflate(1.0, 1.0), |surface| {
            surface.fill_rect(rect, ink.with_alpha(0.13));
            surface.stroke_rect(rect, ink, Px::<Surface>::new(2.0));
        });
        // The grip shows with the last cell alone: a frame cut by the edge
        // has no corner to hold.
        if state.cell_pixel_rect(found.cells.bottom_right).is_some() {
            let half = GRIP / 2.0;
            let grip = Rect::new(
                rect.x1 - half,
                rect.y1 - half,
                rect.x1 + half,
                rect.y1 + half,
            );
            covers.show(surface, grip.inflate(1.0, 1.0), |surface| {
                surface.fill_rect(grip, ink);
                surface.stroke_rect(grip, palette.content_bg, Px::<Surface>::new(1.0));
            });
        }
    }
}
