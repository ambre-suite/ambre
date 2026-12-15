//! The ink of a line that carries no colour, on the ground it lies on.

use ambre_canvas::Palette;
use ambre_core::Rgba;
use ambre_draw::Color;

use super::board::ink_on;
use crate::message::BoardGround;

/// The 8-bit channels of `colour`.
fn rgba(colour: Color) -> Rgba {
    let [r, g, b, a] = colour.to_rgba8().to_u8_array();
    Rgba::from_channels(r, g, b, a)
}

/// The colour the board lies on in the theme of `palette`. A theme ground
/// follows the theme, and a tint draws as it is in both themes.
fn ground_colour(palette: &Palette, ground: BoardGround) -> Rgba {
    match ground {
        BoardGround::Theme => rgba(palette.ground),
        BoardGround::Tint(tint) => tint,
    }
}

/// The ink of a line with no colour of its own on `ground` (`TOILE-UI-446`).
/// It is the text token of the light theme or of the dark one, whichever
/// contrasts more. A tint ignores the theme, so the ground decides.
pub(crate) fn ground_ink(palette: &Palette, ground: BoardGround) -> Rgba {
    let [dark, light] = [ambre_canvas::Theme::Light, ambre_canvas::Theme::Dark]
        .map(|theme| rgba(theme.chrome_palette().text));
    ink_on(ground_colour(palette, ground), dark, light)
}
