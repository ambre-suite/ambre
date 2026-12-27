//! The gestures on an object of the sheet.

use ambre_core::id::{Floating, Id};
use ambre_draw::{Point, Rect};

use super::{FloatingDrag, Grip, ShapeKept};
use crate::ui::renderer::Pane;

const HELD: Rect = Rect::new(100.0, 50.0, 300.0, 150.0);

/// The rectangle after a drag of `grip` by `(dx, dy)`.
fn after(grip: Grip, (dx, dy): (f64, f64), shape: ShapeKept) -> Option<Rect> {
    let from = grip.on(HELD);
    let id = Id::<Floating>::from_text("1_1".to_owned());
    let mut drag = FloatingDrag::new(id, grip, Pane::SCROLLED, from, HELD, shape);
    drag.follow(from + (dx, dy));
    drag.now()
}

/// A press that hardly moves is a click, and a drag that comes back is not.
#[test]
fn a_click_moves_nothing() {
    assert_eq!(after(Grip::BODY, (1.0, 1.0), ShapeKept::Free), None);
    let id = Id::<Floating>::from_text("1_1".to_owned());
    let from = Point::new(150.0, 80.0);
    let mut drag = FloatingDrag::new(id, Grip::BODY, Pane::SCROLLED, from, HELD, ShapeKept::Free);
    drag.follow(from + (40.0, 0.0));
    drag.follow(from);
    assert_eq!(drag.now(), Some(HELD));
}

/// `TRAME-UI-323`: a move keeps the size and stops at the first cell.
#[test]
fn a_move_keeps_the_size() {
    let moved = after(Grip::BODY, (-500.0, 20.0), ShapeKept::Free);
    assert_eq!(moved, Some(Rect::new(0.0, 70.0, 200.0, 170.0)));
    // With Shift it keeps its row, or its column.
    let level = after(Grip::BODY, (30.0, 20.0), ShapeKept::Kept);
    assert_eq!(level, Some(Rect::new(130.0, 50.0, 330.0, 150.0)));
}

/// `TRAME-UI-324`: a handle moves its own edges, and the others stay.
#[test]
fn a_handle_moves_its_own_edges() {
    let [corner, top, _, right, foot, ..] = Grip::HANDLES;
    for (grip, expected) in [
        (corner, Rect::new(110.0, 70.0, 300.0, 150.0)),
        (top, Rect::new(100.0, 70.0, 300.0, 150.0)),
        (right, Rect::new(100.0, 50.0, 310.0, 150.0)),
        (foot, Rect::new(100.0, 50.0, 310.0, 170.0)),
    ] {
        let now = after(grip, (10.0, 20.0), ShapeKept::Free);
        assert_eq!(now, Some(expected), "{grip:?}");
    }
    // Pulled past its other edge, it stops at the smallest side.
    let small = after(foot, (-900.0, -900.0), ShapeKept::Free).expect("a resize");
    assert_eq!(small, Rect::new(100.0, 50.0, 124.0, 74.0));
}

/// `TRAME-UI-324`: Shift keeps the shape, and the far corner stays.
#[test]
fn a_corner_with_shift_keeps_the_shape() {
    let [first, _, _, _, last, ..] = Grip::HANDLES;
    let grown = after(last, (200.0, 10.0), ShapeKept::Kept);
    assert_eq!(grown, Some(Rect::new(100.0, 50.0, 500.0, 250.0)));
    // The sheet ends at its first row: the object grows as far as it may.
    let up = after(first, (-90.0, -90.0), ShapeKept::Kept).expect("a resize");
    assert!((up.width() / up.height() - 2.0).abs() < 1e-9);
    assert!(up.x0 >= 0.0 && up.y0 >= -1e-9);
    assert_eq!((up.x1, up.y1), (300.0, 150.0));
}
