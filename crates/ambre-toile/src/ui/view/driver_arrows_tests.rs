//! The arrows from the real press, key or menu entry to the board, and back.

use super::*;
use crate::message::{Cap, PathType};
use crate::ui::arrow::{HEAD_END, HEAD_START, LINE_CURVED, LINE_ELBOW, LINE_STRAIGHT};
use crate::ui::menu;
use crate::ui::panel::PanelKind;

/// A board of two shapes joined by an arrow, drawn with the tool and settled.
fn joined(pick: ArrowPick) -> Wired {
    let mut wired = Wired::selecting(0);
    draw(&mut wired, pick, (50.0, 40.0), (250.0, 90.0));
    wired
}

/// Draw one arrow with the tool, from one board point to another.
fn draw(wired: &mut Wired, pick: ArrowPick, from: (f64, f64), to: (f64, f64)) {
    wired.rig.view.set_tool(Tool::Connector(pick));
    drag(&mut wired.rig, from, to);
    wired.settle();
}

/// The arrows the board shows.
fn arrows(wired: &Wired) -> Vec<DisplayConnector> {
    let nodes = &wired.rig.view.display.nodes;
    nodes
        .iter()
        .filter_map(|node| match node {
            DisplayNode::Connector(c) => Some(c.clone()),
            DisplayNode::Element(_) => None,
        })
        .collect()
}

fn lone(wired: &Wired) -> DisplayConnector {
    match arrows(wired).as_slice() {
        [arrow] => arrow.clone(),
        other => panic!("one arrow, not {}", other.len()),
    }
}

/// `TOILE-UI-558`: the arrow a drag draws is the selection, and the tool is
/// Select again. Delete takes it off.
#[test]
fn an_arrow_just_drawn_is_selected_and_the_tool_goes_back() {
    let mut wired = joined(ArrowPick::LastUsed);
    let drawn = lone(&wired);
    assert_eq!(wired.rig.view.arrows, [drawn.id]);
    assert!(wired.rig.view.selection.is_empty());
    assert_eq!(wired.rig.view.machine.tool(), Tool::Select);
    wired.rig.key(Key::Delete, ModifierKeys::NONE);
    wired.settle();
    assert!(arrows(&wired).is_empty());
}

/// `TOILE-UI-558`: a press between the drawing and the answer keeps its own
/// selection.
#[test]
fn a_press_after_the_drawing_keeps_its_selection() {
    let mut wired = Wired::selecting(0);
    let view = &mut wired.rig.view;
    view.set_tool(Tool::Connector(ArrowPick::LastUsed));
    drag(&mut wired.rig, (50.0, 40.0), (250.0, 90.0));
    let empty = wired.rig.screen(50.0, 200.0);
    wired.rig.press(empty);
    wired.rig.release(empty);
    wired.settle();
    assert_eq!(arrows(&wired).len(), 1);
    assert!(wired.rig.view.arrows.is_empty());
}

/// `TOILE-UI-558`: the tool draws the kind last picked, until another is.
#[test]
fn the_next_arrow_takes_the_kind_last_picked() {
    let mut wired = joined(ArrowPick::Kind(PathType::Curved));
    assert_eq!(lone(&wired).path_type, PathType::Curved);
    draw(&mut wired, ArrowPick::LastUsed, (250.0, 90.0), (50.0, 40.0));
    let kinds: Vec<_> = arrows(&wired).iter().map(|a| a.path_type).collect();
    assert_eq!(kinds, [PathType::Curved, PathType::Curved]);
}

/// `TOILE-UI-557`: the drag shows the line and the dots of the element under
/// it, and the release writes the line it showed, the centre included.
#[test]
fn a_drag_shows_the_line_its_release_writes() {
    let mut wired = Wired::selecting(0);
    wired
        .rig
        .view
        .set_tool(Tool::Connector(ArrowPick::Kind(PathType::Elbow)));
    let from = wired.rig.screen(98.0, 40.0);
    let to = wired.rig.screen(250.0, 90.0);
    wired.rig.press(from);
    wired.rig.input(InputEvent::PointerMove {
        at: pointer(to.0, to.1),
    });
    let Some(Preview::Connector(shown)) = wired.rig.view.preview.clone() else {
        panic!("the drag shows no arrow: {:?}", wired.rig.view.preview);
    };
    let dots = shown
        .over
        .expect("the shape under the pointer shows its dots");
    assert!(dots.lands.distance(Point::new(250.0, 90.0)) < 1e-6);
    wired.rig.release(to);
    wired.settle();
    let written = lone(&wired).path;
    assert_eq!(written.elements().len(), shown.line.elements().len());
    for (a, b) in written.segments().zip(shown.line.segments()) {
        use kurbo::ParamCurve as _;
        assert!(a.end().distance(b.end()) < 1e-6, "{a:?} {b:?}");
    }
}

/// `TOILE-UI-557`: a handle dropped on a shape lands where the drag showed it.
#[test]
fn a_handle_dropped_on_the_edge_holds_that_point() {
    let mut wired = joined(ArrowPick::Kind(PathType::Straight));
    // The far end sits on the centre of the second shape.
    drag(&mut wired.rig, (250.0, 90.0), (225.0, 52.0));
    wired.settle();
    let (_, end) = crate::ui::arrow::endpoints(&lone(&wired).path).expect("a line");
    assert!(end.distance(Point::new(225.0, 50.0)) < 0.1, "{end:?}");
}

/// `TOILE-UI-559`: each kind and each arrowhead from its control, and back.
#[test]
fn the_controls_of_a_line_change_it_and_change_it_back() {
    let mut wired = joined(ArrowPick::LastUsed);
    let mut press = |id| {
        wired.rig.view.apply_menu_command(id);
        wired.settle();
        let arrow = lone(&wired);
        (arrow.path_type, arrow.arrows.start, arrow.arrows.end)
    };
    use PathType::{Curved, Elbow, Straight};
    assert_eq!(press(LINE_ELBOW), (Elbow, Cap::Plain, Cap::Arrow));
    assert_eq!(press(LINE_CURVED), (Curved, Cap::Plain, Cap::Arrow));
    assert_eq!(press(LINE_STRAIGHT), (Straight, Cap::Plain, Cap::Arrow));
    assert_eq!(press(HEAD_START), (Straight, Cap::Arrow, Cap::Arrow));
    assert_eq!(press(HEAD_START), (Straight, Cap::Plain, Cap::Arrow));
    assert_eq!(press(HEAD_END), (Straight, Cap::Plain, Cap::Plain));
    assert_eq!(press(HEAD_END), (Straight, Cap::Plain, Cap::Arrow));
}

/// `TOILE-UI-559`: with no arrow selected, the entry says so and writes
/// nothing.
#[test]
fn a_line_entry_with_no_arrow_says_so() {
    let mut wired = joined(ArrowPick::LastUsed);
    wired.rig.view.arrows.clear();
    wired.rig.view.apply_menu_command(LINE_CURVED);
    assert!(!wired.pump(), "it wrote");
    assert_eq!(lone(&wired).path_type, PathType::Straight);
}

/// `TOILE-UI-560`: a right-click on an arrow selects it and opens its menu,
/// which marks the kind and the heads it holds.
#[test]
fn a_right_click_on_an_arrow_opens_the_menu_of_its_line() {
    let mut wired = joined(ArrowPick::LastUsed);
    wired.rig.view.arrows.clear();
    let id = lone(&wired).id;
    // Half-way between the two shapes, over the line alone.
    right_click(&mut wired.rig, 150.0, 65.0);
    assert_eq!(wired.rig.view.arrows, [id]);
    let scope = wired.rig.view.menu_scope();
    let rows: Vec<_> = menu::context_menu_ids(&scope)
        .into_iter()
        .flatten()
        .collect();
    for row in [
        LINE_STRAIGHT,
        LINE_ELBOW,
        HEAD_START,
        menu::EDIT_TEXT,
        menu::DELETE,
    ] {
        assert!(rows.contains(&row), "{row:?} is missing");
    }
    let look = scope.wire.expect("the look of the arrow");
    assert!(look.holds(LINE_STRAIGHT) && !look.holds(LINE_CURVED));
    assert!(look.holds(HEAD_END) && !look.holds(HEAD_START));
}

/// `TOILE-UI-560`: a locked element under an arrow is its background, so the
/// right-click selects the arrow. Beside the line it selects the background.
#[test]
fn a_right_click_on_an_arrow_over_a_locked_background_selects_the_arrow() {
    let mut wired = joined(ArrowPick::LastUsed);
    let id = lone(&wired).id;
    wired
        .rig
        .view
        .set_tool(Tool::Shape(crate::message::DrawnShape::Rectangle));
    drag(&mut wired.rig, (120.0, 45.0), (180.0, 95.0));
    wired.settle();
    let ground = wired.rig.view.selection.clone();
    assert_eq!(ground.len(), 1);
    wired.rig.view.apply_menu_command(menu::LOCK);
    wired.settle();
    wired.rig.view.selection.clear();

    right_click(&mut wired.rig, 150.0, 65.0);
    assert_eq!(wired.rig.view.arrows, [id]);
    assert!(wired.rig.view.selection.is_empty());

    right_click(&mut wired.rig, 125.0, 90.0);
    assert_eq!(wired.rig.view.selection, ground);
    assert!(wired.rig.view.arrows.is_empty());
}

/// `TOILE-UI-561`: Enter and the Text entry open the caption of the selected
/// arrow.
#[test]
fn enter_and_the_text_entry_open_the_caption() {
    let mut wired = joined(ArrowPick::LastUsed);
    let id = lone(&wired).id;
    let target = |wired: &Wired| {
        let editor = wired.rig.view.editor.as_ref()?;
        editor.target().connector().cloned()
    };
    wired.rig.key(Key::Enter, ModifierKeys::NONE);
    assert_eq!(target(&wired), Some(id.clone()));
    wired.rig.key(Key::Escape, ModifierKeys::NONE);
    wired.rig.paint();
    assert_eq!(target(&wired), None);
    wired.rig.view.arrows = vec![id.clone()];
    wired.rig.view.apply_menu_command(menu::EDIT_TEXT);
    assert_eq!(target(&wired), Some(id));
}

/// `TOILE-UI-559`: the bar stands above the line of the selected arrows, and
/// its entries are the ones the panel declares.
#[test]
fn a_bar_stands_above_the_selected_arrow() {
    let wired = joined(ArrowPick::LastUsed);
    let bar = wired
        .rig
        .view
        .float_bar_at(ambre_core::Point::new(Px::ZERO, Px::ZERO))
        .expect("a bar over the arrow");
    let line = kurbo::Shape::bounding_box(&lone(&wired).path);
    let (x, _) = wired.rig.screen(line.center().x, line.y0);
    assert!(
        (f64::from(bar.at.x.get()) - x).abs() < 1.0,
        "{:?} {x}",
        bar.at
    );
    assert!(!PanelKind::Connector.bar().is_empty());
}
