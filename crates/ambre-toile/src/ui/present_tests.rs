use super::*;
use crate::message::SnapElement;
use ambre_bus::{Instant, PageLoad};
use ambre_core::Rgba;
use ambre_core::id::{Element, Id};
use ambre_draw::{Rect, Size};

fn snap(id: &str, bounds: Rect) -> SnapElement {
    SnapElement {
        id: Id::<Element>::from_text(id.to_owned()),
        bounds,
        rotation: ambre_core::Radians::ZERO,
        opacity: ambre_core::Bounded::<ambre_core::Opacity>::new(1.0).unwrap(),
        fill: Some(Rgba::from_bits(0x0000_00FF)),
    }
}

fn cam(cx: f64, cy: f64, zoom: f64) -> ViewportTransform {
    ViewportTransform {
        center: Point::new(cx, cy),
        zoom: ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(zoom),
        size: Size::new(1000.0, 800.0),
    }
}

fn transition() -> Transition {
    let from = FrameSnapshot {
        elements: vec![snap("shared", Rect::new(0.0, 0.0, 10.0, 10.0))],
    };
    let to = FrameSnapshot {
        elements: vec![
            snap("shared", Rect::new(100.0, 100.0, 110.0, 110.0)),
            snap("new", Rect::new(200.0, 200.0, 210.0, 210.0)),
        ],
    };
    Transition::new(
        cam(0.0, 0.0, 1.0),
        Point::new(105.0, 105.0),
        ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(2.0),
        from,
        to,
        std::time::Duration::from_millis(300),
    )
}

#[test]
fn start_frame_holds_source_camera_and_content() {
    let mut t = transition();
    let f = t.advance(Instant::<PageLoad>::new(1000.0));
    // t = 0: camera is exactly the source, no progress yet.
    assert_eq!(f.cam.center, Point::new(0.0, 0.0));
    assert_eq!(f.cam.zoom.get(), 1.0);
    assert_eq!(f.phase, TransitionPhase::Running);
    // The shared element sits at its source bounds; the new element is fully
    // transparent (fade-in at t=0).
    let shared = f
        .overrides
        .iter()
        .find(|a| a.id == Id::<Element>::from_text("shared".into()))
        .unwrap();
    assert_eq!(shared.bounds, Rect::new(0.0, 0.0, 10.0, 10.0));
    let new = f
        .overrides
        .iter()
        .find(|a| a.id == Id::<Element>::from_text("new".into()))
        .unwrap();
    assert_eq!(new.opacity.get(), 0.0);
}

#[test]
fn end_frame_lands_on_target_camera_and_content() {
    let mut t = transition();
    t.advance(Instant::<PageLoad>::new(1000.0)); // stamp start
    let f = t.advance(Instant::<PageLoad>::new(1000.0 + 300.0));
    assert_eq!(
        f.phase,
        TransitionPhase::Done,
        "the transition is done at its full duration"
    );
    // Camera reached the fit target exactly.
    assert_eq!(f.cam.center, Point::new(105.0, 105.0));
    assert!((f.cam.zoom.get() - 2.0).abs() < 1e-9);
    // The shared element reached its target bounds; the new element is fully
    // opaque.
    let shared = f
        .overrides
        .iter()
        .find(|a| a.id == Id::<Element>::from_text("shared".into()))
        .unwrap();
    assert_eq!(shared.bounds, Rect::new(100.0, 100.0, 110.0, 110.0));
    let new = f
        .overrides
        .iter()
        .find(|a| a.id == Id::<Element>::from_text("new".into()))
        .unwrap();
    assert!((new.opacity.get() - 1.0).abs() < 1e-6);
}

#[test]
fn midpoint_tweens_between_endpoints() {
    let mut t = transition();
    t.advance(Instant::<PageLoad>::new(0.0)); // start at 0
    let f = t.advance(Instant::<PageLoad>::new(150.0)); // half of 300 ms
    assert_eq!(f.phase, TransitionPhase::Running);
    // Eased 0.5 == 0.5, so the shared element sits at the geometric midpoint
    // and the camera is halfway to the target.
    let shared = f
        .overrides
        .iter()
        .find(|a| a.id == Id::<Element>::from_text("shared".into()))
        .unwrap();
    assert_eq!(shared.bounds, Rect::new(50.0, 50.0, 60.0, 60.0));
    assert_eq!(f.cam.center, Point::new(52.5, 52.5));
    assert!((f.cam.zoom.get() - 1.5).abs() < 1e-9);
}

#[test]
fn zero_duration_snaps_immediately() {
    let from = FrameSnapshot::default();
    let to = FrameSnapshot {
        elements: vec![snap("x", Rect::new(0.0, 0.0, 5.0, 5.0))],
    };
    let mut t = Transition::new(
        cam(0.0, 0.0, 1.0),
        Point::new(10.0, 10.0),
        ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(3.0),
        from,
        to,
        std::time::Duration::ZERO,
    );
    let f = t.advance(Instant::<PageLoad>::new(42.0));
    assert_eq!(
        f.phase,
        TransitionPhase::Done,
        "a zero-duration transition is done on first advance"
    );
    assert_eq!(f.cam.center, Point::new(10.0, 10.0));
}

/// `TOILE-UI-085`: the cull a transition asks for covers both ends of the
/// glide. An element only the previous slide holds therefore stays in the
/// visible set. Its fade-out runs to the end, instead of stopping the frame
/// the camera leaves it.
#[test]
fn the_covering_cull_holds_both_ends_of_the_glide() {
    let from = cam(0.0, 0.0, 1.0);
    let t = Transition::new(
        from,
        Point::new(4000.0, 0.0),
        ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(1.0),
        FrameSnapshot::default(),
        FrameSnapshot::default(),
        std::time::Duration::from_millis(300),
    );
    let covering = t.covering_viewport(&from);
    let half_w = covering.size.width / (2.0 * covering.zoom.get());
    let (left, right) = (covering.center.x - half_w, covering.center.x + half_w);
    let start_left = from.center.x - from.size.width / (2.0 * from.zoom.get());
    let end_right = 4000.0 + from.size.width / 2.0;
    assert!(
        left <= start_left && right >= end_right,
        "the cull dropped one end: {left}..{right}"
    );
}
