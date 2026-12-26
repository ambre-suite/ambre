//! The colours a written file takes for the series that name none.

use ambre_core::Rgb;

/// The first six colours of a chart on a light background (`CHART-053`).
pub(crate) const SLOTS: [Rgb; 6] = [
    Rgb::from_bits(0x25_7d_e0),
    Rgb::from_bits(0xf4_72_30),
    Rgb::from_bits(0x00_b8_94),
    Rgb::from_bits(0xf2_a6_00),
    Rgb::from_bits(0xee_7f_ac),
    Rgb::from_bits(0x00_8a_17),
];

/// The colour of the series, or of the slice, at `slot`.
pub(crate) fn slot_colour(slot: usize) -> Rgb {
    let mut colours = SLOTS.iter().copied().cycle();
    colours.nth(slot % SLOTS.len()).unwrap_or_default()
}

/// A theme part whose six accents are those colours.
///
/// A series with no colour of its own is written as the accent of its place.
/// A file with no theme leaves such a series without a fill in LibreOffice.
pub const THEME: &str = include_str!("parts/theme.xml");

/// The tests of the theme.
#[cfg(test)]
#[path = "theme_tests.rs"]
mod tests;
