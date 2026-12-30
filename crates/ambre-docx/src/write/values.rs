//! The values the format spells: initials, ids, colors and lengths.

use ambre_core::{FontSize, PrintLength, Pt, Rgb};

/// The EMUs in one point.
const EMU_PER_PT: f32 = 12_700.0;

/// The twips in one point.
const TWIPS_PER_PT: f32 = 20.0;

/// The initials Word shows on a comment: the first letter of each word of
/// the author's name.
pub(super) fn initials(author: &str) -> String {
    author
        .split_whitespace()
        .filter_map(|word| word.chars().next())
        .collect()
}

/// A paragraph id, `ST_LongHexNumber`, below `0x80000000` as Word requires.
pub(super) fn paragraph_id(number: u32) -> String {
    format!("{:08X}", number & 0x7FFF_FFFF)
}

pub(super) fn hex(color: Rgb) -> String {
    format!("{:06X}", color.bits())
}

pub(super) fn twips(length: PrintLength<Pt>) -> String {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a page length in twips fits an i64"
    )]
    let twips = (length.get() * TWIPS_PER_PT).round() as i64;
    twips.to_string()
}

pub(super) fn emu(length: PrintLength<Pt>) -> String {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a picture's EMU count fits an i64"
    )]
    let emu = (length.get() * EMU_PER_PT).round() as i64;
    emu.max(0).to_string()
}

pub(super) fn half_points(size: FontSize) -> String {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a font size in half points fits"
    )]
    let half = (size.points() * 2.0).round() as i64;
    half.to_string()
}
