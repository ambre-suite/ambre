use crate::message::{DisplayConnector, ElementStyle, EndCaps};

use super::*;
use crate::ui::viewport::ViewportTransform;
use ambre_core::{Board, Px};

/// The pointer's reach under a camera at zoom 1.
fn pick() -> Px<Board> {
    crate::ui::hit::pick_floor(&ViewportTransform::default())
}

fn line(a: (f64, f64), b: (f64, f64)) -> BezPath {
    let mut p = BezPath::new();
    p.move_to(a);
    p.line_to(b);
    p
}

fn conn(id: &str, path: BezPath, label: &str) -> DisplayNode {
    DisplayNode::Connector(DisplayConnector {
        id: Id::<Connector>::from_text(id.to_owned()),
        path,
        path_type: Default::default(),
        style: ElementStyle::default(),
        arrows: EndCaps {
            start: crate::message::Cap::Plain,
            end: crate::message::Cap::Arrow,
        },
        label: label.to_owned(),
    })
}

/// A straight arrow anchors its caption at the midpoint.
#[test]
fn a_straight_arrow_anchors_at_its_midpoint() {
    let p = label_anchor(&line((0.0, 0.0), (100.0, 0.0))).expect("anchored");
    assert!((p.x - 50.0).abs() < 0.5, "x was {}", p.x);
    assert!((p.y).abs() < 0.5, "y was {}", p.y);
}

/// An elbow anchors half-way along the run, not half-way between the ends:
/// the two legs are measured, so the anchor lands on the path itself.
#[test]
fn an_elbow_anchors_half_way_along_the_run() {
    let mut p = BezPath::new();
    p.move_to((0.0, 0.0));
    p.line_to((100.0, 0.0));
    p.line_to((100.0, 100.0));
    let a = label_anchor(&p).expect("anchored");
    // Total run is 200; the halfway point is the corner itself.
    assert!((a.x - 100.0).abs() < 0.5, "x was {}", a.x);
    assert!(a.y.abs() < 0.5, "y was {}", a.y);
}

/// `TOILE-UI-400`: an empty path has no caption anchor: nothing is routed,
/// nothing is placed.
#[test]
fn an_empty_path_anchors_nothing() {
    assert!(label_anchor(&BezPath::new()).is_none());
}

/// A click on the arrow's line picks it; one a shape away does not.
#[test]
fn a_click_on_the_line_picks_the_arrow() {
    let nodes = vec![conn("c1", line((0.0, 0.0), (100.0, 0.0)), "")];
    assert_eq!(
        connector_at(&nodes, Point::new(50.0, 1.0), pick()),
        Some(Id::<Connector>::from_text("c1".into()))
    );
    assert_eq!(connector_at(&nodes, Point::new(50.0, 40.0), pick()), None);
}

/// A caption is part of its arrow's click target. A click on the words picks
/// the arrow, which is how the caption is re-opened for editing.
#[test]
fn a_click_on_the_caption_picks_the_arrow() {
    let far = Point::new(50.0, 10.0); // clear of the line, inside the box
    let captioned = vec![conn("c1", line((0.0, 0.0), (100.0, 0.0)), "owns")];
    assert_eq!(
        connector_at(&captioned, far, pick()),
        Some(Id::<Connector>::from_text("c1".into()))
    );
    // The same box on an uncaptioned arrow is not a target: an empty
    // caption paints nothing, so nothing there is clickable.
    let bare = vec![conn("c1", line((0.0, 0.0), (100.0, 0.0)), "")];
    assert_eq!(connector_at(&bare, far, pick()), None);
}

/// Two arrows overlapping at a point: the later one in the paint order wins,
/// like the element pick.
#[test]
fn the_top_most_arrow_wins() {
    let nodes = vec![
        conn("under", line((0.0, 0.0), (100.0, 0.0)), ""),
        conn("over", line((0.0, 0.0), (100.0, 0.0)), ""),
    ];
    assert_eq!(
        connector_at(&nodes, Point::new(50.0, 0.0), pick()),
        Some(Id::<Connector>::from_text("over".into()))
    );
}
