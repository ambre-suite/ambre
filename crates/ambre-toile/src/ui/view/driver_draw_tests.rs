//! The pencil and the pen, driven through the view as a hand drives them.

use super::*;
use crate::message::InitContent;
use kurbo::PathSeg;

/// The strokes and the paths the view sent since the last call.
fn drawn(rig: &mut Rig) -> Vec<ToileCommand> {
    let mut sent = rig.sent();
    sent.retain(|c| {
        matches!(
            c,
            ToileCommand::CommitStroke { .. } | ToileCommand::CreateElement { .. }
        )
    });
    sent
}

/// A press at a world point, a move to each next one, and no release.
fn draw_to(rig: &mut Rig, points: &[(f64, f64)]) {
    for (i, &(x, y)) in points.iter().enumerate() {
        let (x, y) = rig.screen(x, y);
        match i {
            0 => rig.press((x, y)),
            _ => {
                rig.input(InputEvent::PointerMove { at: pointer(x, y) });
            }
        }
    }
}

/// A double-click as a browser sends it: two clicks, then the event.
fn double_press(rig: &mut Rig, x: f64, y: f64) {
    rig.click(x, y);
    rig.click(x, y);
    rig.double_click(x, y);
}

/// The spans of the one path the view sent.
fn path(rig: &mut Rig) -> Vec<PathSeg> {
    let sent = drawn(rig);
    let [
        ToileCommand::CreateElement {
            content: InitContent::Path(path),
            ..
        },
    ] = &sent[..]
    else {
        panic!("not one path: {sent:?}");
    };
    path.segments().collect()
}

/// `TOILE-040`, `TOILE-105`: nothing leaves while the pointer is down. The
/// release sends one stroke with a sample for each point.
#[test]
fn a_release_commits_the_stroke_once() {
    let mut rig = Rig::new();
    rig.view.set_tool(Tool::Draw);
    draw_to(&mut rig, &[(0.0, 0.0), (20.0, 10.0), (40.0, 30.0)]);
    assert!(drawn(&mut rig).is_empty(), "a stroke in flight");
    let end = rig.screen(60.0, 30.0);
    rig.release(end);
    let sent = drawn(&mut rig);
    let [ToileCommand::CommitStroke { points, .. }] = &sent[..] else {
        panic!("not one stroke: {sent:?}");
    };
    assert!(points.len() >= 3, "{points:?}");
}

/// `TOILE-108`, `TOILE-UI-105`: `Escape` and another tool each drop what is
/// being drawn, and the release after them writes nothing.
#[test]
fn escape_and_another_tool_drop_the_drawing() {
    let escape = |rig: &mut Rig| {
        rig.key(Key::Escape, ModifierKeys::NONE);
    };
    // The page arms the tool of a key, and hands it to the view.
    let switch = |rig: &mut Rig| rig.view.set_tool(Tool::Hand);
    for tool in [Tool::Draw, Tool::Pen] {
        for (way, leave) in [
            ("Escape", &escape as &dyn Fn(&mut Rig)),
            ("another tool", &switch),
        ] {
            let mut rig = Rig::new();
            rig.view.set_tool(tool);
            if tool == Tool::Pen {
                rig.click(0.0, 0.0);
            }
            draw_to(&mut rig, &[(80.0, 0.0), (90.0, 30.0)]);
            leave(&mut rig);
            let end = rig.screen(90.0, 30.0);
            rig.release(end);
            double_press(&mut rig, 200.0, 200.0);
            let sent = drawn(&mut rig);
            assert!(sent.is_empty(), "{tool:?} left by {way}: {sent:?}");
        }
    }
}

/// `TOILE-UI-103`, `TOILE-UI-102`, `TOILE-UI-057`: a click places a node and
/// writes nothing. A double-click ends the path at its own point, with
/// straight spans and no span of no length.
#[test]
fn clicks_then_a_double_click_make_one_straight_path() {
    let mut rig = Rig::new();
    rig.view.set_tool(Tool::Pen);
    rig.click(0.0, 0.0);
    rig.click(80.0, 0.0);
    assert!(drawn(&mut rig).is_empty(), "a node placed writes nothing");
    double_press(&mut rig, 80.0, 60.0);
    let spans = path(&mut rig);
    assert_eq!(spans.len(), 2, "{spans:?}");
    assert!(
        spans.iter().all(|s| matches!(s, PathSeg::Line(_))),
        "{spans:?}"
    );
}

/// `TOILE-UI-058`: a node dragged out bends its span.
#[test]
fn a_node_dragged_out_makes_a_curve() {
    let mut rig = Rig::new();
    rig.view.set_tool(Tool::Pen);
    drag(&mut rig, (0.0, 0.0), (20.0, -30.0));
    double_press(&mut rig, 100.0, 0.0);
    let spans = path(&mut rig);
    assert!(matches!(spans[..], [PathSeg::Cubic(_)]), "{spans:?}");
}
