//! The place of a floating picture, and how it lets the text run around it.

use ambre_core::{PrintLength, Pt};

use crate::floating::{Across, Down, Frame, Wrap};
use crate::read::values::{alignment, emu};
use crate::xml::{Element, Ns};

/// The frame of a `wp:anchor`, on a page whose text is `column` wide.
pub(super) fn frame(anchor: &Element, column: Option<PrintLength<Pt>>) -> Frame {
    let count = |value: Option<&str>| value.and_then(|v| v.trim().parse::<i64>().ok()).map(emu);
    let length = |name: &str| count(anchor.attr(Ns::None, name)).unwrap_or(PrintLength::ZERO);
    let wrap = if anchor.child(Ns::Wp, "wrapSquare").is_some() {
        Wrap::Box
    } else if ["wrapTight", "wrapThrough"]
        .iter()
        .any(|name| anchor.child(Ns::Wp, name).is_some())
    {
        Wrap::Outline
    } else {
        Wrap::Apart
    };
    let from = |name: &str| {
        let place = anchor.child(Ns::Wp, name)?;
        Some((
            place,
            place.attr(Ns::None, "relativeFrom").unwrap_or_default(),
        ))
    };
    let offset = |place: &Element| {
        let text = place.child(Ns::Wp, "posOffset")?.text();
        count(Some(text.as_str()))
    };
    let side = |place: &Element| {
        let text = place.child(Ns::Wp, "align")?.text();
        alignment(text.trim())
    };
    let across = from("positionH").map_or(Across::Elsewhere, |(place, from)| {
        let of_column = matches!(from, "column" | "margin");
        match (side(place), offset(place)) {
            (Some(side), _) if of_column => Across::Side(side),
            (Some(side), _) => Across::Toward(side),
            (None, Some(left)) if of_column => Across::At(left),
            (None, _) => Across::Elsewhere,
        }
    });
    let down = from("positionV").map_or(Down::Top, |(place, from)| {
        if matches!(from, "paragraph" | "line") {
            Down::under(offset(place).unwrap_or(PrintLength::ZERO))
        } else {
            Down::Elsewhere
        }
    });
    let width = anchor
        .child(Ns::Wp, "extent")
        .and_then(|extent| count(extent.attr(Ns::None, "cx")))
        .unwrap_or(PrintLength::ZERO);
    Frame {
        wrap,
        across,
        down,
        width,
        distances: (length("distL"), length("distR")),
        column,
    }
}
