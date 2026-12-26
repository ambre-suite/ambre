//! The lengths of a drawing, which the format counts in English metric units.
//! A pixel at 96 dots per inch is 9 525 of them.

use ambre_core::{Doc, Px};

const EMU_PER_PIXEL: f64 = 9_525.0;

/// The length of `text` units. A text that is no number is no length.
pub(super) fn length_of(text: &str) -> Option<Px<Doc>> {
    let units: f64 = text.trim().parse().ok()?;
    let pixels = (units / EMU_PER_PIXEL) as f32;
    pixels.is_finite().then(|| Px::new(pixels))
}

/// `length` in the units of the format.
pub(super) fn units_of(length: Px<Doc>) -> String {
    ((f64::from(length.get()) * EMU_PER_PIXEL).round() as i64).to_string()
}
