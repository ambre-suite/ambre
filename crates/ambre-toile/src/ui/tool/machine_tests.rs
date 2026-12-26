use super::super::geometry::DoubleClickEdit;
use super::super::geometry::double_click_edit;
use super::super::geometry::drop_missing;
use super::super::geometry::is_group;
use super::super::geometry::resize_rect_rotated;
use super::super::geometry::resolve_group_target;
use super::super::geometry::rotate_handle_point;
use super::super::geometry::selection_bounds;
use super::super::geometry::world_rect_to_screen;
use super::super::geometry::{edge_handle_at, resize_rect, rotate_about};
use super::super::select::PressMode;
use super::super::select::ROTATE_OFFSET;
use super::super::select::SelectOutcome;
use super::*;
use crate::message::{DisplayElement, DisplayGeom, DisplayNode, ElementKind, ElementStyle};
use crate::ui::tool::drawn::CLICK_SHAPE_SIZE;
use crate::ui::tool::geometry::nearest_anchor;
use ambre_core::StoredBoard;
use ambre_draw::{Affine, Vec2};

/// `TOILE-UI-385`: the ids the board lost leave the selection, the others
/// keep their order, and an answer naming none changes nothing.
#[test]
fn a_selection_drops_the_ids_the_board_lost() {
    let id = |s: &str| Id::<Element>::from_text(s.to_owned());
    let mut sel = vec![id("a"), id("b"), id("c")];
    assert!(drop_missing(&mut sel, &[id("b"), id("z")]));
    assert_eq!(sel, vec![id("a"), id("c")]);
    assert!(!drop_missing(&mut sel, &[]));
    assert!(!drop_missing(&mut sel, &[id("z")]));
    assert_eq!(sel, vec![id("a"), id("c")]);
}

fn rect_elem(id: &str, bounds: Rect) -> DisplayNode {
    DisplayNode::Element(DisplayElement {
        id: Id::<Element>::from_text(id.to_owned()),
        kind: ElementKind::Shape(ShapeKind::Rect),
        transform: Affine::IDENTITY,
        bounds,
        locked: crate::message::LockState::Unlocked,
        style: ElementStyle::default(),
        geom: DisplayGeom::Rect(String::new().into()),
        link: None,
        group: None,
        frame: None,
        laid: None,
        placed_by: Default::default(),
    })
}

/// A named frame: the one element whose title is clickable outside its own
/// box (`TOILE-254`).
fn frame_elem(id: &str, bounds: Rect, title: &str) -> DisplayNode {
    DisplayNode::Element(DisplayElement {
        id: Id::<Element>::from_text(id.to_owned()),
        kind: ElementKind::Frame,
        transform: Affine::IDENTITY,
        bounds,
        locked: crate::message::LockState::Unlocked,
        style: ElementStyle::default(),
        geom: DisplayGeom::Frame(title.to_owned()),
        link: None,
        group: None,
        frame: None,
        laid: None,
        placed_by: Default::default(),
    })
}

/// A rectangle that is a member of group `group`.
fn member_elem(id: &str, bounds: Rect, group: &str) -> DisplayNode {
    let DisplayNode::Element(mut e) = rect_elem(id, bounds) else {
        panic!("rect_elem builds an element")
    };
    e.group = Some(Id::<Element>::from_text(group.to_owned()));
    DisplayNode::Element(e)
}

/// A group node (paints nothing): `parent` is its own enclosing group, if any.
fn group_node(id: &str, bounds: Rect, parent: Option<&str>) -> DisplayNode {
    DisplayNode::Element(DisplayElement {
        id: Id::<Element>::from_text(id.to_owned()),
        kind: ElementKind::Group,
        transform: Affine::IDENTITY,
        bounds,
        locked: crate::message::LockState::Unlocked,
        style: ElementStyle::default(),
        geom: DisplayGeom::Group,
        link: None,
        group: parent.map(|p| Id::<Element>::from_text(p.to_owned())),
        frame: None,
        laid: None,
        placed_by: Default::default(),
    })
}

fn viewport(nodes: Vec<DisplayNode>) -> DisplayViewport {
    DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: Px::<Board>::new(20.0),
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Default::default(),
        nodes,
    }
}

#[test]
fn click_on_group_member_selects_top_most_group() {
    // member `m` in group `g`, `g` itself nested in `outer`.
    let disp = viewport(vec![
        member_elem("m", Rect::new(0.0, 0.0, 100.0, 100.0), "g"),
        group_node("g", Rect::new(0.0, 0.0, 100.0, 100.0), Some("outer")),
        group_node("outer", Rect::new(0.0, 0.0, 100.0, 100.0), None),
    ]);
    // No scope: a click resolves to the outermost enclosing group.
    let target = resolve_group_target(Id::<Element>::from_text("m".into()), &disp, None);
    assert_eq!(target, Id::<Element>::from_text("outer".into()));
}

#[test]
fn scoped_click_selects_the_member_inside_the_scope() {
    let disp = viewport(vec![
        member_elem("m", Rect::new(0.0, 0.0, 100.0, 100.0), "g"),
        group_node("g", Rect::new(0.0, 0.0, 100.0, 100.0), Some("outer")),
        group_node("outer", Rect::new(0.0, 0.0, 100.0, 100.0), None),
    ]);
    // Scope = outer: the click peels one level and selects the sub-group `g`.
    let scope = Id::<Element>::from_text("outer".into());
    let target = resolve_group_target(Id::<Element>::from_text("m".into()), &disp, Some(&scope));
    assert_eq!(target, Id::<Element>::from_text("g".into()));
    // Scope = g: the click selects the member itself.
    let scope = Id::<Element>::from_text("g".into());
    let target = resolve_group_target(Id::<Element>::from_text("m".into()), &disp, Some(&scope));
    assert_eq!(target, Id::<Element>::from_text("m".into()));
}

/// `TOILE-UI-398`: a peer wrote `g1` into `g2` and `g2` into `g1`. A click
/// on a member ends, and picks a group of the cycle.
#[test]
fn a_click_into_a_group_cycle_ends() {
    let disp = viewport(vec![
        member_elem("m", Rect::new(0.0, 0.0, 100.0, 100.0), "g1"),
        group_node("g1", Rect::new(0.0, 0.0, 100.0, 100.0), Some("g2")),
        group_node("g2", Rect::new(0.0, 0.0, 100.0, 100.0), Some("g1")),
    ]);
    let target = resolve_group_target(Id::<Element>::from_text("m".into()), &disp, None);
    assert_eq!(target, Id::<Element>::from_text("g2".into()));
    let scope = Id::<Element>::from_text("g1".into());
    let target = resolve_group_target(Id::<Element>::from_text("m".into()), &disp, Some(&scope));
    assert_eq!(target, Id::<Element>::from_text("m".into()));
}

/// `TOILE-306`: a click on the leaf of fifty thousand nested groups picks
/// the top group, and a scoped click the level below the scope. Each step
/// once scanned the whole display and the whole chain.
#[test]
fn a_click_into_a_deep_nesting_picks_the_top_group() {
    let depth = 50_000;
    let unit = Rect::new(0.0, 0.0, 100.0, 100.0);
    let name = |level: usize| format!("g{level}");
    let mut nodes = vec![member_elem("m", unit, &name(0))];
    for level in 0..depth {
        let parent = (level + 1 < depth).then(|| name(level + 1));
        nodes.push(group_node(&name(level), unit, parent.as_deref()));
    }
    let disp = viewport(nodes);
    let leaf = Id::<Element>::from_text("m".into());
    let target = resolve_group_target(leaf.clone(), &disp, None);
    assert_eq!(target, Id::<Element>::from_text(name(depth - 1)));
    let scope = Id::<Element>::from_text(name(10));
    let target = resolve_group_target(leaf, &disp, Some(&scope));
    assert_eq!(target, Id::<Element>::from_text(name(9)));
}

#[test]
fn ungrouped_element_resolves_to_itself() {
    let disp = viewport(vec![rect_elem("a", Rect::new(0.0, 0.0, 100.0, 100.0))]);
    let target = resolve_group_target(Id::<Element>::from_text("a".into()), &disp, None);
    assert_eq!(target, Id::<Element>::from_text("a".into()));
    assert!(!is_group(&Id::<Element>::from_text("a".into()), &disp));
}

#[test]
fn pointer_down_on_a_member_selects_the_group() {
    let disp = viewport(vec![
        member_elem("m", Rect::new(0.0, 0.0, 100.0, 100.0), "g"),
        group_node("g", Rect::new(0.0, 0.0, 100.0, 100.0), None),
    ]);
    let cam = cam();
    let mut tool = SelectTool::new();
    let w = Point::new(50.0, 50.0);
    let out = tool.pointer_down(w, to_screen(&cam, w), &[], &disp, &cam, None);
    match out {
        SelectOutcome::SelectionChanged(ids) => {
            assert_eq!(ids, vec![Id::<Element>::from_text("g".into())]);
        }
        other => panic!("expected the group to be selected, got {other:?}"),
    }
}

/// `TOILE-UI-521`: a group counts as one under `Shift`: a click on one member
/// adds it, and a click on another member takes it out.
#[test]
fn a_shift_click_on_a_member_takes_the_group_as_one() {
    let id = |s: &str| Id::<Element>::from_text(s.into());
    let disp = viewport(vec![
        member_elem("m", Rect::new(0.0, 0.0, 100.0, 100.0), "g"),
        member_elem("n", Rect::new(200.0, 0.0, 300.0, 100.0), "g"),
        group_node("g", Rect::new(0.0, 0.0, 300.0, 100.0), None),
    ]);
    let cam = cam();
    let mut tool = SelectTool::new();
    tool.mode = PressMode::Add;
    let mut click = |x: f64, held: &[Id<Element>]| {
        let w = Point::new(x, 50.0);
        let down = tool.pointer_down(w, to_screen(&cam, w), held, &disp, &cam, None);
        match (down, tool.pointer_up(w, &disp)) {
            (SelectOutcome::SelectionChanged(ids), SelectOutcome::None)
            | (SelectOutcome::None, SelectOutcome::SelectionChanged(ids)) => ids,
            other => panic!("one change per click, got {other:?}"),
        }
    };
    let held = click(50.0, &[id("x")]);
    assert_eq!(held, [id("x"), id("g")]);
    assert_eq!(click(250.0, &held), [id("x")]);
}

// Camera with identity-ish mapping: at zoom 1 and origin-centered, world (0,0)
// maps to screen center. Use a size so screen == world + size/2.
fn cam() -> ViewportTransform {
    ViewportTransform {
        center: Point::ZERO,
        zoom: ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(1.0),
        size: ambre_draw::Size::new(1000.0, 1000.0),
    }
}

fn to_screen(cam: &ViewportTransform, w: Point) -> Point {
    cam.world_to_screen() * w
}

#[test]
fn click_selects_then_drag_emits_move() {
    let disp = viewport(vec![rect_elem("a", Rect::new(0.0, 0.0, 100.0, 100.0))]);
    let cam = cam();
    let mut tool = SelectTool::new();
    let w0 = Point::new(50.0, 50.0);
    let out = tool.pointer_down(w0, to_screen(&cam, w0), &[], &disp, &cam, None);
    assert!(
        matches!(out, SelectOutcome::SelectionChanged(ref ids) if ids == &[Id::<Element>::from_text("a".into())])
    );
    tool.pointer_move(Point::new(70.0, 60.0));
    let up = tool.pointer_up(Point::new(70.0, 60.0), &disp);
    match up {
        SelectOutcome::Command(ToileCommand::MoveElements { ids, delta }) => {
            assert_eq!(ids, vec![Id::<Element>::from_text("a".into())]);
            assert_eq!(delta, Vec2::new(20.0, 10.0));
        }
        other => panic!("expected MoveElements, got {other:?}"),
    }
}

#[test]
fn click_without_movement_emits_no_command() {
    let disp = viewport(vec![rect_elem("a", Rect::new(0.0, 0.0, 100.0, 100.0))]);
    let cam = cam();
    let mut tool = SelectTool::new();
    let w = Point::new(50.0, 50.0);
    tool.pointer_down(w, to_screen(&cam, w), &[], &disp, &cam, None);
    assert!(matches!(tool.pointer_up(w, &disp), SelectOutcome::None));
}

/// `TOILE-254`: a press on a frame's title selects that frame. The title
/// sits outside the frame's box, so the board hit test cannot see it. It
/// is how a user grabs a frame without clicking through what is inside.
#[test]
fn a_press_on_a_frames_title_selects_the_frame() {
    let bounds = Rect::new(0.0, 0.0, 300.0, 300.0);
    let disp = viewport(vec![frame_elem("f", bounds, "Agenda")]);
    let cam = cam();
    let band = super::super::super::render::frame_title_box(
        world_rect_to_screen(bounds, &cam),
        super::super::super::render::FrameTitle::Named("Agenda"),
    )
    .expect("a named frame has a title band");
    let screen = band.center();
    let world = cam.screen_to_world() * screen;
    // The press point is above the frame, so the board holds nothing there.
    let pick = super::super::super::hit::pick_floor(&cam);
    assert!(super::super::super::hit::hit_topmost(&disp.nodes, world, pick).is_none());

    let mut tool = SelectTool::new();
    let out = tool.pointer_down(world, screen, &[], &disp, &cam, None);
    assert!(
        matches!(out, SelectOutcome::SelectionChanged(ref ids) if ids == &[Id::<Element>::from_text("f".into())]),
        "the title did not select its frame: {out:?}"
    );
}

/// `TOILE-261`: a double-click on a frame's title opens the editor on that
/// title, and one inside the frame's box does not.
#[test]
fn a_double_click_on_a_frames_title_edits_that_title() {
    let bounds = Rect::new(0.0, 0.0, 300.0, 300.0);
    let disp = viewport(vec![frame_elem("f", bounds, "Agenda")]);
    let cam = cam();
    let band = super::super::super::render::frame_bands(&disp, &cam)
        .next()
        .expect("a named frame has a band")
        .1;
    assert_eq!(
        double_click_edit(&disp, band.center(), &cam, |_| true),
        Some(DoubleClickEdit::FrameTitle(Id::<Element>::from_text(
            "f".into()
        )))
    );
    let inside = to_screen(&cam, Point::new(150.0, 150.0));
    assert_ne!(
        double_click_edit(&disp, inside, &cam, |_| false),
        Some(DoubleClickEdit::FrameTitle(Id::<Element>::from_text(
            "f".into()
        )))
    );
}

/// `TOILE-253`: a frame nobody named carries a placeholder band, so it can
/// be pressed and named like any other. The board would otherwise offer no
/// way to give a frame its first name.
#[test]
fn an_unnamed_frame_can_still_be_pressed_by_its_band() {
    let bounds = Rect::new(0.0, 0.0, 300.0, 300.0);
    let disp = viewport(vec![frame_elem("f", bounds, "")]);
    let cam = cam();
    let band = super::super::super::render::frame_bands(&disp, &cam)
        .next()
        .expect("an unnamed frame still has a band")
        .1;
    assert_eq!(
        super::super::super::hit::frame_title_at(
            &disp,
            band.center(),
            &cam,
            crate::message::LockState::Unlocked
        ),
        Some(Id::<Element>::from_text("f".into()))
    );
}

#[test]
fn drag_empty_makes_a_marquee_then_selects() {
    let disp = viewport(vec![rect_elem("a", Rect::new(0.0, 0.0, 100.0, 100.0))]);
    let cam = cam();
    let mut tool = SelectTool::new();
    // Press on empty space.
    let w0 = Point::new(-200.0, -200.0);
    let out = tool.pointer_down(w0, to_screen(&cam, w0), &[], &disp, &cam, None);
    assert!(matches!(out, SelectOutcome::None));
    // Drag to enclose element "a".
    let m = tool.pointer_move(Point::new(200.0, 200.0));
    assert!(matches!(m, SelectOutcome::Marquee(_)));
    let up = tool.pointer_up(Point::new(200.0, 200.0), &disp);
    assert!(
        matches!(up, SelectOutcome::SelectionChanged(ref ids) if ids == &[Id::<Element>::from_text("a".into())])
    );
}

/// `TOILE-UI-236`: a marquee resolves a covered member to its top-most group,
/// the target a click on it would return.
#[test]
fn marquee_resolves_a_member_to_its_group() {
    let disp = viewport(vec![
        member_elem("m", Rect::new(0.0, 0.0, 100.0, 100.0), "g"),
        group_node("g", Rect::new(0.0, 0.0, 100.0, 100.0), None),
    ]);
    let cam = cam();
    let mut tool = SelectTool::new();
    let w0 = Point::new(-200.0, -200.0);
    assert!(matches!(
        tool.pointer_down(w0, to_screen(&cam, w0), &[], &disp, &cam, None),
        SelectOutcome::None
    ));
    let _ = tool.pointer_move(Point::new(200.0, 200.0));
    let up = tool.pointer_up(Point::new(200.0, 200.0), &disp);
    assert!(
        matches!(up, SelectOutcome::SelectionChanged(ref ids) if ids == &[Id::<Element>::from_text("g".into())])
    );
}

#[test]
fn drag_corner_handle_emits_resize() {
    let bounds = Rect::new(0.0, 0.0, 100.0, 100.0);
    let disp = viewport(vec![rect_elem("a", bounds)]);
    let cam = cam();
    let mut tool = SelectTool::new();
    let sel = vec![Id::<Element>::from_text("a".into())];
    // Press the SE handle (world corner 100,100 -> its screen position).
    let se_world = Point::new(100.0, 100.0);
    let se_screen = to_screen(&cam, se_world);
    let out = tool.pointer_down(se_world, se_screen, &sel, &disp, &cam, None);
    assert!(matches!(out, SelectOutcome::None));
    assert!(tool.is_dragging());
    // Drag it out to (150,140).
    let up = tool.pointer_up(Point::new(150.0, 140.0), &disp);
    match up {
        SelectOutcome::Command(ToileCommand::ResizeElement { id, new }) => {
            assert_eq!(id, Id::<Element>::from_text("a".into()));
            assert_eq!(new, Rect::new(0.0, 0.0, 150.0, 140.0));
        }
        other => panic!("expected ResizeElement, got {other:?}"),
    }
}

/// A select tool whose user keeps the snap on. On a unit of 20, at zoom 1
/// the grid draws a step of 40.
fn snapping() -> SelectTool {
    let mut tool = SelectTool::new();
    tool.snap = super::super::super::grid::SnapToGrid::On;
    tool
}

/// The rule the owner replaced. With the snap of this user on, a drag lands the corner
/// of the moved box on the drawn step. The preview shows the commit.
#[test]
fn a_drag_with_the_snap_on_lands_the_box_on_the_grid() {
    let disp = viewport(vec![rect_elem("a", Rect::new(3.0, 7.0, 53.0, 47.0))]);
    let cam = cam();
    assert_eq!(
        super::super::super::grid::grid_step(cam.zoom, super::super::super::grid::GridUnit::BASE),
        Px::<Board>::new(40.0)
    );
    let mut tool = snapping();
    let sel = vec![Id::<Element>::from_text("a".into())];
    let w0 = Point::new(20.0, 20.0);
    let _ = tool.pointer_down(w0, to_screen(&cam, w0), &sel, &disp, &cam, None);
    let _ = tool.pointer_move(Point::new(71.0, 52.0));
    let preview = tool.gesture_overrides(&disp);
    assert_eq!(
        preview.first().map(|p| p.1.origin()),
        Some(Point::new(40.0, 40.0))
    );
    match tool.pointer_up(Point::new(71.0, 52.0), &disp) {
        SelectOutcome::Command(ToileCommand::MoveElements { delta, .. }) => {
            assert_eq!(delta, kurbo::Vec2::new(37.0, 33.0));
        }
        other => panic!("expected MoveElements, got {other:?}"),
    }
}

/// `TOILE-UI-425`: with the snap of this user on, a resize lands the four
/// edges on the drawn step. A hidden grid lands it where the pointer ends.
#[test]
fn a_resize_with_the_snap_on_lands_its_edges_on_the_grid() {
    let disp = viewport(vec![rect_elem("a", Rect::new(3.0, 0.0, 100.0, 100.0))]);
    let cam = cam();
    let sel = vec![Id::<Element>::from_text("a".into())];
    let se = Point::new(100.0, 100.0);
    let resize = |grid| {
        let mut tool = snapping();
        tool.grid = grid;
        let _ = tool.pointer_down(se, to_screen(&cam, se), &sel, &disp, &cam, None);
        let _ = tool.pointer_move(Point::new(150.0, 131.0));
        let preview = tool.gesture_overrides(&disp).first().map(|p| p.1);
        match tool.pointer_up(Point::new(150.0, 131.0), &disp) {
            SelectOutcome::Command(ToileCommand::ResizeElement { new, .. }) => {
                assert_eq!(preview, Some(new), "the preview is the commit");
                new
            }
            other => panic!("expected ResizeElement, got {other:?}"),
        }
    };
    assert_eq!(
        resize(super::super::super::grid::GridShown::Shown),
        Rect::new(0.0, 0.0, 160.0, 120.0)
    );
    assert_eq!(
        resize(super::super::super::grid::GridShown::Hidden),
        Rect::new(3.0, 0.0, 150.0, 131.0)
    );
}

/// One shape drawn with the rectangle tool from `from` to `to`: the box the
/// preview shows before the release, and the box the release creates.
fn draw_rect(
    snap: super::super::super::grid::SnapToGrid,
    grid: super::super::super::grid::GridShown,
    from: Point,
    to: Point,
) -> (Option<Rect>, Rect) {
    let disp = viewport(Vec::new());
    let cam = cam();
    let mut m = ToolMachine::new();
    m.set_snap(snap);
    m.set_grid(grid);
    m.set_tool(Tool::Shape(DrawnShape::Rectangle));
    let _ = m.pointer_down(from, to_screen(&cam, from), &[], &disp, &cam, None);
    let _ = m.pointer_move(to);
    let preview = match m.preview() {
        Some(Preview::Shape { area, .. }) => Some(area.rect),
        _ => None,
    };
    match m.pointer_up(to, &disp) {
        ToolOutcome::Command(ToileCommand::DrawShape { area, .. }) => (preview, area.rect),
        other => panic!("expected DrawShape, got {other:?}"),
    }
}

/// `TOILE-UI-466`: with the snap of this user on, a drawn shape lands its
/// corner and its four edges on the drawn grid. It is at least one step
/// wide and high, and the preview shows the commit. A press lands its
/// corner on the grid and its default box on whole steps. With the snap off, or the grid
/// hidden, the shape lands where the pointer ends.
#[test]
fn a_drawn_shape_lands_on_the_grid_while_the_snap_is_on() {
    use super::super::super::grid::{GridShown, SnapToGrid};
    // A unit of 20 draws a step of 40 at zoom 1.
    let (from, to) = (Point::new(13.0, 27.0), Point::new(151.0, 94.0));
    let (preview, drawn) = draw_rect(SnapToGrid::On, GridShown::Shown, from, to);
    assert_eq!(drawn, Rect::new(0.0, 40.0, 160.0, 80.0));
    assert_eq!(preview, Some(drawn), "the preview is the commit");
    let (_, backwards) = draw_rect(SnapToGrid::On, GridShown::Shown, to, from);
    assert_eq!(backwards, drawn, "a drag up and left lands alike");
    let (_, pressed) = draw_rect(SnapToGrid::On, GridShown::Shown, from, from);
    assert_eq!(pressed, Rect::new(0.0, 40.0, 120.0, 120.0));
    let (_, flat) = draw_rect(
        SnapToGrid::On,
        GridShown::Shown,
        from,
        Point::new(151.0, 33.0),
    );
    assert_eq!(flat, Rect::new(0.0, 40.0, 160.0, 80.0), "one step high");
    for (snap, grid) in [
        (SnapToGrid::Off, GridShown::Shown),
        (SnapToGrid::On, GridShown::Hidden),
    ] {
        let (preview, free) = draw_rect(snap, grid, from, to);
        assert_eq!(free, Rect::new(13.0, 27.0, 151.0, 94.0));
        assert_eq!(preview, Some(free));
        let (_, pressed) = draw_rect(snap, grid, from, from);
        assert_eq!(pressed, Rect::from_origin_size(from, CLICK_SHAPE_SIZE));
    }
}

/// `TOILE-UI-466`: with the snap of this user on, a placed sticky and a
/// placed text box land their corner and their box on the grid.
/// With the snap off they land where the pointer pressed.
#[test]
fn a_placed_sticky_and_text_land_on_the_grid_while_the_snap_is_on() {
    use super::super::super::grid::{GridShown, SnapToGrid};
    let place = |tool: Tool, snap| {
        let disp = viewport(Vec::new());
        let cam = cam();
        let mut m = ToolMachine::new();
        m.set_snap(snap);
        m.set_grid(GridShown::Shown);
        m.set_tool(tool);
        let at = Point::new(13.0, 27.0);
        let _ = m.pointer_down(at, to_screen(&cam, at), &[], &disp, &cam, None);
        match m.pointer_up(at, &disp) {
            ToolOutcome::Command(ToileCommand::CreateElement { at, size, .. }) => {
                Rect::from_origin_size(at, size)
            }
            other => panic!("expected CreateElement, got {other:?}"),
        }
    };
    let sticky = Tool::Sticky(Rgba::from_bits(0xFEF0_8AFF));
    // A step of 40 at zoom 1.
    assert_eq!(
        place(sticky, SnapToGrid::On),
        Rect::new(0.0, 40.0, 120.0, 160.0)
    );
    assert_eq!(
        place(Tool::Text, SnapToGrid::On),
        Rect::new(0.0, 40.0, 200.0, 80.0)
    );
    assert_eq!(
        place(sticky, SnapToGrid::Off),
        Rect::from_origin_size(Point::new(13.0, 27.0), STICKY_SIZE)
    );
    assert_eq!(
        place(Tool::Text, SnapToGrid::Off),
        Rect::from_origin_size(Point::new(13.0, 27.0), TEXT_SIZE)
    );
}

#[test]
fn edge_handle_at_picks_sides_corners_and_misses() {
    // Screen bounds 100x100 at origin (0,0)-(100,100).
    let b = Rect::new(0.0, 0.0, 100.0, 100.0);
    // Mid-side points -> the cardinal side handle (whole edge grabbable, even
    // though sides draw no visual square).
    assert_eq!(edge_handle_at(b, Point::new(50.0, 0.0)), Some(Handle::N));
    assert_eq!(edge_handle_at(b, Point::new(100.0, 50.0)), Some(Handle::E));
    assert_eq!(edge_handle_at(b, Point::new(50.0, 100.0)), Some(Handle::S));
    assert_eq!(edge_handle_at(b, Point::new(0.0, 50.0)), Some(Handle::W));
    // A point anywhere along a side (not the midpoint) still grabs it.
    assert_eq!(edge_handle_at(b, Point::new(20.0, 0.0)), Some(Handle::N));
    // Corners -> diagonal handles, taking precedence over the two sides.
    assert_eq!(edge_handle_at(b, Point::new(0.0, 0.0)), Some(Handle::Nw));
    assert_eq!(edge_handle_at(b, Point::new(100.0, 0.0)), Some(Handle::Ne));
    assert_eq!(
        edge_handle_at(b, Point::new(100.0, 100.0)),
        Some(Handle::Se)
    );
    assert_eq!(edge_handle_at(b, Point::new(0.0, 100.0)), Some(Handle::Sw));
    // The rotate handle sits above the top-center edge.
    let rot = rotate_handle_point(b);
    assert_eq!(edge_handle_at(b, rot), Some(Handle::Rotate));
    // Interior and far-outside points miss.
    assert_eq!(edge_handle_at(b, Point::new(50.0, 50.0)), None);
    assert_eq!(edge_handle_at(b, Point::new(200.0, 200.0)), None);
}

/// A rectangle rotated `theta` radians about its AABB center (mirrors the
/// Logic derive), for the rotated hit-test / resize tests.
fn rotated_rect_elem(id: &str, bounds: Rect, theta: f64) -> DisplayNode {
    let DisplayNode::Element(mut e) = rect_elem(id, bounds) else {
        panic!("rect_elem builds an element")
    };
    e.transform = rotate_about(bounds.center(), ambre_core::Radians::new(theta));
    DisplayNode::Element(e)
}

#[test]
fn hover_handle_follows_the_element_rotation() {
    use std::f64::consts::FRAC_PI_2;
    let bounds = Rect::new(0.0, 0.0, 100.0, 100.0);
    let disp = viewport(vec![rotated_rect_elem("a", bounds, FRAC_PI_2)]);
    let cam = cam();
    let m = ToolMachine::new();
    let sel = vec![Id::<Element>::from_text("a".into())];
    let center = to_screen(&cam, bounds.center());
    let se_screen = to_screen(&cam, Point::new(100.0, 100.0)); // axis-aligned SE
    // The SE corner is drawn a quarter turn round the box center; the cursor
    // hits it there, not at the axis-aligned position.
    let rotated_se = rotate_about(center, ambre_core::Radians::new(FRAC_PI_2)) * se_screen;
    assert_eq!(
        m.hover_handle(&sel, &disp, &cam, rotated_se),
        Some(Handle::Se)
    );
    assert_ne!(
        m.hover_handle(&sel, &disp, &cam, se_screen),
        Some(Handle::Se),
        "the un-rotated SE position must no longer read as SE"
    );
}

/// `TOILE-UI-407`: resizing a rotated element holds the corner opposite
/// the dragged handle fixed in world space.
#[test]
fn resize_rotated_pins_the_opposite_corner_in_world_space() {
    use std::f64::consts::FRAC_PI_6;
    let base = Rect::new(0.0, 0.0, 100.0, 100.0);
    let theta = ambre_core::Radians::new(FRAC_PI_6);
    // Drag the SE handle; the NW corner (the anchor) must not move in world.
    let to = Point::new(150.0, 140.0);
    let new = resize_rect_rotated(base, Handle::Se, to, theta);
    let old_nw = rotate_about(base.center(), theta) * Point::new(base.x0, base.y0);
    let new_nw = rotate_about(new.center(), theta) * Point::new(new.x0, new.y0);
    assert!(
        (old_nw - new_nw).hypot() < 1e-9,
        "anchor drifted: {old_nw:?} -> {new_nw:?}"
    );
    // Degenerate case: no rotation matches the plain axis-aligned resize.
    assert_eq!(
        resize_rect_rotated(base, Handle::Se, to, ambre_core::Radians::ZERO),
        resize_rect(base, Handle::Se, to)
    );
}

/// `TOILE-UI-270`: a move, a resize and a rotate in flight each override the
/// geometry they will commit.
#[test]
fn gesture_overrides_track_resize_move_and_rotate() {
    let bounds = Rect::new(0.0, 0.0, 100.0, 100.0);
    let disp = viewport(vec![rect_elem("a", bounds)]);
    let cam = cam();
    let sel = vec![Id::<Element>::from_text("a".into())];

    // Resize from the SE corner: the override carries the live resized rect.
    let mut tool = SelectTool::new();
    let se = Point::new(100.0, 100.0);
    tool.pointer_down(se, to_screen(&cam, se), &sel, &disp, &cam, None);
    tool.pointer_move(Point::new(150.0, 140.0));
    let ov = tool.gesture_overrides(&disp);
    assert_eq!(ov.len(), 1);
    assert_eq!(ov[0].0, Id::<Element>::from_text("a".into()));
    assert_eq!(ov[0].1, Rect::new(0.0, 0.0, 150.0, 140.0));
    assert_eq!(ov[0].2, ambre_core::Radians::ZERO);

    // Move: the override shifts every selected element by the drag delta.
    let mut tool = SelectTool::new();
    let inside = Point::new(50.0, 50.0);
    tool.pointer_down(inside, to_screen(&cam, inside), &sel, &disp, &cam, None);
    tool.pointer_move(Point::new(70.0, 60.0));
    let ov = tool.gesture_overrides(&disp);
    assert_eq!(ov[0].1, Rect::new(20.0, 10.0, 120.0, 110.0));

    // Rotate, on a group, the one selection with a rotate handle: bounds
    // hold, rotation follows the pointer angle about the center.
    let disp = viewport(vec![
        member_elem("m", bounds, "a"),
        group_node("a", bounds, None),
    ]);
    let mut tool = SelectTool::new();
    let rot_screen = to_screen(&cam, Point::new(50.0, 0.0)); // top-center world
    let rot_screen = Point::new(rot_screen.x, rot_screen.y - f64::from(ROTATE_OFFSET.get()));
    // Press the rotate handle (world point under it is the top-center edge).
    tool.pointer_down(Point::new(50.0, 0.0), rot_screen, &sel, &disp, &cam, None);
    // Drag to the right-center: a quarter turn from straight up.
    tool.pointer_move(Point::new(100.0, 50.0));
    let ov = tool.gesture_overrides(&disp);
    assert_eq!(ov[0].1, bounds);
    assert!((ov[0].2.get() - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
}

#[test]
fn hover_handle_only_for_a_single_select_at_rest() {
    let bounds = Rect::new(0.0, 0.0, 100.0, 100.0);
    let disp = viewport(vec![
        rect_elem("a", bounds),
        rect_elem("b", Rect::new(200.0, 0.0, 300.0, 100.0)),
    ]);
    let cam = cam();
    let mut m = ToolMachine::new();
    let sel_a = vec![Id::<Element>::from_text("a".into())];
    // On the SE corner of the single selection -> the diagonal handle.
    let se = to_screen(&cam, Point::new(100.0, 100.0));
    assert_eq!(m.hover_handle(&sel_a, &disp, &cam, se), Some(Handle::Se));
    // Interior -> no handle.
    let inside = to_screen(&cam, Point::new(50.0, 50.0));
    assert_eq!(m.hover_handle(&sel_a, &disp, &cam, inside), None);
    // Multi-selection -> handles suppressed (Phase 0 shows the box only).
    let sel_ab = vec![
        Id::<Element>::from_text("a".into()),
        Id::<Element>::from_text("b".into()),
    ];
    assert_eq!(m.hover_handle(&sel_ab, &disp, &cam, se), None);
    // A creation tool is armed -> never a resize hover.
    m.set_tool(Tool::Shape(DrawnShape::Rectangle));
    assert_eq!(m.hover_handle(&sel_a, &disp, &cam, se), None);
    // Mid-drag -> the hover query is silent (the drag cursor takes over).
    m.set_tool(Tool::Select);
    m.pointer_down(Point::new(100.0, 100.0), se, &sel_a, &disp, &cam, None);
    assert!(m.is_active());
    assert_eq!(m.hover_handle(&sel_a, &disp, &cam, se), None);
}

/// `TOILE-UI-392`: a press on the edge or a corner of a selected group's
/// box starts no resize, and the hover offers no resize cursor there. The
/// rotate handle still turns the group.
#[test]
fn a_press_on_a_selected_groups_edge_starts_no_resize() {
    let bounds = Rect::new(0.0, 0.0, 100.0, 100.0);
    let disp = viewport(vec![
        member_elem("m", bounds, "g"),
        group_node("g", bounds, None),
    ]);
    let cam = cam();
    let sel = vec![Id::<Element>::from_text("g".into())];
    for world in [Point::new(100.0, 100.0), Point::new(100.0, 50.0)] {
        let screen = to_screen(&cam, world);
        let mut m = ToolMachine::new();
        assert_eq!(m.hover_handle(&sel, &disp, &cam, screen), None);
        m.pointer_down(world, screen, &sel, &disp, &cam, None);
        assert!(
            !matches!(m.gesture_cursor(), Some(GestureCursor::Handle(_))),
            "{world:?} started a transform: {:?}",
            m.gesture_cursor()
        );
    }

    let knob = rotate_handle_point(world_rect_to_screen(bounds, &cam));
    let mut m = ToolMachine::new();
    assert_eq!(
        m.hover_handle(&sel, &disp, &cam, knob),
        Some(Handle::Rotate)
    );
    let knob_world = cam.screen_to_world() * knob;
    m.pointer_down(knob_world, knob, &sel, &disp, &cam, None);
    assert_eq!(
        m.gesture_cursor(),
        Some(GestureCursor::Handle(Handle::Rotate))
    );
}

#[test]
fn gesture_cursor_reflects_the_in_flight_drag() {
    let bounds = Rect::new(0.0, 0.0, 100.0, 100.0);
    let disp = viewport(vec![rect_elem("a", bounds)]);
    let cam = cam();
    let sel = vec![Id::<Element>::from_text("a".into())];

    // Resize -> the grabbed handle.
    let mut m = ToolMachine::new();
    let se = to_screen(&cam, Point::new(100.0, 100.0));
    m.pointer_down(Point::new(100.0, 100.0), se, &sel, &disp, &cam, None);
    assert_eq!(m.gesture_cursor(), Some(GestureCursor::Handle(Handle::Se)));

    // A shape offers no rotate handle: a press where a knob would sit
    // starts no rotation (`TOILE-UI-442`).
    let mut m = ToolMachine::new();
    let rot = to_screen(&cam, Point::new(50.0, 0.0));
    let rot = Point::new(rot.x, rot.y - f64::from(ROTATE_OFFSET.get()));
    assert_eq!(m.hover_handle(&sel, &disp, &cam, rot), None);
    m.pointer_down(Point::new(50.0, 0.0), rot, &sel, &disp, &cam, None);
    assert_ne!(
        m.gesture_cursor(),
        Some(GestureCursor::Handle(Handle::Rotate))
    );

    // Move -> the closed-hand marker.
    let mut m = ToolMachine::new();
    let inside = to_screen(&cam, Point::new(50.0, 50.0));
    m.pointer_down(Point::new(50.0, 50.0), inside, &sel, &disp, &cam, None);
    assert_eq!(m.gesture_cursor(), Some(GestureCursor::Move));

    // At rest -> no drag cursor.
    assert_eq!(ToolMachine::new().gesture_cursor(), None);
}

#[test]
fn resize_preview_then_release_emits_exactly_one_command() {
    // A move step feeds the live preview, but the gesture still commits a
    // single ResizeElement on release (undo granularity, toile-undo).
    let bounds = Rect::new(0.0, 0.0, 100.0, 100.0);
    let disp = viewport(vec![rect_elem("a", bounds)]);
    let cam = cam();
    let sel = vec![Id::<Element>::from_text("a".into())];
    let mut tool = SelectTool::new();
    let se = to_screen(&cam, Point::new(100.0, 100.0));
    tool.pointer_down(Point::new(100.0, 100.0), se, &sel, &disp, &cam, None);
    // Intermediate move updates the preview but emits nothing.
    assert!(matches!(
        tool.pointer_move(Point::new(130.0, 120.0)),
        SelectOutcome::None
    ));
    assert!(!tool.gesture_overrides(&disp).is_empty());
    // Release commits one resize to the final pointer.
    match tool.pointer_up(Point::new(150.0, 140.0), &disp) {
        SelectOutcome::Command(ToileCommand::ResizeElement { id, new }) => {
            assert_eq!(id, Id::<Element>::from_text("a".into()));
            assert_eq!(new, Rect::new(0.0, 0.0, 150.0, 140.0));
        }
        other => panic!("expected a single ResizeElement, got {other:?}"),
    }
    // The gesture is over: no lingering override.
    assert!(tool.gesture_overrides(&disp).is_empty());
}

// -- ToolMachine: creation tools -----------------------------------------

fn empty_display() -> DisplayViewport {
    viewport(Vec::new())
}

#[test]
fn shape_drag_emits_create_at_drag_rect() {
    let mut m = ToolMachine::new();
    m.set_tool(Tool::Shape(DrawnShape::Ellipse));
    let disp = empty_display();
    let cam = cam();
    let start = Point::new(20.0, 30.0);
    m.pointer_down(start, to_screen(&cam, start), &[], &disp, &cam, None);
    m.pointer_move(Point::new(120.0, 130.0));
    // Preview reflects the drag rect as the shape it will become.
    assert!(matches!(
        m.preview(),
        Some(Preview::Shape {
            shape: DrawnShape::Ellipse,
            ..
        })
    ));
    match m.pointer_up(Point::new(120.0, 130.0), &disp) {
        ToolOutcome::Command(ToileCommand::DrawShape { shape, area, .. }) => {
            assert_eq!(shape, DrawnShape::Ellipse);
            let drawn = Rect::new(20.0, 30.0, 120.0, 130.0);
            assert_eq!(area, DrawnArea::upright(drawn));
        }
        other => panic!("expected CreateElement, got {other:?}"),
    }
}

/// The comment tool drops a thread where it clicks (`TOILE-UI-042`). It
/// lands on the element under the click, so the pin follows it
/// (`TOILE-024`). A free world point serves when the board is empty there.
/// It writes nothing: the view opens the composer, and the thread is born
/// with its first message.
#[test]
fn the_comment_tool_drops_a_thread_where_it_clicks() {
    let mut m = ToolMachine::new();
    m.set_tool(Tool::Comment);
    let cam = cam();
    let disp = viewport(vec![rect_elem("note", Rect::new(0.0, 0.0, 40.0, 40.0))]);

    // On the note.
    let on_note = Point::new(20.0, 20.0);
    m.pointer_down(on_note, to_screen(&cam, on_note), &[], &disp, &cam, None);
    match m.pointer_up(on_note, &disp) {
        ToolOutcome::Comment(CommentAnchor::Element(id)) => {
            assert_eq!(id, Id::<Element>::from_text("note".to_owned()));
        }
        other => panic!("expected an element anchor, got {other:?}"),
    }

    // On empty board.
    let empty = Point::new(300.0, 300.0);
    m.set_tool(Tool::Comment);
    m.pointer_down(empty, to_screen(&cam, empty), &[], &disp, &cam, None);
    match m.pointer_up(empty, &disp) {
        ToolOutcome::Comment(CommentAnchor::Point(at)) => {
            assert_eq!(at, empty);
        }
        other => panic!("expected a point anchor, got {other:?}"),
    }
}

/// `TOILE-UI-225`: a tool picks under the reach of the camera at the
/// press, not the screen constant taken as board units. At zoom 4, two
/// board units off a hairline are eight screen pixels: a miss.
#[test]
fn a_tool_picks_a_hairline_under_the_reach_of_the_zoomed_camera() {
    let mut line = ambre_draw::BezPath::new();
    line.move_to((0.0, 0.0));
    line.line_to((1000.0, 0.0));
    let DisplayNode::Element(mut e) = rect_elem("line", Rect::new(0.0, 0.0, 1000.0, 0.0)) else {
        panic!("rect_elem builds an element")
    };
    e.geom = DisplayGeom::Path(line);
    e.style.stroke_w = Px::<StoredBoard>::new(0.5);
    let disp = viewport(vec![DisplayNode::Element(e)]);
    let mut cam = cam();
    cam.zoom = ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(4.0);
    let mut m = ToolMachine::new();
    for (off, on_line) in [(0.5, true), (2.0, false)] {
        let at = Point::new(500.0, off);
        m.set_tool(Tool::Comment);
        m.pointer_down(at, to_screen(&cam, at), &[], &disp, &cam, None);
        let anchored = matches!(
            m.pointer_up(at, &disp),
            ToolOutcome::Comment(CommentAnchor::Element(_))
        );
        assert_eq!(anchored, on_line, "{off} board units off at zoom 4");
    }
}

/// The highlighter is a tool a user picks, and it writes nothing
/// (`TOILE-UI-074`). The point rides the next presence sample, the release
/// clears it, and the board hears about none of it.
#[test]
fn the_highlighter_streams_a_point_and_writes_nothing() {
    let mut m = ToolMachine::new();
    m.set_tool(Tool::Laser);
    let disp = empty_display();
    let cam = cam();

    let press = Point::new(10.0, 10.0);
    assert!(m.laser().is_none(), "nothing streams before the press");
    assert!(matches!(
        m.pointer_down(press, to_screen(&cam, press), &[], &disp, &cam, None),
        ToolOutcome::None
    ));
    assert_eq!(m.laser(), Some(press));

    let moved = Point::new(30.0, 20.0);
    assert!(matches!(m.pointer_move(moved), ToolOutcome::None));
    assert_eq!(m.laser(), Some(moved), "the point follows the pointer");

    // The release clears the point, which is what tells the peers to drop
    // the trail; and no command was ever produced.
    assert!(matches!(m.pointer_up(moved, &disp), ToolOutcome::None));
    assert!(m.laser().is_none());
    assert!(!m.is_active());
}

/// `TOILE-UI-554`: a line runs from the press to the release, along an axis too,
/// and its preview is the commit. A click draws a level line of the default
/// width, and a snapping grid takes its two ends.
#[test]
fn a_line_runs_from_the_press_to_the_release() {
    let draw = |from: Point, to: Point| {
        let mut m = ToolMachine::new();
        m.set_tool(Tool::Shape(DrawnShape::Line));
        let (disp, cam) = (empty_display(), cam());
        m.pointer_down(from, to_screen(&cam, from), &[], &disp, &cam, None);
        m.pointer_move(to);
        let shown = match m.preview() {
            Some(Preview::Shape { area, .. }) => Some(area),
            _ => None,
        };
        match m.pointer_up(to, &disp) {
            ToolOutcome::Command(ToileCommand::DrawShape { area, .. }) => (shown, area),
            other => panic!("expected DrawShape, got {other:?}"),
        }
    };
    let from = Point::new(20.0, 30.0);
    for to in [(140.0, 30.0), (20.0, 110.0), (90.0, -40.0), (-60.0, 100.0)] {
        let (shown, area) = draw(from, to.into());
        assert_eq!(area, DrawnArea::line(from, to.into()));
        assert_eq!(shown, Some(area));
    }
    let (_, clicked) = draw(from, from);
    let far = from + ambre_draw::Vec2::new(CLICK_SHAPE_SIZE.width, 0.0);
    assert_eq!(clicked, DrawnArea::line(from, far));
    let step = Some(Px::<Board>::new(40.0));
    let snapped = crate::ui::tool::drawn::dragged_shape(
        DrawnShape::Line,
        from,
        Point::new(141.0, 33.0),
        step,
        Px::<Board>::new(3.0),
    );
    let ends = (Point::new(40.0, 40.0), Point::new(160.0, 40.0));
    assert_eq!(snapped, Some(DrawnArea::line(ends.0, ends.1)));
}

#[test]
fn shape_click_uses_default_size() {
    let mut m = ToolMachine::new();
    m.set_tool(Tool::Shape(DrawnShape::Rectangle));
    let disp = empty_display();
    let cam = cam();
    let at = Point::new(5.0, 5.0);
    m.pointer_down(at, to_screen(&cam, at), &[], &disp, &cam, None);
    match m.pointer_up(at, &disp) {
        ToolOutcome::Command(ToileCommand::DrawShape { area, .. }) => {
            assert_eq!(area.rect.size(), CLICK_SHAPE_SIZE);
        }
        other => panic!("expected CreateElement, got {other:?}"),
    }
}

#[test]
fn sticky_click_creates_sticky_with_empty_text_and_picked_fill() {
    let mut m = ToolMachine::new();
    // The tool carries the picked card colour; a click must place the sticky
    // in that colour (folded into CreateElement.fill,).
    let picked = Rgba::from_bits(0xFF00_FFFF);
    m.set_tool(Tool::Sticky(picked));
    let disp = empty_display();
    let cam = cam();
    let at = Point::new(40.0, 60.0);
    m.pointer_down(at, to_screen(&cam, at), &[], &disp, &cam, None);
    match m.pointer_up(at, &disp) {
        ToolOutcome::Command(ToileCommand::CreateElement {
            kind,
            at: a,
            size,
            content,
            fill,
            ..
        }) => {
            assert_eq!(kind, ElementKind::Sticky);
            assert_eq!(a, at);
            assert_eq!(size, STICKY_SIZE);
            assert!(matches!(content, InitContent::Text(t) if t.text().is_empty()));
            assert_eq!(fill, Some(picked));
        }
        other => panic!("expected CreateElement, got {other:?}"),
    }
}

#[test]
fn draw_stream_emits_commit_stroke() {
    let mut m = ToolMachine::new();
    m.set_tool(Tool::Draw);
    let disp = empty_display();
    let cam = cam();
    let p0 = Point::new(0.0, 0.0);
    m.pointer_down(p0, to_screen(&cam, p0), &[], &disp, &cam, None);
    m.pointer_move(Point::new(10.0, 5.0));
    m.pointer_move(Point::new(20.0, 0.0));
    assert!(matches!(m.preview(), Some(Preview::Stroke(_))));
    match m.pointer_up(Point::new(30.0, 5.0), &disp) {
        ToolOutcome::Command(ToileCommand::CommitStroke { points, style }) => {
            assert!(points.len() >= 4);
            assert!(style.fill.is_none());
        }
        other => panic!("expected CommitStroke, got {other:?}"),
    }
}

/// `TOILE-106`, the sending half: the machine offers the samples of a
/// stroke being drawn, so the per-frame presence sampler has a pen to
/// broadcast. An idle machine offers none, so a peer's trail ends when the
/// gesture does.
#[test]
fn a_stroke_being_drawn_is_offered_to_the_presence_sampler() {
    let mut m = ToolMachine::new();
    m.set_tool(Tool::Draw);
    let disp = empty_display();
    let cam = cam();
    assert!(m.live_stroke().is_none(), "no stroke, nothing to send");
    let p0 = Point::new(0.0, 0.0);
    m.pointer_down(p0, to_screen(&cam, p0), &[], &disp, &cam, None);
    m.pointer_move(Point::new(10.0, 5.0));
    let mid = m.live_stroke().expect("a stroke in flight").to_vec();
    assert!(mid.len() >= 2, "the samples so far: {mid:?}");
    m.pointer_move(Point::new(20.0, 0.0));
    assert!(
        m.live_stroke().expect("still in flight").len() > mid.len(),
        "a new sample did not reach the sampler"
    );
    let _ = m.pointer_up(Point::new(30.0, 5.0), &disp);
    assert!(
        m.live_stroke().is_none(),
        "the trail outlived the gesture that drew it"
    );
}

#[test]
fn connector_anchor_to_anchor_emits_create_connector() {
    let a = rect_elem("a", Rect::new(0.0, 0.0, 100.0, 100.0));
    let b = rect_elem("b", Rect::new(300.0, 0.0, 400.0, 100.0));
    let disp = viewport(vec![a, b]);
    let cam = cam();
    let mut m = ToolMachine::new();
    m.set_tool(Tool::Connector(ArrowPick::LastUsed));
    // Press near the right edge of a (nearest anchor = Right), release inside b.
    let down = Point::new(95.0, 50.0);
    m.pointer_down(down, to_screen(&cam, down), &[], &disp, &cam, None);
    assert!(matches!(m.wire_shown(&disp), Some(Preview::Connector(_))));
    match m.pointer_up(Point::new(350.0, 50.0), &disp) {
        ToolOutcome::Command(ToileCommand::CreateConnector {
            from, to, arrows, ..
        }) => {
            assert_eq!(from, Id::<Element>::from_text("a".into()));
            assert_eq!(to, Id::<Element>::from_text("b".into()));
            assert_eq!(
                (arrows.start, arrows.end),
                (crate::message::Cap::Plain, crate::message::Cap::Arrow)
            );
        }
        other => panic!("expected CreateConnector, got {other:?}"),
    }
}

/// `TOILE-370`: the preview of an arrow starts on the outline of the shape,
/// where the arrow will, and not on its box.
#[test]
fn a_connector_preview_starts_on_the_outline() {
    let mut a = rect_elem("a", Rect::new(0.0, 0.0, 100.0, 100.0));
    if let DisplayNode::Element(e) = &mut a {
        e.kind = ElementKind::Shape(ShapeKind::Triangle);
        e.geom = DisplayGeom::Triangle(Default::default());
    }
    let disp = viewport(vec![a]);
    let cam = cam();
    let mut m = ToolMachine::new();
    m.set_tool(Tool::Connector(ArrowPick::LastUsed));
    let down = Point::new(70.0, 60.0);
    m.pointer_down(down, to_screen(&cam, down), &[], &disp, &cam, None);
    let Some(Preview::Connector(shown)) = m.wire_shown(&disp) else {
        panic!("a drag from a shape previews an arrow");
    };
    let from = crate::ui::arrow::endpoints(&shown.line).expect("a line").0;
    assert!(from.distance(Point::new(75.0, 50.0)) < 1e-6, "{from:?}");
}

#[test]
fn connector_release_on_empty_emits_nothing() {
    let a = rect_elem("a", Rect::new(0.0, 0.0, 100.0, 100.0));
    let disp = viewport(vec![a]);
    let cam = cam();
    let mut m = ToolMachine::new();
    m.set_tool(Tool::Connector(ArrowPick::LastUsed));
    let down = Point::new(50.0, 50.0);
    m.pointer_down(down, to_screen(&cam, down), &[], &disp, &cam, None);
    assert!(matches!(
        m.pointer_up(Point::new(999.0, 999.0), &disp),
        ToolOutcome::None
    ));
}

/// `TOILE-UI-433`: an arrow's end binds the shape whose outline is under
/// the pointer, not the shape whose box is. A drawn ellipse paints as an
/// ellipse and the ellipse of an imported drawing as a path: both hold.
#[test]
fn an_arrow_end_binds_the_outline_under_it_not_the_box() {
    let oval = Rect::new(200.0, 0.0, 370.0, 110.0);
    let drawn = (
        ShapeKind::Ellipse,
        DisplayGeom::Ellipse(String::new().into()),
    );
    let imported = (
        ShapeKind::Path,
        DisplayGeom::Path(kurbo::Shape::to_path(&kurbo::Ellipse::from_rect(oval), 0.1)),
    );
    let id = |s: &str| Id::<Element>::from_text(s.to_owned());
    for (shape, geom) in [drawn, imported] {
        let DisplayNode::Element(mut top) = rect_elem("oval", oval) else {
            panic!("rect_elem builds an element")
        };
        top.kind = ElementKind::Shape(shape);
        top.geom = geom;
        // The shape behind reaches into the corner of the oval's box,
        // where the oval paints nothing.
        let disp = viewport(vec![
            rect_elem("source", Rect::new(0.0, 0.0, 100.0, 100.0)),
            rect_elem("behind", Rect::new(180.0, 80.0, 260.0, 160.0)),
            DisplayNode::Element(top),
        ]);
        let cam = cam();
        let bound = |release: Point| {
            let mut m = ToolMachine::new();
            m.set_tool(Tool::Connector(ArrowPick::LastUsed));
            let down = Point::new(95.0, 50.0);
            m.pointer_down(down, to_screen(&cam, down), &[], &disp, &cam, None);
            match m.pointer_up(release, &disp) {
                ToolOutcome::Command(ToileCommand::CreateConnector { from, to, .. }) => {
                    assert_eq!(from, id("source"));
                    to
                }
                other => panic!("expected CreateConnector, got {other:?}"),
            }
        };
        assert_eq!(bound(Point::new(285.0, 55.0)), id("oval"), "{shape:?}");
        assert_eq!(bound(Point::new(220.0, 40.0)), id("oval"), "{shape:?}");
        assert_eq!(bound(Point::new(205.0, 105.0)), id("behind"), "{shape:?}");
    }
}

#[test]
fn pen_clicks_then_double_click_emits_path() {
    let mut m = ToolMachine::new();
    m.set_tool(Tool::Pen);
    let disp = empty_display();
    let cam = cam();
    for p in [
        Point::new(0.0, 0.0),
        Point::new(50.0, 0.0),
        Point::new(50.0, 50.0),
    ] {
        m.pointer_down(p, to_screen(&cam, p), &[], &disp, &cam, None);
        m.pointer_up(p, &disp);
    }
    assert!(m.is_active());
    match m.double_click(Point::new(50.0, 50.0)) {
        ToolOutcome::Command(ToileCommand::CreateElement { kind, content, .. }) => {
            assert_eq!(kind, ElementKind::Shape(ShapeKind::Path));
            assert!(matches!(content, InitContent::Path(_)));
        }
        other => panic!("expected CreateElement(Path), got {other:?}"),
    }
    assert!(!m.is_active(), "pen state cleared after finishing");
}

#[test]
fn escape_reverts_an_armed_creation_tool_to_select() {
    let mut m = ToolMachine::new();
    m.set_tool(Tool::Sticky(Rgba::from_bits(0xFEF0_8AFF)));
    let disp = empty_display();
    let cam = cam();
    // Arm a placement mid-gesture (pointer down, not yet released).
    let at = Point::new(10.0, 10.0);
    m.pointer_down(at, to_screen(&cam, at), &[], &disp, &cam, None);
    assert!(m.is_active());
    // Escape cancels the in-flight draft AND reverts the tool; it reports the
    // change so the view republishes the shared signal.
    assert!(m.escape(), "escape must report the tool changed");
    assert_eq!(m.tool(), Tool::Select);
    assert!(!m.is_active(), "the in-flight placement is cancelled");
    // A stray click no longer places anything: on the Select tool it is at
    // most a (here empty) selection change, never a CreateElement.
    m.pointer_down(at, to_screen(&cam, at), &[], &disp, &cam, None);
    assert!(!matches!(
        m.pointer_up(at, &disp),
        ToolOutcome::Command(ToileCommand::CreateElement { .. })
    ));
}

#[test]
fn escape_on_the_select_tool_reports_no_tool_change() {
    let mut m = ToolMachine::new();
    // Already Select: Escape still cancels any gesture but the tool is
    // unchanged, so it returns false (nothing to republish).
    assert!(!m.escape());
    assert_eq!(m.tool(), Tool::Select);
}

#[test]
fn switching_tools_cancels_in_flight_gesture() {
    let mut m = ToolMachine::new();
    m.set_tool(Tool::Shape(DrawnShape::Rectangle));
    let disp = empty_display();
    let cam = cam();
    let p = Point::new(10.0, 10.0);
    m.pointer_down(p, to_screen(&cam, p), &[], &disp, &cam, None);
    assert!(m.is_active());
    m.set_tool(Tool::Select);
    assert!(!m.is_active());
    assert!(m.preview().is_none());
}

/// One pen node: a press at `at`, an optional drag to `handle`, a release.
/// Answers what the press, the drag and the release returned.
fn pen_node(m: &mut ToolMachine, at: Point, handle: Option<Point>) -> Vec<ToolOutcome> {
    let disp = empty_display();
    let cam = cam();
    let mut outs = vec![m.pointer_down(at, to_screen(&cam, at), &[], &disp, &cam, None)];
    if let Some(h) = handle {
        outs.push(m.pointer_move(h));
    }
    outs.push(m.pointer_up(handle.unwrap_or(at), &disp));
    outs
}

/// The path a pen finish creates, or a panic naming what came back.
fn pen_path(out: ToolOutcome) -> BezPath {
    match out {
        ToolOutcome::Command(ToileCommand::CreateElement {
            content: InitContent::Path(path),
            ..
        }) => path,
        other => panic!("expected a path create, got {other:?}"),
    }
}

/// `TOILE-UI-058`: a node dragged out makes the span after it a curve.
#[test]
fn a_dragged_pen_node_makes_a_curved_segment() {
    let mut m = ToolMachine::new();
    m.set_tool(Tool::Pen);
    pen_node(&mut m, Point::new(0.0, 0.0), Some(Point::new(20.0, -30.0)));
    pen_node(&mut m, Point::new(100.0, 0.0), None);
    let path = pen_path(m.double_click(Point::new(100.0, 0.0)));
    let segs: Vec<_> = path.segments().collect();
    assert_eq!(segs.len(), 1);
    assert!(
        matches!(segs[0], kurbo::PathSeg::Cubic(_)),
        "a dragged node curves its span: {segs:?}"
    );
}

/// `TOILE-UI-102`: nodes clicked without a drag make straight spans only.
#[test]
fn clicked_pen_nodes_make_straight_segments() {
    let mut m = ToolMachine::new();
    m.set_tool(Tool::Pen);
    for p in [(0.0, 0.0), (50.0, 0.0), (50.0, 50.0)] {
        pen_node(&mut m, Point::new(p.0, p.1), None);
    }
    let path = pen_path(m.double_click(Point::new(50.0, 50.0)));
    let segs: Vec<_> = path.segments().collect();
    assert_eq!(segs.len(), 2);
    assert!(
        segs.iter().all(|s| matches!(s, kurbo::PathSeg::Line(_))),
        "a clicked node keeps its spans straight: {segs:?}"
    );
}

/// `TOILE-UI-103`: placing a node, clicked or dragged, writes nothing.
/// Only the finish answers a command.
#[test]
fn placing_a_pen_node_writes_nothing() {
    let mut m = ToolMachine::new();
    m.set_tool(Tool::Pen);
    let mut outs = pen_node(&mut m, Point::new(0.0, 0.0), None);
    outs.extend(pen_node(
        &mut m,
        Point::new(80.0, 0.0),
        Some(Point::new(90.0, 40.0)),
    ));
    outs.extend(pen_node(&mut m, Point::new(80.0, 80.0), None));
    assert!(
        outs.iter().all(|o| matches!(o, ToolOutcome::None)),
        "a node placement sent something: {outs:?}"
    );
}

/// `TOILE-UI-104`, `TOILE-UI-254`: a finish on one node emits nothing. The finishing
/// double-click lands a second press on that node, and the duplicate is
/// dropped before the count.
#[test]
fn a_pen_finish_on_one_node_emits_nothing() {
    let mut m = ToolMachine::new();
    m.set_tool(Tool::Pen);
    let at = Point::new(10.0, 10.0);
    pen_node(&mut m, at, None);
    pen_node(&mut m, at + Vec2::new(1.0, 0.0), None);
    assert!(matches!(m.double_click(at), ToolOutcome::None));
    assert!(!m.is_active(), "the pen is idle again");
}

/// `TOILE-UI-105`: a path abandoned by `Escape` or by a tool change emits
/// nothing, and the next finish has no node left to build on.
#[test]
fn an_abandoned_pen_path_emits_nothing() {
    let leave: [fn(&mut ToolMachine); 2] = [
        |m| {
            m.escape();
        },
        |m| m.set_tool(Tool::Select),
    ];
    for abandon in leave {
        let mut m = ToolMachine::new();
        m.set_tool(Tool::Pen);
        pen_node(&mut m, Point::new(0.0, 0.0), None);
        pen_node(&mut m, Point::new(60.0, 0.0), None);
        abandon(&mut m);
        assert!(!m.is_active(), "the path is gone");
        m.set_tool(Tool::Pen);
        assert!(matches!(
            m.double_click(Point::new(60.0, 0.0)),
            ToolOutcome::None
        ));
    }
}

/// `TOILE-105`: a stroke in flight writes nothing. The press and every
/// move answer no command, and only the release commits.
#[test]
fn a_stroke_in_flight_writes_nothing() {
    let mut m = ToolMachine::new();
    m.set_tool(Tool::Draw);
    let disp = empty_display();
    let cam = cam();
    let p0 = Point::new(0.0, 0.0);
    let mut outs = vec![m.pointer_down(p0, to_screen(&cam, p0), &[], &disp, &cam, None)];
    for i in 1..20 {
        outs.push(m.pointer_move(Point::new(i as f64 * 3.0, (i % 4) as f64)));
    }
    assert!(
        outs.iter().all(|o| matches!(o, ToolOutcome::None)),
        "a sample was sent before the release: {outs:?}"
    );
    assert!(matches!(
        m.pointer_up(Point::new(60.0, 0.0), &disp),
        ToolOutcome::Command(ToileCommand::CommitStroke { .. })
    ));
}

/// `TOILE-108`: a stroke abandoned by `Escape` or by a tool change commits
/// nothing, even when the pointer is released afterwards.
#[test]
fn an_abandoned_stroke_commits_nothing() {
    let leave: [fn(&mut ToolMachine); 2] = [
        |m| {
            m.escape();
        },
        |m| m.set_tool(Tool::Select),
    ];
    for abandon in leave {
        let mut m = ToolMachine::new();
        m.set_tool(Tool::Draw);
        let disp = empty_display();
        let cam = cam();
        let p0 = Point::new(0.0, 0.0);
        m.pointer_down(p0, to_screen(&cam, p0), &[], &disp, &cam, None);
        m.pointer_move(Point::new(10.0, 5.0));
        m.pointer_move(Point::new(20.0, 0.0));
        abandon(&mut m);
        assert!(m.live_stroke().is_none(), "the samples are gone");
        assert!(!matches!(
            m.pointer_up(Point::new(30.0, 5.0), &disp),
            ToolOutcome::Command(ToileCommand::CommitStroke { .. })
        ));
    }
}

#[test]
fn nearest_anchor_picks_closest_edge() {
    let b = Rect::new(0.0, 0.0, 100.0, 100.0);
    assert_eq!(nearest_anchor(b, Point::new(50.0, 2.0)), Anchor::Top);
    assert_eq!(nearest_anchor(b, Point::new(98.0, 50.0)), Anchor::Right);
    assert_eq!(nearest_anchor(b, Point::new(2.0, 50.0)), Anchor::Left);
    assert_eq!(nearest_anchor(b, Point::new(50.0, 98.0)), Anchor::Bottom);
}

/// `TOILE-UI-252`: a press on a resize handle that never moved commits
/// nothing. The geometry is the one the document already holds, and a
/// command for it costs a delta and an undo item for no change.
#[test]
fn press_on_a_resize_handle_without_movement_emits_no_command() {
    let bounds = Rect::new(0.0, 0.0, 100.0, 100.0);
    let disp = viewport(vec![rect_elem("a", bounds)]);
    let cam = cam();
    let mut tool = SelectTool::new();
    let sel = vec![Id::<Element>::from_text("a".into())];
    let se_world = Point::new(100.0, 100.0);
    let out = tool.pointer_down(se_world, to_screen(&cam, se_world), &sel, &disp, &cam, None);
    assert!(matches!(out, SelectOutcome::None));
    assert!(tool.is_dragging());
    assert!(matches!(
        tool.pointer_up(se_world, &disp),
        SelectOutcome::None
    ));
}

/// `TOILE-UI-252`, the rotate handle of a group: the same press, the same
/// silence.
#[test]
fn press_on_the_rotate_handle_without_movement_emits_no_command() {
    let bounds = Rect::new(-50.0, -50.0, 50.0, 50.0);
    let disp = viewport(vec![
        member_elem("m", bounds, "a"),
        group_node("a", bounds, None),
    ]);
    let cam = cam();
    let mut tool = SelectTool::new();
    let sel = vec![Id::<Element>::from_text("a".into())];
    let screen_b = world_rect_to_screen(bounds, &cam);
    let rot_screen = rotate_handle_point(screen_b);
    let rot_world = cam.screen_to_world() * rot_screen;
    let out = tool.pointer_down(rot_world, rot_screen, &sel, &disp, &cam, None);
    assert!(matches!(out, SelectOutcome::None));
    assert!(tool.is_dragging());
    assert!(matches!(
        tool.pointer_up(rot_world, &disp),
        SelectOutcome::None
    ));
}

/// A group turns by its rotate handle, the one handle left on the board.
#[test]
fn drag_rotate_handle_emits_rotate() {
    let bounds = Rect::new(-50.0, -50.0, 50.0, 50.0);
    let disp = viewport(vec![
        member_elem("m", bounds, "a"),
        group_node("a", bounds, None),
    ]);
    let cam = cam();
    let mut tool = SelectTool::new();
    let sel = vec![Id::<Element>::from_text("a".into())];
    // Rotate handle sits above the top-center in screen space.
    let screen_b = world_rect_to_screen(bounds, &cam);
    let rot_screen = rotate_handle_point(screen_b);
    // The world point under that screen position (start angle reference).
    let rot_world = cam.screen_to_world() * rot_screen;
    let out = tool.pointer_down(rot_world, rot_screen, &sel, &disp, &cam, None);
    assert!(matches!(out, SelectOutcome::None));
    // Move the pointer to the element's right (world +x from center) -> the
    // vector angle changes from "straight up" to "straight right": +90 deg.
    let up = tool.pointer_up(Point::new(60.0, 0.0), &disp);
    match up {
        SelectOutcome::Command(ToileCommand::RotateElement { id, radians }) => {
            assert_eq!(id, Id::<Element>::from_text("a".into()));
            assert!((radians.get() - std::f64::consts::FRAC_PI_2).abs() < 1e-6);
        }
        other => panic!("expected RotateElement, got {other:?}"),
    }
}

/// `TOILE-UI-231`: a locked element never contributes to the selection box,
/// even when an id list puts it there (select-all).
#[test]
fn selection_bounds_skips_a_locked_element() {
    let mut disp = viewport(vec![
        rect_elem("a", Rect::new(0.0, 0.0, 10.0, 10.0)),
        rect_elem("b", Rect::new(40.0, 0.0, 50.0, 10.0)),
    ]);
    if let DisplayNode::Element(e) = &mut disp.nodes[0] {
        e.locked = crate::message::LockState::Locked;
    }

    // A locked-only selection wears no box.
    assert_eq!(
        selection_bounds(&[Id::<Element>::from_text("a".into())], &disp),
        None
    );
    // A mixed selection's box covers the unlocked element alone.
    let both = selection_bounds(
        &[
            Id::<Element>::from_text("a".into()),
            Id::<Element>::from_text("b".into()),
        ],
        &disp,
    )
    .expect("box");
    assert_eq!(both, Rect::new(40.0, 0.0, 50.0, 10.0));
}

/// `TOILE-UI-446`, the committing half: the pen fixes no stroke colour, so
/// each screen paints the stroke in the ink of the ground it shows.
#[test]
fn the_pen_commits_a_stroke_with_no_colour_of_its_own() {
    let mut m = ToolMachine::new();
    m.set_tool(Tool::Draw);
    let disp = empty_display();
    let cam = cam();
    let p0 = Point::new(0.0, 0.0);
    m.pointer_down(p0, to_screen(&cam, p0), &[], &disp, &cam, None);
    m.pointer_move(Point::new(10.0, 5.0));
    match m.pointer_up(Point::new(30.0, 5.0), &disp) {
        ToolOutcome::Command(ToileCommand::CommitStroke { style, .. }) => {
            assert_eq!(style.stroke, None, "the ink follows the ground");
            assert!(style.stroke_w.get() >= 2.0, "the line keeps its weight");
        }
        other => panic!("expected CommitStroke, got {other:?}"),
    }
}
