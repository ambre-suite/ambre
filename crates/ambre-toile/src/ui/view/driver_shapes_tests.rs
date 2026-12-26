//! The shape tool, from the press to the board.

use super::*;
use crate::message::{DrawnShape, FlowShape, ROUNDED_CORNER};
use crate::ui::menu;
use ambre_core::StoredBoard;

/// Run what the last gesture sent, and paint once.
fn settle(wired: &mut Wired) {
    wired.pump();
    wired.rig.frame();
    wired.pump();
}

/// The nine shapes of the picker.
const SHAPES: [DrawnShape; 9] = [
    DrawnShape::Rectangle,
    DrawnShape::Rounded,
    DrawnShape::Ellipse,
    DrawnShape::Triangle,
    DrawnShape::Flow(FlowShape::Diamond),
    DrawnShape::Flow(FlowShape::Parallelogram),
    DrawnShape::Flow(FlowShape::Cylinder),
    DrawnShape::Flow(FlowShape::Hexagon),
    DrawnShape::Line,
];

/// The one selected element, as the board shows it.
fn selected(wired: &Wired) -> crate::message::DisplayElement {
    let [id] = wired.rig.view.selection.as_slice() else {
        panic!("one shape, not {:?}", wired.rig.view.selection);
    };
    let found = wired
        .rig
        .view
        .display
        .nodes
        .iter()
        .find_map(|node| match node {
            DisplayNode::Element(e) if e.id == *id => Some(e.clone()),
            _ => None,
        });
    found.expect("the shape is on screen")
}

/// `TOILE-UI-554`, `TOILE-UI-555`: a drag draws each of the nine shapes where
/// the user drags, selects it and gives the board back to Select. A rounded
/// rectangle alone has a corner. The deletion takes the shape off.
#[test]
fn a_drag_draws_each_shape_and_selects_it() {
    for shape in SHAPES {
        let mut wired = Wired::selecting(0);
        let count = wired.rig.view.display.nodes.len();
        wired.rig.view.set_tool(Tool::Shape(shape));
        wired.rig.marquee((-40.0, -240.0), (100.0, -140.0));
        settle(&mut wired);
        let drawn = selected(&wired);
        assert_eq!(drawn.kind, ElementKind::Shape(shape.kind()));
        assert_eq!(wired.rig.view.machine.tool(), Tool::Select);
        let line = shape == DrawnShape::Line;
        if line {
            assert!((drawn.bounds.width() - 140f64.hypot(100.0)).abs() < 1.0);
            assert_eq!(drawn.bounds.height(), 0.0);
        } else {
            assert!((drawn.bounds.area() - 14_000.0).abs() < 1.0, "{shape:?}");
        }
        let corner = drawn.style.corner;
        match shape {
            DrawnShape::Rectangle => assert_eq!(corner, Px::<StoredBoard>::ZERO),
            DrawnShape::Rounded => assert_eq!(corner, ROUNDED_CORNER),
            _ => {}
        }
        wired.rig.view.apply_menu_command(menu::DELETE);
        settle(&mut wired);
        assert_eq!(wired.rig.view.display.nodes.len(), count, "{shape:?}");
    }
}

/// `TOILE-UI-554`: a line drawn down and to the left lies there. A click on it
/// selects it, and a click beside it, inside the box it spans, does not.
#[test]
fn a_line_lies_where_it_was_drawn_and_answers_a_click() {
    let mut wired = Wired::selecting(0);
    wired.rig.view.set_tool(Tool::Shape(DrawnShape::Line));
    wired.rig.marquee((120.0, -260.0), (-40.0, -140.0));
    settle(&mut wired);
    let line = wired.rig.view.selection.clone();
    wired.rig.click(200.0, -100.0);
    settle(&mut wired);
    assert!(wired.rig.view.selection.is_empty());
    wired.rig.click(40.0, -200.0);
    settle(&mut wired);
    assert_eq!(wired.rig.view.selection, line, "its middle");
    wired.rig.click(200.0, -100.0);
    wired.rig.click(-20.0, -240.0);
    settle(&mut wired);
    assert!(wired.rig.view.selection.is_empty(), "beside the line");
}

/// `TOILE-UI-555`: one drawing is one undo step, its corner and its turn
/// included, and the redo brings the same shape back.
#[test]
fn a_drawn_shape_is_one_undo_step() {
    for shape in [DrawnShape::Rounded, DrawnShape::Line] {
        let mut wired = Wired::selecting(0);
        wired.rig.view.set_tool(Tool::Shape(shape));
        wired.rig.marquee((-40.0, -240.0), (100.0, -140.0));
        settle(&mut wired);
        let nodes = |w: &Wired| w.state.debug_viewport().nodes;
        let after = nodes(&wired);
        wired.state.handle_command(ToileCommand::Undo);
        assert_eq!(nodes(&wired).len() + 1, after.len(), "{shape:?}");
        wired.state.handle_command(ToileCommand::Redo);
        assert_eq!(format!("{:?}", nodes(&wired)), format!("{after:?}"));
    }
}
