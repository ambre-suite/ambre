//! A press that trembles is a click, and a drag is a drag, at every zoom.

use super::*;

/// The zooms a user presses at: a board seen whole, as it opens, and close.
const ZOOMS: [f64; 3] = [0.1, 1.0, 8.0];

/// A board at `zoom` whose three rectangles are in place, the first
/// `selected` of them selected, with the first at the centre of the canvas.
fn at_zoom(zoom: f64, selected: usize) -> Wired {
    let mut wired = Wired::selecting(selected);
    let cam = &mut wired.rig.view.cam;
    cam.zoom = ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(zoom);
    wired.rig.view.queue_viewport();
    wired.settle();
    wired
}

/// Press at `from`, move by `by` screen pixels, and release there.
fn drag_by(rig: &mut Rig, from: (f64, f64), by: (f64, f64), mods: Flags<ModifierKeys>) {
    let to = (from.0 + by.0, from.1 + by.1);
    rig.press_with(from, mods);
    rig.input(InputEvent::PointerMove {
        at: pointer(to.0, to.1),
    });
    rig.release(to);
}

/// `TOILE-UI-547`: a press on an element, on a handle or with a creation tool
/// that travels three pixels does what a still press does.
#[test]
fn a_press_that_trembles_is_a_click() {
    for zoom in ZOOMS {
        for selected in [0, 1] {
            // The outline of the first rectangle, away from its handles.
            let mut wired = at_zoom(zoom, selected);
            let at = wired.rig.screen(25.0, 0.0);
            drag_by(&mut wired.rig, at, (2.0, 2.0), ModifierKeys::NONE);
            assert!(!wired.pump(), "a click moved the element at {zoom}");
        }
        // The corner handle.
        let mut wired = at_zoom(zoom, 1);
        let at = wired.rig.screen(100.0, 80.0);
        drag_by(&mut wired.rig, at, (2.0, 2.0), ModifierKeys::NONE);
        assert!(!wired.pump(), "a click resized the element at {zoom}");

        // A shape: the default size, as a still press gives.
        let mut rig = Rig::with_stickies(&[]);
        rig.view.cam.zoom =
            ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(zoom);
        rig.view
            .set_tool(Tool::Shape(crate::message::DrawnShape::Rectangle));
        drag_by(&mut rig, (300.0, 200.0), (2.0, 2.0), ModifierKeys::NONE);
        assert_eq!(
            created(&mut rig),
            kurbo::Size::new(120.0, 80.0),
            "at {zoom}"
        );
    }
}

/// `TOILE-UI-547`: past the tremble, the gesture follows the pointer from
/// where it was pressed, at every zoom.
#[test]
fn a_drag_past_the_tremble_follows_the_pointer_from_the_press() {
    for zoom in ZOOMS {
        let mut wired = at_zoom(zoom, 0);
        let at = wired.rig.screen(25.0, 0.0);
        drag_by(&mut wired.rig, at, (10.0, 0.0), ModifierKeys::NONE);
        let sent = wired.rig.sent();
        let moved = sent.iter().find_map(|c| match c {
            ToileCommand::MoveElements { delta, .. } => Some(delta.x * zoom),
            _ => None,
        });
        assert!(moved.is_some_and(|x| (x - 10.0).abs() < 1e-6), "{moved:?}");

        let mut rig = Rig::with_stickies(&[]);
        rig.view.cam.zoom =
            ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(zoom);
        rig.view
            .set_tool(Tool::Shape(crate::message::DrawnShape::Rectangle));
        drag_by(&mut rig, (300.0, 200.0), (20.0, 16.0), ModifierKeys::NONE);
        let size = created(&mut rig);
        assert!(
            (size.width * zoom - 20.0).abs() < 1e-6 && (size.height * zoom - 16.0).abs() < 1e-6,
            "{size:?} at {zoom}"
        );
    }
}

/// `TOILE-UI-547`: a trembling `Shift` click takes the element out, and moves
/// nothing.
#[test]
fn a_trembling_shift_click_takes_the_element_out() {
    let mut wired = at_zoom(1.0, 2);
    let at = wired.rig.screen(25.0, 0.0);
    drag_by(&mut wired.rig, at, (1.0, 1.0), ModifierKeys::SHIFT);
    assert!(!wired.pump(), "the click moved the selection");
    assert_eq!(wired.rig.view.selection.len(), 1);
}

/// `TOILE-UI-547`: a finger trembles more than a mouse. Seven pixels stay a
/// tap, which moves nothing, and a longer way drags.
#[test]
fn a_trembling_finger_moves_nothing() {
    for (travel, moves) in [(7.0, false), (12.0, true)] {
        let mut wired = at_zoom(1.0, 0);
        let (x, y) = wired.rig.screen(25.0, 0.0);
        let now = Instant::<PageLoad>::new(0.0);
        let _ = wired.rig.view.touch_down(pointer(x, y), now);
        let _ = wired.rig.view.touch_move(pointer(x + travel, y), now);
        let _ = wired.rig.view.touch_up(pointer(x + travel, y), now);
        assert_eq!(wired.pump(), moves, "after {travel} pixels");
        assert_eq!(wired.rig.view.selection.len(), 1);
    }
}

/// The size of the one element the rig asked for.
fn created(rig: &mut Rig) -> kurbo::Size {
    let sent = rig.sent();
    let sizes: Vec<_> = sent
        .iter()
        .filter_map(|c| match c {
            ToileCommand::DrawShape { area, .. } => Some(area.rect.size()),
            _ => None,
        })
        .collect();
    let [size] = sizes[..] else {
        panic!("not one creation: {sent:?}");
    };
    size
}
