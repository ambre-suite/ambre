//! The spellings a mark value is stored in: a font size and a colour, which
//! the HTML writer and the document import read as well.

use ambre_core::{FontSize, Rgb, Rgba};

use crate::engine::prose::html_read::marks::FONT_SIZE_MAX;

/// The spelling a pasted size lands in, as Prose's paste reads a size. One
/// past the cap lands at the cap (`CANVAS-088`), and one under a point lands
/// at none.
pub(in crate::engine::prose) fn pasted_size(size: FontSize) -> Option<String> {
    let points = size.points().min(FONT_SIZE_MAX.points());
    if points < 1.0 {
        return None;
    }
    // A pasted size is a whole number of half points. So it is spelled as
    // the shortest decimal that reads back as it, as Prose's grammar spells
    // a size. The module thus links no float formatter.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the size is a whole number of half points in one to 1638 points"
    )]
    let halves = (points * 2.0).round() as u32;
    Some(if halves.is_multiple_of(2) {
        (halves / 2).to_string()
    } else {
        format!("{}.5", halves / 2)
    })
}

/// The one spelling a colour is stored as: six digits when opaque, eight
/// otherwise, in lower case, as Prose's mark grammar spells it.
pub(in crate::engine::prose) fn canonical_color(rgba: Rgba) -> String {
    match rgba.channels() {
        [_, _, _, 0xFF] => format!("#{:06x}", rgba.rgb().bits()),
        _ => format!("#{:08x}", rgba.bits()),
    }
}

/// A colour of six or eight hexadecimal digits, the six-digit one opaque.
pub(in crate::engine::prose) fn parse_hex(digits: &str) -> Option<Rgba> {
    if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let bits = u32::from_str_radix(digits, 16).ok()?;
    match digits.len() {
        6 => Some(Rgb::from_bits(bits).to_rgba(ambre_core::Alpha::OPAQUE)),
        8 => Some(Rgba::from_bits(bits)),
        _ => None,
    }
}
