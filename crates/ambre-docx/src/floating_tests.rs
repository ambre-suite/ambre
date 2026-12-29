//! The side a frame reads on, and what the reading loses.

use super::{Across, Beside, Down, Fit, Frame, Side, Wrap};
use crate::model::Alignment;
use ambre_core::PrintLength;

fn frame(across: Across) -> Frame {
    Frame {
        wrap: Wrap::Box,
        across,
        down: Down::Top,
        width: PrintLength::new(100.0),
        distances: (PrintLength::new(9.0), PrintLength::new(12.0)),
        column: Some(PrintLength::new(400.0)),
    }
}

const LEFT: Beside = Beside {
    side: Side::Left,
    distance: PrintLength::new(12.0),
};
const RIGHT: Beside = Beside {
    side: Side::Right,
    distance: PrintLength::new(9.0),
};

/// A frame reads on the side it stands at, with the distance
/// of the side the text runs on. One placed by a distance goes to the nearest
/// side, and one in the middle has no text beside it.
#[test]
fn a_frame_reads_on_the_side_it_is_nearest_to() {
    let at = |left: f32| Across::At(PrintLength::new(left));
    for (across, reads) in [
        (Across::Side(Alignment::Start), (Some(LEFT), Fit::Exact)),
        (Across::Side(Alignment::End), (Some(RIGHT), Fit::Exact)),
        (Across::Side(Alignment::Center), (None, Fit::Nearest)),
        (Across::Toward(Alignment::End), (Some(RIGHT), Fit::Nearest)),
        (at(0.0), (Some(LEFT), Fit::Exact)),
        (at(140.0), (Some(LEFT), Fit::Nearest)),
        (at(160.0), (Some(RIGHT), Fit::Nearest)),
        (at(300.0), (Some(RIGHT), Fit::Exact)),
        (Across::Elsewhere, (Some(LEFT), Fit::Nearest)),
    ] {
        assert_eq!(frame(across).beside(), reads, "{across:?}");
    }
}

/// A wrap Prose does not have reads as the nearest one, and
/// is no exact reading.
#[test]
fn a_wrap_with_no_twin_reads_as_the_nearest() {
    let left = frame(Across::Side(Alignment::Start));
    let outline = Frame {
        wrap: Wrap::Outline,
        ..left
    };
    assert_eq!(outline.beside(), (Some(LEFT), Fit::Nearest));
    let lower = Frame {
        down: Down::under(PrintLength::new(20.0)),
        ..left
    };
    assert_eq!(lower.beside(), (Some(LEFT), Fit::Nearest));
    let apart = Frame {
        wrap: Wrap::Apart,
        ..left
    };
    assert_eq!(apart.beside(), (None, Fit::Nearest));
}
