use super::*;
use crate::message::ShapeKind;

const RECT: ElementKind = ElementKind::Shape(ShapeKind::Rect);

fn placed(x0: f64, y0: f64, x1: f64, y1: f64) -> Placed {
    Placed {
        bounds: Rect::new(x0, y0, x1, y1),
        turn: Radians::ZERO,
    }
}

/// Whether the frame takes the item.
fn takes(frame: &Placed, item: &Placed, kind: ElementKind) -> bool {
    frame.takes(item, kind) == Side::Inside
}

/// `TOILE-339`: the centre decides, the edge of the frame included. A turned
/// frame takes what its turned box holds.
#[test]
fn a_frame_takes_an_element_by_its_centre() {
    let frame = placed(0.0, 0.0, 100.0, 100.0);
    // Half out, its centre on the edge, then one unit past it.
    assert!(takes(&frame, &placed(90.0, 40.0, 110.0, 60.0), RECT));
    assert!(!takes(&frame, &placed(91.0, 40.0, 111.0, 60.0), RECT));

    let turned = Placed {
        turn: Radians::new(std::f64::consts::FRAC_PI_4),
        ..frame
    };
    let corner = placed(0.0, 0.0, 10.0, 10.0);
    let above = placed(45.0, -15.0, 55.0, -5.0);
    assert!(takes(&frame, &corner, RECT) && !takes(&turned, &corner, RECT));
    assert!(!takes(&frame, &above, RECT) && takes(&turned, &above, RECT));
}

/// `TOILE-340`, `TOILE-350`: a frame is taken only whole, and nothing
/// that covers the frame on every side is taken. An element of the very size of the frame is.
#[test]
fn a_frame_takes_a_frame_whole_and_no_backdrop() {
    let frame = placed(0.0, 0.0, 100.0, 100.0);
    let within = placed(10.0, 10.0, 100.0, 60.0);
    let across = placed(20.0, 10.0, 110.0, 60.0);
    assert!(takes(&frame, &within, ElementKind::Frame));
    assert!(!takes(&frame, &across, ElementKind::Frame));
    assert!(takes(&frame, &across, RECT), "a shape goes by its centre");

    assert!(!takes(&frame, &placed(-10.0, -10.0, 110.0, 110.0), RECT));
    assert!(
        takes(&frame, &frame, RECT),
        "a background of the frame's size"
    );
    assert!(
        takes(&frame, &placed(-10.0, 40.0, 110.0, 60.0), RECT),
        "a banner wider than the frame"
    );
}
