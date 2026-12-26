//! The frame tool and the New slide entry, from the press to the board.

use super::*;
use crate::ui::menu;
use crate::ui::menu_bar::NEW_SLIDE;

/// Run what the last gesture sent, and paint once.
fn settle(wired: &mut Wired) {
    wired.pump();
    wired.rig.frame();
    wired.pump();
}

/// The frames of the board, with their boxes.
fn frames(wired: &Wired) -> Vec<(Id<Element>, Rect)> {
    let nodes = &wired.rig.view.display.nodes;
    nodes
        .iter()
        .filter_map(|node| match node {
            DisplayNode::Element(e) if e.kind == ElementKind::Frame => {
                Some((e.id.clone(), e.bounds))
            }
            _ => None,
        })
        .collect()
}

/// `TOILE-UI-549`: a drag with the frame tool draws a frame there, selects it
/// and gives the board back to Select. The deletion of the frame takes it off.
#[test]
fn a_drag_with_the_frame_tool_draws_one_frame() {
    let mut wired = Wired::selecting(0);
    wired.rig.view.set_tool(Tool::Frame);
    let from = wired.rig.screen(-40.0, -40.0);
    let to = wired.rig.screen(140.0, 160.0);
    wired.rig.press(from);
    wired.rig.input(InputEvent::PointerMove {
        at: pointer(to.0, to.1),
    });
    let Some(Preview::Frame(shown)) = wired.rig.view.preview.clone() else {
        panic!("the drag shows no frame: {:?}", wired.rig.view.preview);
    };
    wired.rig.release(to);
    settle(&mut wired);

    let drawn = frames(&wired);
    let [(id, bounds)] = drawn.as_slice() else {
        panic!("one frame, not {drawn:?}");
    };
    assert!((bounds.area() - shown.area()).abs() < 1.0, "{bounds:?}");
    assert_eq!(wired.rig.view.selection, std::slice::from_ref(id));
    assert_eq!(wired.rig.view.machine.tool(), Tool::Select);
    // It took the first shape, which lies wholly inside.
    let nodes = &wired.rig.view.display.nodes;
    let held = nodes
        .iter()
        .filter(|node| matches!(node, DisplayNode::Element(e) if e.frame.is_some()));
    assert_eq!(held.count(), 1);

    wired.rig.view.apply_menu_command(menu::DELETE);
    settle(&mut wired);
    assert!(frames(&wired).is_empty());
}

/// `TOILE-UI-550`: a plain click places a frame of the size of the last slide,
/// centred on the click.
#[test]
fn a_click_with_the_frame_tool_centres_a_frame() {
    let mut wired = Wired::selecting(0);
    wired.rig.view.set_tool(Tool::Frame);
    wired.rig.marquee((-40.0, -240.0), (160.0, -140.0));
    settle(&mut wired);
    let first = frames(&wired)[0].1;
    wired.rig.view.set_tool(Tool::Frame);
    wired.rig.click(200.0, 200.0);
    settle(&mut wired);
    let second = wired.rig.view.selection.clone();
    let bounds = frames(&wired)
        .into_iter()
        .find(|(id, _)| [id.clone()] == *second)
        .expect("the new frame is selected")
        .1;
    assert!((bounds.width() - first.width()).abs() < 1e-6);
    assert!((bounds.height() - first.height()).abs() < 1e-6);
    // A snapping board moves the corner by half a step at most.
    assert!(bounds.center().distance(Point::new(200.0, 200.0)) < 30.0);
}

/// `TOILE-UI-551`: New slide adds one after the slide that holds the
/// selection, selects it, and brings it to the middle at the same zoom.
#[test]
fn new_slide_follows_the_selected_one() {
    let mut wired = Wired::selecting(0);
    wired.rig.view.apply_menu_command(NEW_SLIDE);
    settle(&mut wired);
    let first = wired.rig.view.selection.clone();
    assert_eq!(frames(&wired).len(), 1);
    let zoom = wired.rig.view.cam.zoom;
    wired.rig.view.apply_menu_command(NEW_SLIDE);
    settle(&mut wired);
    let second = wired.rig.view.selection.clone();
    assert_ne!(first, second);
    let shown = frames(&wired);
    let new = shown.iter().find(|(id, _)| [id.clone()] == *second);
    let centre = new.expect("the new slide is on screen").1.center();
    assert_eq!(wired.rig.view.cam.center, centre);
    assert_eq!(wired.rig.view.cam.zoom, zoom);
    wired.rig.view.selection = first.clone();
    wired.rig.view.apply_menu_command(NEW_SLIDE);
    settle(&mut wired);
    let between = wired.rig.view.selection.clone();
    let show: Vec<_> = wired
        .state
        .slide_order()
        .into_iter()
        .map(Id::<Element>::from)
        .collect();
    assert_eq!(show, [first, between, second].concat());
}

/// `TOILE-UI-553`: a show plays the slides and adds none.
#[test]
fn a_show_adds_no_slide() {
    let mut wired = Wired::selecting(0);
    wired.rig.view.present = PresentMode::Presenting;
    wired.rig.sent();
    wired.rig.view.apply_menu_command(NEW_SLIDE);
    assert!(wired.rig.sent().is_empty());
}
