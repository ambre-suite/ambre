use super::*;
use crate::message::ShapeKind;

const RECT: ElementKind = ElementKind::Shape(ShapeKind::Rect);

fn placed(x0: f64, y0: f64, x1: f64, y1: f64) -> Placed {
    Placed {
        bounds: Rect::new(x0, y0, x1, y1),
        turn: Radians::ZERO,
    }
}

/// `TOILE-339`: the centre decides, the edge of the frame included. A turned
/// frame takes what its turned box holds.
#[test]
fn a_frame_takes_an_element_by_its_centre() {
    let frame = placed(0.0, 0.0, 100.0, 100.0);
    // Half out, its centre on the edge, then one unit past it.
    assert!(frame.takes(&placed(90.0, 40.0, 110.0, 60.0), RECT));
    assert!(!frame.takes(&placed(91.0, 40.0, 111.0, 60.0), RECT));

    let turned = Placed {
        turn: Radians::new(std::f64::consts::FRAC_PI_4),
        ..frame
    };
    let corner = placed(0.0, 0.0, 10.0, 10.0);
    let above = placed(45.0, -15.0, 55.0, -5.0);
    assert!(frame.takes(&corner, RECT) && !turned.takes(&corner, RECT));
    assert!(!frame.takes(&above, RECT) && turned.takes(&above, RECT));
}

/// `TOILE-340`, `TOILE-350`: a frame is taken only whole, and nothing that covers the frame
/// on every side is taken. An element of the very size of the frame is.
#[test]
fn a_frame_takes_a_frame_whole_and_no_backdrop() {
    let frame = placed(0.0, 0.0, 100.0, 100.0);
    let within = placed(10.0, 10.0, 100.0, 60.0);
    let across = placed(20.0, 10.0, 110.0, 60.0);
    assert!(frame.takes(&within, ElementKind::Frame));
    assert!(!frame.takes(&across, ElementKind::Frame));
    assert!(frame.takes(&across, RECT), "a shape goes by its centre");

    assert!(!frame.takes(&placed(-10.0, -10.0, 110.0, 110.0), RECT));
    assert!(
        frame.takes(&frame, RECT),
        "a background of the frame's size"
    );
    assert!(
        frame.takes(&placed(-10.0, 40.0, 110.0, 60.0), RECT),
        "a banner wider than the frame"
    );
}
