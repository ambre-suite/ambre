// ambre-trame/src/render/narrow.rs
//
// What a number wider than its room draws in place of its text
// (`TRAME-UI-266`, `TRAME-UI-267`). A cut number reads as a smaller one, so a
// number is rounded or marked, never cut.

use super::cells::CutLine;
use super::*;
use crate::message::Overwide;
use ambre_client_core::{Decimal, DecimalPlace};
use ambre_core::Surface;
use ambre_core::index::{Delta, Len};

/// How far a line may pass its room and still count as one that fits. The
/// shaped widths differ by a rounding error from one zoom to the next, and the
/// padding takes it.
pub(super) const FIT_SLACK: Px<Surface> = Px::<Surface>::new(0.5);

/// The mark a number too wide for its room is filled with.
const MARK: char = '#';

/// What shows in place of a number that `room` cannot hold. It is the number
/// with fewer decimals when its cell rounds, else the marks that fill the
/// room, one at least. `width_of` measures a shaped text.
pub(super) fn narrow_number(
    content: &CellContent<'_>,
    room: Px<Surface>,
    mut width_of: impl FnMut(&str) -> Px<Surface>,
) -> CutLine {
    let room = room + FIT_SLACK;
    if content.overwide == Overwide::Round {
        let shorter = roundings(content);
        // Each rounding is wider than the one before it, so a binary search
        // finds the last that fits.
        let fitting = shorter.partition_point(|text| width_of(text) <= room);
        if let Some(text) = fitting.checked_sub(1).and_then(|last| shorter.get(last)) {
            let text = text.clone();
            let width = width_of(&text);
            return CutLine { text, width };
        }
    }
    let mark = width_of(MARK.encode_utf8(&mut [0; 4])).get();
    let count = if mark > 0.0 { room.get() / mark } else { 1.0 };
    let text: String = std::iter::repeat_n(MARK, (count as usize).max(1)).collect();
    let width = width_of(&text);
    CutLine { text, width }
}

/// The number `content` shows, rounded to no decimal, to one, and so on up to all
/// it has. Each keeps its decimal mark and drops its trailing zeros.
/// A number with no decimal, or with an exponent, has no rounding.
fn roundings(content: &CellContent<'_>) -> Vec<String> {
    let text = content.text;
    let digits = |c: char| c.is_ascii_digit();
    // The decimal mark is the one of the forms of the reader, a point or not.
    let parts = text
        .find(|c: char| !digits(c) && c != '-')
        .map(|at| text.split_at(at))
        .map(|(whole, rest)| (whole, rest, rest.trim_start_matches(|c| !digits(c))));
    let Some((whole, rest, fraction)) = parts.filter(|(.., f)| f.chars().all(digits)) else {
        return Vec::new();
    };
    let mark = rest.strip_suffix(fraction).unwrap_or_default();
    let Ok(value) = format!("{whole}.{fraction}").parse::<f64>() else {
        return Vec::new();
    };
    (0..=fraction.len())
        .map(|places| {
            let fixed = Decimal::new(value).fixed(Delta::ZERO, Len::<DecimalPlace>::of(places));
            let (whole, decimals) = fixed.split_once('.').unwrap_or((&fixed, ""));
            match (whole, decimals.trim_end_matches('0')) {
                // A small negative number rounds to no negative zero.
                ("-0", "") => "0".to_owned(),
                (_, "") => whole.to_owned(),
                (_, decimals) => [whole, mark, decimals].concat(),
            }
        })
        .collect()
}

/// The unit tests of the narrow module.
#[cfg(test)]
#[path = "narrow_tests.rs"]
mod tests;
