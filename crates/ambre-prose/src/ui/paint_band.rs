//! What the page paints while the user writes a header or a footer: a grey
//! ground behind each field. The veil over the body lies in the chrome, since
//! the canvas draws every fill under the glyphs (`PROSE-UI-605`,
//! `features/ambre-spec-prose-headers-footers.md section 4`).

use ambre_draw::{DrawSurface, Rect};

use super::paint::{LocalCaret, PagePalette, ScreenBlock};
use super::state::ProseUiState;

/// The part of the muted ink behind a field.
const FIELD_GROUND: f32 = 0.18;

impl ProseUiState {
    /// Fill behind each field of the band that holds the caret, under its
    /// glyphs.
    pub(super) fn paint_fields<S: DrawSurface>(
        &self,
        surface: &mut S,
        palette: &PagePalette,
        block: &ScreenBlock,
    ) {
        if block.local == LocalCaret::Hidden || self.band_focus().is_none() {
            return;
        }
        let Some(band) = self.page_run(block.id) else {
            return;
        };
        let ground = palette.muted.multiply_alpha(FIELD_GROUND);
        let at = block.placed.origin.to_vec2();
        for field in band.fields.iter() {
            for shown in block.run.data().range_boxes(field.shown) {
                let shown = Rect::new(shown.x0, shown.y0, shown.x1, shown.y1);
                surface.fill_rect(shown + at, ground);
            }
        }
    }
}
