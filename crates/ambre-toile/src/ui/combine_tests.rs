//! Tests of what a combination takes and sends.

use kurbo::{Affine, BezPath, Rect};

use super::*;
use crate::message::{Body, ElementKind, ElementStyle, FlowShape, ShapeKind};

fn eid(s: &str) -> Id<Element> {
    Id::from_text(s.to_owned())
}

fn element(id: &str, geom: DisplayGeom, locked: LockState) -> DisplayElement {
    DisplayElement {
        id: eid(id),
        kind: ElementKind::Shape(ShapeKind::Rect),
        transform: Affine::IDENTITY,
        bounds: Rect::new(0.0, 0.0, 10.0, 10.0),
        locked,
        style: ElementStyle::default(),
        geom,
        link: None,
        group: None,
        frame: None,
        laid: None,
        placed_by: Default::default(),
    }
}

fn path(svg: &str) -> DisplayGeom {
    DisplayGeom::Path(BezPath::from_svg(svg).expect("a path"))
}

/// `TOILE-UI-573`: each kind of shape with a closed outline counts. A line, an
/// open path, a note and a locked shape do not.
#[test]
fn two_closed_and_unlocked_shapes_combine() {
    let open = LockState::Unlocked;
    let base = element("base", DisplayGeom::Rect(Body::default()), open);
    let combines = |geom, locked| {
        let ids = [eid("base"), eid("other")];
        let selected = [base.clone(), element("other", geom, locked)];
        let answer = Combinable::of(&ids, &selected);
        let sent = command_for(UNITE, &ids, &selected).expect("a combination");
        assert_eq!(sent.is_empty(), answer == Combinable::No);
        answer
    };
    for geom in [
        DisplayGeom::Ellipse(Body::default()),
        DisplayGeom::Triangle(Body::default()),
        DisplayGeom::Flow(FlowShape::Diamond, Body::default()),
        path("M0 0 L9 0 L9 9 Z"),
        path("M0 0 L9 0 L9 9 L0 0"),
    ] {
        assert_eq!(combines(geom.clone(), open), Combinable::Yes);
        assert_eq!(combines(geom, LockState::Locked), Combinable::No);
    }
    for geom in [
        path("M0 0 L9 9"),
        path("M0 0 L9 0 L9 9"),
        path("M0 0 L9 0 L9 9 Z M20 20 L30 30"),
        DisplayGeom::Sticky(Body::default()),
        DisplayGeom::Group,
    ] {
        assert_eq!(combines(geom, open), Combinable::No);
    }
    assert_eq!(
        Combinable::of(&[eid("base")], std::slice::from_ref(&base)),
        Combinable::No,
        "one shape has nothing to combine with"
    );
}

/// `TOILE-FEAT-018`: each entry sends its own rule, over the whole selection.
#[test]
fn each_entry_sends_its_rule() {
    let ids = [eid("a"), eid("b")];
    let rect = |id| element(id, DisplayGeom::Rect(Body::default()), LockState::Unlocked);
    let selected = [rect("a"), rect("b")];
    let sent = ALL.map(|id| {
        let sent = command_for(id, &ids, &selected).expect("a combination");
        let [
            ToileCommand::BooleanOp {
                op,
                ids: on,
                sources: Sources::Consume,
                ..
            },
        ] = sent.as_slice()
        else {
            panic!("{id:?} sent {sent:?}")
        };
        assert_eq!(*on, ids);
        *op
    });
    let wanted = [
        BoolOp::Union,
        BoolOp::Intersect,
        BoolOp::Subtract,
        BoolOp::Exclude,
    ];
    assert_eq!(sent, wanted);
    assert!(command_for(super::super::menu::GROUP, &ids, &selected).is_none());
}
