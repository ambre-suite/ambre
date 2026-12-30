//! The turn a drawing states for a picture: a mirror, then quarter turns
//! clockwise. The anchor of a picture on its side is the box it shows in, as
//! Excel writes it. The extent of its form is that of the file.

use ambre_core::Orientation;
use ambre_opc::dom::Element;

/// A quarter turn, in the sixty thousandths of a degree the format counts in.
const QUARTER: i64 = 90 * 60_000;

/// The attributes of the form that shows a file turned by `turn`.
pub(super) const fn attributes(turn: Orientation) -> &'static [(&'static str, &'static str)] {
    match turn {
        Orientation::Upright => &[],
        Orientation::Rotate90 => &[("rot", "5400000")],
        Orientation::Rotate180 => &[("rot", "10800000")],
        Orientation::Rotate270 => &[("rot", "16200000")],
        Orientation::FlipHorizontal => &[("flipH", "1")],
        Orientation::FlipVertical => &[("flipV", "1")],
        Orientation::Transverse => &[("rot", "5400000"), ("flipH", "1")],
        Orientation::Transpose => &[("rot", "16200000"), ("flipH", "1")],
    }
}

/// The turn `form` states, or `None` for one that is no quarter turn.
pub(super) fn of(form: &Element) -> Option<Orientation> {
    let by = match form.attr("rot") {
        Some(by) => by.parse::<i64>().ok()?,
        None => 0,
    };
    let flips = |name| matches!(form.attr(name), Some("1" | "true"));
    // A mirror from top to bottom is one from left to right, half a turn on.
    let (across, down) = (flips("flipH"), flips("flipV"));
    let half = if down { 2 * QUARTER } else { 0 };
    Some(
        match ((by + half).rem_euclid(4 * QUARTER), across != down) {
            (0, false) => Orientation::Upright,
            (QUARTER, false) => Orientation::Rotate90,
            (HALF, false) => Orientation::Rotate180,
            (THREE, false) => Orientation::Rotate270,
            (0, true) => Orientation::FlipHorizontal,
            (QUARTER, true) => Orientation::Transverse,
            (HALF, true) => Orientation::FlipVertical,
            (THREE, true) => Orientation::Transpose,
            _ => return None,
        },
    )
}

const HALF: i64 = 2 * QUARTER;
const THREE: i64 = 3 * QUARTER;
