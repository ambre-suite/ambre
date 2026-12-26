use crate::message::{
    Anchor, DisplayConnector, DisplayElement, DisplayGeom, ElementKind, ElementStyle, EndCaps,
    ShapeKind, Viewport,
};
use ambre_draw::{Affine, Rect};

use super::*;

fn line(a: (f64, f64), b: (f64, f64)) -> BezPath {
    let mut p = BezPath::new();
    p.move_to(a);
    p.line_to(b);
    p
}

fn rect(id: &str, b: Rect) -> DisplayNode {
    DisplayNode::Element(DisplayElement {
        id: Id::<Element>::from_text(id.to_owned()),
        kind: ElementKind::Shape(ShapeKind::Rect),
        transform: Affine::IDENTITY,
        bounds: b,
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

fn arrow(id: &str, path: BezPath) -> DisplayNode {
    DisplayNode::Connector(DisplayConnector {
        id: Id::<Connector>::from_text(id.to_owned()),
        path,
        path_type: Default::default(),
        style: ElementStyle::default(),
        arrows: EndCaps {
            start: crate::message::Cap::Plain,
            end: crate::message::Cap::Arrow,
        },
        label: String::new(),
    })
}

fn viewport(nodes: Vec<DisplayNode>) -> DisplayViewport {
    DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: Px::<Board>::new(20.0),
        ground: crate::message::BoardGround::Theme,
        viewport: Viewport::default(),
        reactions: Default::default(),
        pins: Vec::new(),
        slides: Default::default(),
        nodes,
    }
}

/// `TOILE-UI-351`: the handles sit at the two ends of the routed path,
/// whatever runs between them.
#[test]
fn the_handles_sit_at_the_two_ends() {
    let mut p = BezPath::new();
    p.move_to((0.0, 0.0));
    p.line_to((100.0, 0.0));
    p.line_to((100.0, 100.0));
    let (from, to) = endpoints(&p).expect("routed");
    assert_eq!(from, Point::new(0.0, 0.0));
    assert_eq!(to, Point::new(100.0, 100.0));
}

/// A press near an end grabs that end. One in the middle of the arrow grabs
/// neither, so a click on the line selects instead of re-aiming.
#[test]
fn a_press_grabs_the_nearer_end() {
    let p = line((0.0, 0.0), (100.0, 0.0));
    assert_eq!(
        handle_at(&p, Point::new(2.0, 1.0), Px::<Board>::new(6.0)),
        Some(End::From)
    );
    assert_eq!(
        handle_at(&p, Point::new(98.0, 1.0), Px::<Board>::new(6.0)),
        Some(End::To)
    );
    assert_eq!(
        handle_at(&p, Point::new(50.0, 0.0), Px::<Board>::new(6.0)),
        None
    );
}

/// A re-aim released over a shape moves the dragged end there, on the side
/// the user aimed at.
#[test]
fn a_release_over_a_shape_re_aims_that_end() {
    let display = viewport(vec![
        rect("a", Rect::new(0.0, 0.0, 100.0, 100.0)),
        arrow("c", line((100.0, 50.0), (300.0, 50.0))),
    ]);
    let cmd = retarget_on_release(
        &Id::<Connector>::from_text("c".into()),
        End::To,
        &display,
        Point::new(50.0, 98.0),
        crate::ui::hit::pick_floor(&crate::ui::viewport::ViewportTransform::default()),
    );
    match cmd {
        Some(ToileCommand::RetargetConnector {
            id,
            endpoint,
            to,
            anch,
        }) => {
            assert_eq!(id, Id::<Connector>::from_text("c".into()));
            assert!(matches!(endpoint, End::To));
            assert_eq!(to, Id::<Element>::from_text("a".into()));
            assert!(matches!(anch, Anchor::Bottom), "aimed at the bottom edge");
        }
        other => panic!("expected a retarget, got {other:?}"),
    }
}

/// The four board commands an arrow answers, and the silence on the rest.
#[test]
fn an_arrow_answers_delete_and_the_z_order() {
    use super::super::menu::{BACKWARD, BRING_FRONT, COPY, DELETE, FORWARD, GROUP, SEND_BACK};
    let c = Id::<Connector>::from_text("c".into());
    assert!(matches!(
        arrow_command_for(DELETE, std::slice::from_ref(&c)).as_slice(),
        [ToileCommand::DeleteNodes { .. }]
    ));
    for (cmd, want) in [
        (BRING_FRONT, ZTarget::Front),
        (SEND_BACK, ZTarget::Back),
        (FORWARD, ZTarget::Forward),
        (BACKWARD, ZTarget::Backward),
    ] {
        match arrow_command_for(cmd, std::slice::from_ref(&c)).as_slice() {
            [ToileCommand::ReorderAll { nodes, to }] => {
                assert_eq!(nodes, &[NodeId::Connector(c.clone())]);
                assert_eq!(
                    std::mem::discriminant(to),
                    std::mem::discriminant(&want),
                    "wrong z-order target"
                );
            }
            other => panic!("expected one reorder, got {other:?}"),
        }
    }
    // Grouping and copying an arrow are not offered: an arrow alone carries
    // neither geometry nor its endpoints.
    assert!(arrow_command_for(GROUP, std::slice::from_ref(&c)).is_empty());
    assert!(arrow_command_for(COPY, std::slice::from_ref(&c)).is_empty());
}

/// `TOILE-UI-372`: a re-aim released over empty board sends nothing: an
/// arrow re-aimed at nothing is an arrow the user just broke.
#[test]
fn a_release_over_empty_board_re_aims_nothing() {
    let display = viewport(vec![arrow("c", line((0.0, 0.0), (100.0, 0.0)))]);
    assert!(
        retarget_on_release(
            &Id::<Connector>::from_text("c".into()),
            End::From,
            &display,
            Point::new(500.0, 500.0),
            crate::ui::hit::pick_floor(&crate::ui::viewport::ViewportTransform::default()),
        )
        .is_none()
    );
}
