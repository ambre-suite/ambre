// ambre-toile/src/ui/walk/ink.rs
// ============================================================================
// The ink of a body on its card: the two inks of a sticky note, the inks the
// mockup draws on the fills of the panel, and the WCAG 2 contrast that picks
// between them.
// ============================================================================

use ambre_core::{Doc, Px, Rgba};
use std::sync::LazyLock;

/// The dark ink (RGBA) of a sticky-note body: a near-black, readable on a light
/// card. Independent of the theme (the card is not).
pub(crate) const STICKY_INK: Rgba = Rgba::from_bits(0x1A1A_1AFF);

/// The light ink (RGBA) of a sticky-note body, for a dark card.
pub(crate) const STICKY_INK_ON_DARK: Rgba = Rgba::from_bits(0xFFFF_FFFF);

/// The linear value of each 8-bit sRGB channel (WCAG 2), built once. A sticky
/// body weighs four colours, and computing their powers on every frame cost an
/// eighth of the board walk.
static LINEAR: LazyLock<[f64; 256]> = LazyLock::new(|| {
    std::array::from_fn(|v| {
        let c = v as f64 / 255.0;
        if c <= 0.039_28 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    })
});

/// The relative luminance of an RGBA colour, alpha ignored (WCAG 2).
fn luminance(colour: Rgba) -> f64 {
    // A byte is always inside the table.
    let channel = |c: u8| LINEAR.get(usize::from(c)).copied().unwrap_or(0.0);
    let [r, g, b] = colour.rgb().channels();
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

/// The WCAG 2 contrast ratio of two RGBA colours, from 1 to 21.
pub(crate) fn contrast(a: Rgba, b: Rgba) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// The ink of a sticky body on `card`: of the two inks, the one that contrasts
/// more with the card (`TOILE-UI-262`). The worst card, a mid grey, still
/// reads at four to one. A note with no fill paints the dark ink.
pub(super) fn sticky_ink(card: Option<Rgba>) -> Rgba {
    card.map_or(STICKY_INK, |c| ink_on(c, STICKY_INK, STICKY_INK_ON_DARK))
}

/// Of the inks `dark` and `light`, the one that contrasts more with `floor`.
/// The dark ink wins a tie.
pub(super) fn ink_on(floor: Rgba, dark: Rgba, light: Rgba) -> Rgba {
    if contrast(light, floor) > contrast(dark, floor) {
        light
    } else {
        dark
    }
}

/// The automatic size of a shape's label, in world units: the 14 pixels the
/// mockup draws at zoom 1 (`TOILE-311`).
pub(crate) const SHAPE_LABEL_SIZE: Px<Doc> = Px::<Doc>::new(14.0);

/// The ink the mockup draws on each fill of the panel, as fill then ink
/// (`TOILE-311`, `research/mockups/shared-chrome.html`). Lemon takes the ink
/// of the note the mockup draws on that card.
const SHAPE_INKS: [(Rgba, Rgba); 4] = [
    (Rgba::from_bits(0xFBE7_D2FF), Rgba::from_bits(0x5B34_12FF)),
    (Rgba::from_bits(0xDBE9_F7FF), Rgba::from_bits(0x1D3C_63FF)),
    (Rgba::from_bits(0xFFF3_A8FF), Rgba::from_bits(0x4A40_20FF)),
    (Rgba::from_bits(0xDFF0_E3FF), Rgba::from_bits(0x1F4A_2BFF)),
];

/// The least contrast a label ink keeps on its fill: the WCAG 2 AA ratio for
/// body text.
const LABEL_MIN_CONTRAST: f64 = 4.5;

/// The ink of a shape's label on `fill` (`TOILE-311`). A fill of the panel
/// takes the ink the mockup draws on it. Any other fill takes a dark shade of
/// its own hue, as the mockup's inks are. A shade that reads under the AA
/// ratio, as on a dark fill, gives way to the ink a note takes. A shape with
/// no fill takes the dark ink.
pub(super) fn shape_ink(fill: Option<Rgba>) -> Rgba {
    let Some(fill) = fill else {
        return STICKY_INK;
    };
    let opaque = Rgba::from_bits(fill.bits() | 0xFF);
    if let Some((_, ink)) = SHAPE_INKS.iter().find(|(f, _)| *f == opaque) {
        return *ink;
    }
    let shade = hue_shade(opaque);
    if contrast(shade, opaque) >= LABEL_MIN_CONTRAST {
        shade
    } else {
        sticky_ink(Some(opaque))
    }
}

/// A dark shade of the hue of `colour`: its hue, its saturation held to
/// 0.6, at a lightness of 0.22. The mockup's three inks sit within a few
/// units of this rule on their fills.
fn hue_shade(colour: Rgba) -> Rgba {
    let [r, g, b, _] = colour.channels().map(|c| f64::from(c) / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let light = (max + min) / 2.0;
    let chroma = max - min;
    let sat = if chroma == 0.0 {
        0.0
    } else {
        chroma / (1.0 - (2.0 * light - 1.0).abs())
    };
    let hue = if chroma == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / chroma).rem_euclid(6.0)
    } else if max == g {
        (b - r) / chroma + 2.0
    } else {
        (r - g) / chroma + 4.0
    };
    let (l, s) = (0.22, sat.min(0.6));
    let c = (1.0 - (2.0 * l - 1.0_f64).abs()) * s;
    let x = c * (1.0 - (hue.rem_euclid(2.0) - 1.0).abs());
    let (r1, g1, b1) = match hue as u8 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let byte = |v: f64| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    Rgba::from_channels(byte(r1), byte(g1), byte(b1), 0xFF)
}
