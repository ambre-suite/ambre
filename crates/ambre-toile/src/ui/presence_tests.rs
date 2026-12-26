use super::*;
use crate::message::{
    DisplayElement, DisplayGeom, ElementKind, ElementStyle, ShapeKind, StrokePoint,
};
use ambre_bus::{Instant, PageLoad};
use ambre_core::{Board, Px, StoredBoard};
use ambre_draw::testing::{DrawOp, RecordingSurface};

fn user(seed: u8) -> Id<User> {
    Id::<User>::from_bytes([seed; 16])
}

fn elem(id: &str, bounds: Rect) -> DisplayNode {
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

fn vp_with(nodes: Vec<DisplayNode>) -> DisplayViewport {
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

fn cam() -> ViewportTransform {
    ViewportTransform::new(ambre_draw::Size::new(1000.0, 800.0))
}

fn paint(cursors: &PeerCursors, vp: &DisplayViewport) -> RecordingSurface {
    paint_at(cursors, vp, Instant::<PageLoad>::new(0.0))
}

/// Paint at a frame clock, for the trail's age fade.
fn paint_at(
    cursors: &PeerCursors,
    vp: &DisplayViewport,
    now: Instant<PageLoad>,
) -> RecordingSurface {
    let mut surface = RecordingSurface::new();
    let mut font_cx = FontContext::new();
    let mut tc = TextCache::new();
    cursors.paint(&mut surface, vp, &cam(), &mut font_cx, &mut tc, now);
    surface
}

/// Adopt a one-peer live set at clock zero, the shape every test below used
/// before the set replaced the per-peer update (`PRESENCE-009`).
fn adopt_one(cursors: &mut PeerCursors, user_id: Id<User>, presence: PresencePayload) {
    cursors.adopt(
        vec![PresenceUpdate { user_id, presence }],
        Instant::<PageLoad>::new(0.0),
    );
}

#[test]
fn empty_paints_nothing_and_is_empty() {
    let cursors = PeerCursors::default();
    assert!(cursors.is_empty());
    let s = paint(&cursors, &vp_with(vec![]));
    assert!(s.ops().is_empty());
    assert!(s.transforms_balanced());
}

#[test]
fn cursor_draws_arrow_and_label_chip() {
    let mut cursors = PeerCursors::default();
    adopt_one(
        &mut cursors,
        user(3),
        PresencePayload {
            cursor: Some(Point::new(0.0, 0.0)),
            ..Default::default()
        },
    );
    assert!(!cursors.is_empty());
    let s = paint(&cursors, &vp_with(vec![]));
    // Arrow is one filled path; the chip is one filled rect; the label is a
    // glyph run.
    assert_eq!(s.count(|o| matches!(o, DrawOp::FillPath { .. })).get(), 1);
    assert_eq!(s.count(|o| matches!(o, DrawOp::FillRect { .. })).get(), 1);
    assert_eq!(s.count(|o| matches!(o, DrawOp::Glyphs { .. })).get(), 1);
}

#[test]
fn selection_ghosts_outline_visible_elements_only() {
    let mut cursors = PeerCursors::default();
    adopt_one(
        &mut cursors,
        user(5),
        PresencePayload {
            // "a" is on-board, the cull dropped "gone" -> only one box.
            selection: vec![
                Id::<Element>::from_text("a".into()),
                Id::<Element>::from_text("gone".into()),
            ],
            ..Default::default()
        },
    );
    let vp = vp_with(vec![elem("a", Rect::new(0.0, 0.0, 50.0, 50.0))]);
    let s = paint(&cursors, &vp);
    assert_eq!(s.count(|o| matches!(o, DrawOp::StrokeRect { .. })).get(), 1);
}

/// `PRESENCE-010`: a remote pointer that jumps is painted at its new
/// sample at once, exactly where a peer seen there first is painted.
#[test]
fn a_remote_pointer_that_jumps_snaps_to_its_new_sample() {
    let at = |x: f64| PresencePayload {
        cursor: Some(Point::new(x, x)),
        ..Default::default()
    };
    // The arrow's path is not recorded, so the name chip's placement
    // stands for the pointer's.
    let painted = |cursors: &PeerCursors| paint(cursors, &vp_with(vec![])).ops().to_vec();
    let mut jumped = PeerCursors::default();
    adopt_one(&mut jumped, user(4), at(0.0));
    let start = painted(&jumped);
    adopt_one(&mut jumped, user(4), at(900.0));
    let mut fresh = PeerCursors::default();
    adopt_one(&mut fresh, user(4), at(900.0));

    assert_eq!(painted(&jumped), painted(&fresh));
    assert_ne!(painted(&jumped), start, "the pointer moved");
}

/// `PRESENCE-007`: a selection anchor names an element, never a position
/// in the board. After a structural edit deletes one element, inserts
/// another before it and moves it, the ghost still outlines that element.
#[test]
fn a_selection_anchor_survives_a_structural_edit() {
    let mut cursors = PeerCursors::default();
    adopt_one(
        &mut cursors,
        user(5),
        PresencePayload {
            selection: vec![Id::<Element>::from_text("b".into())],
            ..Default::default()
        },
    );
    let moved = Rect::new(200.0, 200.0, 260.0, 240.0);
    let before = vp_with(vec![
        elem("a", Rect::new(0.0, 0.0, 50.0, 50.0)),
        elem("b", Rect::new(100.0, 0.0, 150.0, 50.0)),
    ]);
    let after = vp_with(vec![
        elem("c", Rect::new(0.0, 0.0, 30.0, 30.0)),
        elem("b", moved),
    ]);
    let ghosts = |vp: &DisplayViewport| -> Vec<DrawOp> {
        paint(&cursors, vp)
            .ops()
            .iter()
            .filter(|o| matches!(o, DrawOp::StrokeRect { .. }))
            .cloned()
            .collect()
    };

    assert_eq!(ghosts(&before).len(), 1);
    assert_eq!(ghosts(&after), ghosts(&vp_with(vec![elem("b", moved)])));
    assert_ne!(ghosts(&after), ghosts(&before), "the ghost followed it");
}

#[test]
fn live_stroke_draws_a_polyline() {
    let mut cursors = PeerCursors::default();
    let sp = |x: f32, y: f32| {
        StrokePoint::full_pressure(Px::<StoredBoard>::new(x), Px::<StoredBoard>::new(y))
    };
    adopt_one(
        &mut cursors,
        user(9),
        PresencePayload {
            live_stroke: Some(vec![sp(0.0, 0.0), sp(10.0, 10.0), sp(20.0, 5.0)]),
            ..Default::default()
        },
    );
    let s = paint(&cursors, &vp_with(vec![]));
    assert_eq!(s.count(|o| matches!(o, DrawOp::StrokePath { .. })).get(), 1);
}

#[test]
fn laser_accumulates_a_fading_trail_and_clears_on_lift() {
    let mut cursors = PeerCursors::default();
    // Three successive laser samples -> a 3-point trail -> 2 faded segments.
    for i in 0..3 {
        adopt_one(
            &mut cursors,
            user(11),
            PresencePayload {
                laser: Some(Point::new(i as f64 * 10.0, 0.0)),
                ..Default::default()
            },
        );
    }
    let s = paint(&cursors, &vp_with(vec![]));
    assert_eq!(s.count(|o| matches!(o, DrawOp::StrokeLine { .. })).get(), 2);

    // Lifting the highlighter (laser = None) clears the trail.
    adopt_one(&mut cursors, user(11), PresencePayload::default());
    let s = paint(&cursors, &vp_with(vec![]));
    assert_eq!(s.count(|o| matches!(o, DrawOp::StrokeLine { .. })).get(), 0);
}

/// TOILE-UI-075 / TOILE-185: the overlay drops a peer absent from the live
/// set, trail included. No departure signal exists anywhere, so the set is
/// the whole answer (`PRESENCE-009`).
#[test]
fn a_peer_absent_from_the_set_stops_being_painted() {
    let mut cursors = PeerCursors::default();
    let (a, b) = (user(1), user(2));
    let at = |x: f64| PresencePayload {
        cursor: Some(Point::new(x, 0.0)),
        laser: Some(Point::new(x, 1.0)),
        ..Default::default()
    };
    cursors.adopt(
        vec![
            PresenceUpdate {
                user_id: a,
                presence: at(0.0),
            },
            PresenceUpdate {
                user_id: b,
                presence: at(10.0),
            },
        ],
        Instant::<PageLoad>::new(0.0),
    );
    assert_eq!(
        paint(&cursors, &vp_with(vec![]))
            .count(|o| matches!(o, DrawOp::FillPath { .. }))
            .get(),
        2,
        "one arrow per live peer"
    );

    // Bob left: the next set carries Alice alone.
    cursors.adopt(
        vec![PresenceUpdate {
            user_id: a,
            presence: at(0.0),
        }],
        Instant::<PageLoad>::new(0.0),
    );
    let s = paint(&cursors, &vp_with(vec![]));
    assert_eq!(
        s.count(|o| matches!(o, DrawOp::FillPath { .. })).get(),
        1,
        "the departed peer is gone"
    );

    // And an empty set paints nothing at all.
    cursors.adopt(Vec::new(), Instant::<PageLoad>::new(0.0));
    assert!(cursors.is_empty());
    assert!(paint(&cursors, &vp_with(vec![])).ops().is_empty());
}

/// TOILE-UI-077: the trail fades by age. A highlighter held still keeps
/// sending the same point, and the trail must still melt away.
#[test]
fn a_still_highlighter_fades_out() {
    let mut cursors = PeerCursors::default();
    for _ in 0..3 {
        cursors.adopt(
            vec![PresenceUpdate {
                user_id: user(7),
                presence: PresencePayload {
                    laser: Some(Point::new(5.0, 5.0)),
                    ..Default::default()
                },
            }],
            Instant::<PageLoad>::new(0.0),
        );
    }
    // Read at the sample clock: the segments are there.
    assert_eq!(
        paint_at(&cursors, &vp_with(vec![]), Instant::<PageLoad>::new(0.0))
            .count(|o| matches!(o, DrawOp::StrokeLine { .. }))
            .get(),
        2
    );
    // Read a fade later, with no new sample: the painter draws nothing.
    assert_eq!(
        paint_at(
            &cursors,
            &vp_with(vec![]),
            Instant::<PageLoad>::new(LASER_FADE.get() + 1.0)
        )
        .count(|o| matches!(o, DrawOp::StrokeLine { .. }))
        .get(),
        0,
        "an aged trail is not painted"
    );
    assert_eq!(
        laser_alpha(Instant::<PageLoad>::new(0.0), Instant::<PageLoad>::new(0.0)),
        ambre_core::Bounded::<ambre_core::Opacity>::OPAQUE
    );
    assert_eq!(
        laser_alpha(
            Instant::<PageLoad>::new(0.0),
            Instant::<PageLoad>::new(LASER_FADE.get())
        ),
        ambre_core::Bounded::<ambre_core::Opacity>::TRANSPARENT
    );
    // A sample from the future reads as fresh, never as invisible.
    assert_eq!(
        laser_alpha(
            Instant::<PageLoad>::new(100.0),
            Instant::<PageLoad>::new(0.0)
        ),
        ambre_core::Bounded::<ambre_core::Opacity>::OPAQUE
    );
}

/// `TOILE-UI-403`: a clock that reads no number never yields an alpha
/// outside the unit range. The age reads as none, so the segment reads as
/// fresh.
#[test]
fn a_laser_alpha_stays_in_range_on_a_nan_clock() {
    let nan = Instant::<PageLoad>::new(f64::NAN);
    for (at, now) in [
        (nan, Instant::<PageLoad>::new(0.0)),
        (Instant::<PageLoad>::new(0.0), nan),
    ] {
        assert_eq!(
            laser_alpha(at, now),
            ambre_core::Bounded::<ambre_core::Opacity>::OPAQUE
        );
    }
}

/// TOILE-UI-076: the chip reads the name the sample carried, and falls back
/// to the short handle when it carried none -- or a blank one.
#[test]
fn the_label_is_the_name_the_sample_carried() {
    let id = user(42);
    let ada = Validated::<DisplayName>::parse("Ada").unwrap();
    assert_eq!(
        peer_label(&id, Some(&ada)).as_str(),
        format!("Ada ({})", ambre_core::display_handle(&id).as_str())
    );
    assert_eq!(peer_label(&id, None), ambre_core::display_handle(&id));
    assert_eq!(ambre_core::display_handle(&id).as_str().len(), 8);
}

/// TOILE-UI-073: a sample goes out when it changed, and otherwise only on
/// the heartbeat. The heartbeat keeps this peer in the others' live set.
#[test]
fn a_sample_is_sent_on_a_change_or_on_the_heartbeat() {
    let mut sender = PresenceSender::default();
    let at = |x: f64| PresencePayload {
        cursor: Some(Point::new(x, 0.0)),
        ..Default::default()
    };
    assert!(
        sender.due(at(0.0), Instant::<PageLoad>::new(0.0)).is_some(),
        "the first sample sends"
    );
    assert!(
        sender.due(at(0.0), Instant::<PageLoad>::new(1.0)).is_none(),
        "an unchanged sample waits for the heartbeat"
    );
    assert!(
        sender.due(at(1.0), Instant::<PageLoad>::new(2.0)).is_some(),
        "a moved pointer sends at once"
    );
    assert!(
        sender
            .due(
                at(1.0),
                Instant::<PageLoad>::new(2.0 + PRESENCE_HEARTBEAT.get())
            )
            .is_some(),
        "an idle peer still says it is there"
    );
    // A document swap forgets the last sample, so the new board sends
    // afresh.
    sender.reset();
    assert!(
        sender
            .due(
                at(1.0),
                Instant::<PageLoad>::new(2.0 + PRESENCE_HEARTBEAT.get())
            )
            .is_some()
    );
}

/// `PRESENCE-004`: a name decides nothing. Two peers under one name are
/// two cursors in their own colours, and a peer that renames itself keeps
/// its colour.
#[test]
fn a_peer_name_decides_neither_identity_nor_colour() {
    let sample = |seed: u8, name: &str| PresenceUpdate {
        user_id: user(seed),
        presence: PresencePayload {
            name: ambre_core::Validated::<ambre_core::DisplayName>::parse(name).ok(),
            cursor: Some(Point::new(f64::from(seed), 0.0)),
            ..Default::default()
        },
    };
    let painted = |peers: Vec<PresenceUpdate>| {
        let mut cursors = PeerCursors::default();
        cursors.adopt(peers, Instant::<PageLoad>::new(0.0));
        paint(&cursors, &vp_with(vec![]))
    };

    let twins = painted(vec![sample(1, "Ada"), sample(2, "Ada")]);
    assert_eq!(
        twins.count(|o| matches!(o, DrawOp::FillPath { .. })).get(),
        2,
        "one arrow per peer"
    );
    let colours = twins.fill_colors();
    assert!(colours.contains(&peer_color(&user(1))), "{colours:?}");
    assert!(colours.contains(&peer_color(&user(2))), "{colours:?}");
    assert_eq!(
        painted(vec![sample(1, "Ada")]).fill_colors(),
        painted(vec![sample(1, "Grace")]).fill_colors()
    );
}

#[test]
fn two_peers_get_distinct_colours() {
    let mut cursors = PeerCursors::default();
    cursors.adopt(
        vec![
            PresenceUpdate {
                user_id: user(1),
                presence: PresencePayload {
                    cursor: Some(Point::new(0.0, 0.0)),
                    ..Default::default()
                },
            },
            PresenceUpdate {
                user_id: user(2),
                presence: PresencePayload {
                    cursor: Some(Point::new(5.0, 5.0)),
                    ..Default::default()
                },
            },
        ],
        Instant::<PageLoad>::new(0.0),
    );
    let s = paint(&cursors, &vp_with(vec![]));
    // Two arrows, each its own peer colour.
    let colors = s.fill_colors();
    assert_eq!(
        s.count(|o| matches!(o, DrawOp::FillPath { .. })).get(),
        2,
        "one arrow per peer"
    );
    // The two chip fills use two different peer colours.
    assert!(colors.len() >= 2, "distinct peer colours: {colors:?}");
}

/// `TOILE-320`, audit `W446`: a peer that sends a long selection draws its
/// first ghosts alone. The boxes of the frame are indexed once, so the
/// ghosts cost the selection and the nodes, never their product.
#[test]
fn a_long_selection_draws_its_ghosts_up_to_the_bound() {
    let bound = usize::try_from(PRESENCE_MAX_GHOSTS.get()).expect("fits");
    let nodes: Vec<DisplayNode> = (0..bound + 10)
        .map(|at| elem(&format!("e{at}"), Rect::new(0.0, 0.0, 10.0, 10.0)))
        .collect();
    let selection = (0..bound + 10)
        .map(|at| Id::<Element>::from_text(format!("e{at}")))
        .collect();
    let mut cursors = PeerCursors::default();
    adopt_one(
        &mut cursors,
        user(7),
        PresencePayload {
            selection,
            ..Default::default()
        },
    );
    let s = paint(&cursors, &vp_with(nodes));
    assert_eq!(
        s.count(|o| matches!(o, DrawOp::StrokeRect { .. })).get(),
        u32::try_from(bound).expect("fits")
    );
}
