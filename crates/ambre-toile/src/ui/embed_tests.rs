use super::*;
use crate::message::{ElementKind, ElementStyle, Viewport};
use ambre_core::{Board, Px};
use ambre_core::{Instant, PageLoad};
use ambre_draw::{Affine, Vec2};

fn approx(a: Point, b: Point) -> bool {
    (a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6
}

pub(super) fn doc_embed(
    id: &str,
    document_id: Id<Document>,
    bounds: Rect,
    rot: f64,
) -> DisplayElement {
    DisplayElement {
        id: Id::<Element>::from_text(id.to_owned()),
        kind: ElementKind::DocEmbed,
        // Rotation about the bounds' center, matching `derive.rs`.
        transform: Affine::translate(bounds.center().to_vec2())
            * Affine::rotate(rot)
            * Affine::translate(-bounds.center().to_vec2()),
        bounds,
        locked: crate::message::LockState::Unlocked,
        style: ElementStyle::default(),
        geom: DisplayGeom::DocEmbed {
            document_id,
            doc_type: DocType::Trame,
            // Never true off the CRDT: focus is view-local.
            focused: crate::message::InputFocus::Board,
        },
        link: None,
        group: None,
        frame: None,
        laid: None,
        placed_by: Default::default(),
    }
}

pub(super) fn viewport(nodes: Vec<DisplayNode>) -> DisplayViewport {
    DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: Px::<Board>::new(20.0),
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        viewport: Viewport::default(),
        nodes,
        reactions: Default::default(),
    }
}

// -- The pointer transform -------------------------------------------------

#[test]
fn child_origin_is_the_embeds_top_left() {
    let cam = ViewportTransform::new(ambre_draw::Size::new(1000.0, 800.0));
    let e = doc_embed(
        "e1",
        Id::<Document>::mint(),
        Rect::new(20.0, 10.0, 120.0, 90.0),
        0.0,
    );
    // The element's own top-left corner is the child's (0, 0), whatever the
    // camera: that is what makes a child pixel meaningful.
    let screen_tl = cam.world_to_screen() * Point::new(20.0, 10.0);
    assert!(approx(to_child_space(&e, &cam, screen_tl), Point::ZERO));
}

#[test]
fn a_child_pixel_is_a_screen_pixel() {
    let mut cam = ViewportTransform::new(ambre_draw::Size::new(1000.0, 800.0));
    cam.zoom = ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(2.5);
    let e = doc_embed(
        "e1",
        Id::<Document>::mint(),
        Rect::new(0.0, 0.0, 100.0, 100.0),
        0.0,
    );
    let a = cam.world_to_screen() * Point::new(0.0, 0.0);
    let b = Point::new(a.x + 37.0, a.y + 11.0);
    let d = to_child_space(&e, &cam, b) - to_child_space(&e, &cam, a);
    // The same zoom scales the screen and the child, so a screen-space delta
    // survives the mapping unscaled. This is why a wheel forwards verbatim.
    assert!((d.x - 37.0).abs() < 1e-6 && (d.y - 11.0).abs() < 1e-6);
}

#[test]
fn transform_survives_a_rotated_embed() {
    let cam = ViewportTransform::new(ambre_draw::Size::new(1000.0, 800.0));
    let bounds = Rect::new(0.0, 0.0, 100.0, 40.0);
    let e = doc_embed(
        "e1",
        Id::<Document>::mint(),
        bounds,
        std::f64::consts::FRAC_PI_2,
    );
    // The unrotated top-left, carried through the element's own rotation, is
    // still the child's origin. Naively subtracting `bounds.origin` in world
    // space would land somewhere else entirely.
    let world_tl = e.transform * Point::new(0.0, 0.0);
    let screen_tl = cam.world_to_screen() * world_tl;
    assert!(approx(to_child_space(&e, &cam, screen_tl), Point::ZERO));
}

#[test]
fn child_size_scales_with_zoom() {
    let mut cam = ViewportTransform::new(ambre_draw::Size::new(1000.0, 800.0));
    cam.zoom = ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(0.5);
    let e = doc_embed(
        "e1",
        Id::<Document>::mint(),
        Rect::new(0.0, 0.0, 200.0, 80.0),
        0.0,
    );
    assert_eq!(child_size(&e, &cam), Size::new(100.0, 40.0));
}

#[test]
fn screen_aabb_contains_a_rotated_quad() {
    let cam = ViewportTransform::new(ambre_draw::Size::new(1000.0, 800.0));
    // A 100x20 bar turned a quarter turn: its AABB must become 20x100. A
    // two-corner projection would report it as 100x20 still, and the clip
    // would take the whole child away.
    let e = doc_embed(
        "e1",
        Id::<Document>::mint(),
        Rect::new(0.0, 0.0, 100.0, 20.0),
        std::f64::consts::FRAC_PI_2,
    );
    let r = screen_aabb(&e, &cam);
    assert!((r.width() - 20.0).abs() < 1e-6, "width {}", r.width());
    assert!((r.height() - 100.0).abs() < 1e-6, "height {}", r.height());
}

// -- Publishing for FrameHost ---------------------------------------------

/// `TOILE-UI-096`: what the painter pushes is the exact inverse of what the
/// pointer undoes. Proving one half of the mapping while the other half
/// contradicts it is the old bug. It put a rotated embed's child straight,
/// in the wrong corner, while its pointer arrived turned.
#[test]
fn the_paint_transform_is_the_inverse_of_the_pointer_transform() {
    let bounds = Rect::new(40.0, 30.0, 240.0, 130.0);
    for rot in [0.0, 0.4, std::f64::consts::FRAC_PI_2, -1.1] {
        for zoom in [0.5, 1.0, 2.5] {
            let e = doc_embed("e", Id::<Document>::mint(), bounds, rot);
            let cam = ViewportTransform {
                zoom: ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(zoom),
                size: Size::new(800.0, 600.0),
                ..Default::default()
            };
            let paint = to_screen(&e, &cam);
            // Round-trip a handful of child pixels: paint them onto the
            // screen, then map them back the way a pointer event travels.
            for child in [
                Point::new(0.0, 0.0),
                Point::new(10.0, 4.0),
                Point::new(199.0, 99.0),
            ] {
                let back = to_child_space(&e, &cam, paint * child);
                assert!(
                    approx(back, child),
                    "rot={rot} zoom={zoom}: {child:?} came back as {back:?}"
                );
            }
        }
    }
}

/// The child's origin lands where the element's own top-left is, not where
/// its bounding box begins: the two differ the moment the embed turns.
#[test]
fn the_paint_origin_is_the_elements_corner_not_its_bounding_box() {
    let bounds = Rect::new(0.0, 0.0, 200.0, 100.0);
    let e = doc_embed("e", Id::<Document>::mint(), bounds, 0.6);
    let cam = ViewportTransform {
        size: Size::new(800.0, 600.0),
        ..Default::default()
    };
    let origin = to_screen(&e, &cam) * Point::new(0.0, 0.0);
    let aabb = screen_aabb(&e, &cam);
    assert!(
        (origin.x - aabb.x0).abs() > 1.0 || (origin.y - aabb.y0).abs() > 1.0,
        "a turned embed's corner must not be its bounding box's corner"
    );
    // And it is the element's own top-left, taken through the camera.
    let expect = cam.world_to_screen() * e.transform * Point::new(bounds.x0, bounds.y0);
    assert!(approx(origin, expect));
}

#[test]
fn only_the_focused_embed_comes_back_focused() {
    let cam = ViewportTransform::new(ambre_draw::Size::new(1000.0, 800.0));
    let (a, b) = (Id::<Document>::mint(), Id::<Document>::mint());
    let dv = viewport(vec![
        DisplayNode::Element(doc_embed("e1", a, Rect::new(0.0, 0.0, 10.0, 10.0), 0.0)),
        DisplayNode::Element(doc_embed("e2", b, Rect::new(20.0, 0.0, 30.0, 10.0), 0.0)),
    ]);
    let out = visible_embeds(&dv, &cam, Some(&Id::<Element>::from_text("e2".into())));
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].focused, crate::message::InputFocus::Board);
    assert_eq!(out[1].focused, crate::message::InputFocus::Entered);
    // The published id is the CHILD's, not the board element's: it is the key
    // into FrameHost's child views and the id the child's commands carry.
    assert_eq!(out[1].document_id, b);
}

#[test]
fn a_board_with_no_embeds_publishes_nothing() {
    let cam = ViewportTransform::new(ambre_draw::Size::new(1000.0, 800.0));
    assert!(visible_embeds(&viewport(Vec::new()), &cam, None).is_empty());
}

// -- Focus hit-test --------------------------------------------------------

#[test]
fn embed_at_picks_the_topmost_and_skips_locked() {
    let (a, b) = (Id::<Document>::mint(), Id::<Document>::mint());
    let over = Rect::new(0.0, 0.0, 50.0, 50.0);
    let mut locked = doc_embed("e3", Id::<Document>::mint(), over, 0.0);
    locked.locked = crate::message::LockState::Locked;

    // Two overlapping embeds: the later node is on top (`derive.rs` walks
    // z-order back to front).
    let dv = viewport(vec![
        DisplayNode::Element(doc_embed("e1", a, over, 0.0)),
        DisplayNode::Element(doc_embed("e2", b, over, 0.0)),
    ]);
    assert_eq!(
        embed_at(&dv, Point::new(25.0, 25.0)).map(|e| e.id.clone()),
        Some(Id::<Element>::from_text("e2".into()))
    );
    assert!(embed_at(&dv, Point::new(500.0, 500.0)).is_none());

    // A locked embed is not interactive, so it is not a focus target either
    // -- and it must not shadow the live one underneath it.
    let dv = viewport(vec![
        DisplayNode::Element(doc_embed("e1", a, over, 0.0)),
        DisplayNode::Element(locked),
    ]);
    assert_eq!(
        embed_at(&dv, Point::new(25.0, 25.0)).map(|e| e.id.clone()),
        Some(Id::<Element>::from_text("e1".into()))
    );
}

// -- Focus: the click-vs-drag arbitration ---------------------------------

fn eid(s: &str) -> Id<Element> {
    Id::<Element>::from_text(s.to_owned())
}

#[test]
fn a_click_on_an_embed_focuses_it() {
    let mut f = EmbedFocus::default();
    let at = Point::new(100.0, 100.0);
    f.on_press(Some(&eid("e1")), at);
    // Released within the slop -> a click -> focus, and focus changed.
    assert!(f.on_release(at + Vec2::new(f64::from(CLICK_SLOP.get()) - 0.5, 0.0)));
    assert_eq!(f.current(), Some(&eid("e1")));
}

#[test]
fn a_drag_from_an_embed_does_not_focus_it() {
    let mut f = EmbedFocus::default();
    let at = Point::new(100.0, 100.0);
    f.on_press(Some(&eid("e1")), at);
    // Past the slop -> a drag that moved the embed on the board -> no focus.
    assert!(!f.on_release(at + Vec2::new(f64::from(CLICK_SLOP.get()) + 0.5, 0.0)));
    assert_eq!(f.current(), None);
}

#[test]
fn a_click_outside_returns_focus_to_the_board() {
    let mut f = EmbedFocus::default();
    f.on_press(Some(&eid("e1")), Point::ZERO);
    f.on_release(Point::ZERO);
    assert_eq!(f.current(), Some(&eid("e1")));

    // A press on empty canvas arms nothing; the release blurs.
    f.on_press(None, Point::new(500.0, 500.0));
    assert!(
        f.on_release(Point::new(500.0, 500.0)),
        "blur should change focus"
    );
    assert_eq!(f.current(), None);
}

#[test]
fn a_click_on_the_already_focused_embed_is_not_rearmed() {
    let mut f = EmbedFocus::default();
    f.on_press(Some(&eid("e1")), Point::ZERO);
    f.on_release(Point::ZERO);
    // Clicking the focused embed again must not blur it. The press arms
    // nothing, since focus already sits there, so the release does nothing.
    // Otherwise the second click of a double-click would kick focus out.
    f.on_press(Some(&eid("e1")), Point::ZERO);
    assert!(
        !f.on_release(Point::ZERO),
        "focus flickered on a repeat click"
    );
    assert_eq!(f.current(), Some(&eid("e1")));
}

#[test]
fn a_drag_leaves_an_existing_focus_untouched() {
    let mut f = EmbedFocus::default();
    f.on_press(Some(&eid("e1")), Point::ZERO);
    f.on_release(Point::ZERO); // e1 focused
    // A drag starting on a DIFFERENT embed moves it; focus stays on e1
    // rather than following the gesture.
    let at = Point::new(300.0, 300.0);
    f.on_press(Some(&eid("e2")), at);
    assert!(!f.on_release(at + Vec2::new(50.0, 0.0)));
    assert_eq!(f.current(), Some(&eid("e1")));
}

#[test]
fn escape_blurs_only_when_something_is_focused() {
    let mut f = EmbedFocus::default();
    assert!(!f.blur(), "blur on nothing must report no change");
    f.on_press(Some(&eid("e1")), Point::ZERO);
    f.on_release(Point::ZERO);
    assert!(f.blur());
    assert_eq!(f.current(), None);
}

#[test]
fn focus_is_dropped_when_its_element_leaves_the_frame() {
    let mut f = EmbedFocus::default();
    f.on_press(Some(&eid("e1")), Point::ZERO);
    f.on_release(Point::ZERO);
    // Still present: retained.
    assert!(!f.retain_if(|id| id == &eid("e1")));
    assert_eq!(f.current(), Some(&eid("e1")));
    // Gone (deleted by a peer, or scrolled out and closed): dropped.
    assert!(f.retain_if(|id| id != &eid("e1")));
    assert_eq!(f.current(), None);
    // Idempotent once empty.
    assert!(!f.retain_if(|_| false));
}

// -- Session lifecycle + debounce -----------------------------------------

/// Reconcile with a queue that takes everything, returning what left.
fn sync(s: &mut EmbedSessions, dv: &DisplayViewport, now: Instant<PageLoad>) -> Vec<LogicCommand> {
    let mut sent = Vec::new();
    s.sync(dv, now, |cmd| {
        sent.push(cmd);
        true
    });
    sent
}

/// Reconcile with a queue that refuses everything, returning what the
/// registry offered it. The registry MUST record nothing from it.
fn sync_refused(
    s: &mut EmbedSessions,
    dv: &DisplayViewport,
    now: Instant<PageLoad>,
) -> Vec<LogicCommand> {
    let mut offered = Vec::new();
    s.sync(dv, now, |cmd| {
        offered.push(cmd);
        false
    });
    offered
}

/// Close every child through a queue that takes everything.
fn close_all(s: &mut EmbedSessions) -> Vec<LogicCommand> {
    let mut sent = Vec::new();
    s.close_all(|cmd| {
        sent.push(cmd);
        true
    });
    sent
}

fn opened(cmds: &[LogicCommand]) -> Vec<Id<Document>> {
    cmds.iter()
        .filter_map(|c| match c {
            LogicCommand::OpenDocument { document_id, .. } => Some(*document_id),
            _ => None,
        })
        .collect()
}

fn closed(cmds: &[LogicCommand]) -> Vec<Id<Document>> {
    cmds.iter()
        .filter_map(|c| match c {
            LogicCommand::CloseDocument { document_id } => Some(*document_id),
            _ => None,
        })
        .collect()
}

fn board_with(child: Id<Document>) -> DisplayViewport {
    viewport(vec![DisplayNode::Element(doc_embed(
        "e1",
        child,
        Rect::new(0.0, 0.0, 10.0, 10.0),
        0.0,
    ))])
}

#[test]
fn a_visible_embed_opens_once_and_only_once() {
    let mut s = EmbedSessions::default();
    let child = Id::<Document>::mint();
    let dv = board_with(child);

    assert_eq!(
        opened(&sync(&mut s, &dv, Instant::<PageLoad>::new(0.0))),
        vec![child]
    );
    assert!(s.is_open(&child));
    // Still visible on later frames: no second open. A re-open costs a
    // members fetch, a key unwrap and a snapshot hydration.
    assert!(sync(&mut s, &dv, Instant::<PageLoad>::new(16.0)).is_empty());
    assert!(sync(&mut s, &dv, Instant::<PageLoad>::new(32.0)).is_empty());
}

#[test]
fn close_waits_the_full_debounce() {
    let mut s = EmbedSessions::default();
    let child = Id::<Document>::mint();
    let empty = viewport(Vec::new());
    sync(&mut s, &board_with(child), Instant::<PageLoad>::new(0.0));

    // Leaves the cull set: the countdown starts, and nothing leaves yet.
    assert!(sync(&mut s, &empty, Instant::<PageLoad>::new(1_000.0)).is_empty());
    // One millisecond short of the deadline: still nothing.
    let almost = 1_000.0 + EMBED_CLOSE_DEBOUNCE.get() - 1.0;
    assert!(sync(&mut s, &empty, Instant::<PageLoad>::new(almost)).is_empty());
    assert!(s.is_open(&child), "closed before the debounce elapsed");
    // Deadline reached.
    assert_eq!(
        closed(&sync(
            &mut s,
            &empty,
            Instant::<PageLoad>::new(1_000.0 + EMBED_CLOSE_DEBOUNCE.get())
        )),
        vec![child]
    );
    assert!(!s.is_open(&child));
}

#[test]
fn a_scroll_oscillation_never_thrashes_the_session() {
    let mut s = EmbedSessions::default();
    let child = Id::<Document>::mint();
    let dv = board_with(child);
    let empty = viewport(Vec::new());
    assert_eq!(
        opened(&sync(&mut s, &dv, Instant::<PageLoad>::new(0.0))),
        vec![child]
    );

    // Pan the embed in and out well within the debounce, many times over --
    // the failure mode this exists for. Binding the session straight to the
    // cull set would storm the WebSocket here.
    for i in 1..50 {
        let t = i as f64 * 100.0;
        assert!(
            sync(&mut s, &empty, Instant::<PageLoad>::new(t)).is_empty(),
            "close storm at {t}"
        );
        assert!(
            sync(&mut s, &dv, Instant::<PageLoad>::new(t + 50.0)).is_empty(),
            "open storm at {t}"
        );
    }
    assert!(s.is_open(&child));
}

#[test]
fn returning_before_the_deadline_cancels_the_close() {
    let mut s = EmbedSessions::default();
    let child = Id::<Document>::mint();
    let dv = board_with(child);
    let empty = viewport(Vec::new());
    sync(&mut s, &dv, Instant::<PageLoad>::new(0.0));

    sync(&mut s, &empty, Instant::<PageLoad>::new(0.0)); // countdown armed for t = 5000
    sync(&mut s, &dv, Instant::<PageLoad>::new(4_000.0)); // back in view: cancelled
    // Past the ORIGINAL deadline with the embed visible: nothing closes.
    assert!(sync(&mut s, &dv, Instant::<PageLoad>::new(6_000.0)).is_empty());
    assert!(s.is_open(&child));
    // And the next departure gets a fresh full window, not the old deadline.
    assert!(sync(&mut s, &empty, Instant::<PageLoad>::new(6_000.0)).is_empty());
    assert!(sync(&mut s, &empty, Instant::<PageLoad>::new(10_000.0)).is_empty());
    assert_eq!(
        closed(&sync(
            &mut s,
            &empty,
            Instant::<PageLoad>::new(6_000.0 + EMBED_CLOSE_DEBOUNCE.get())
        )),
        vec![child]
    );
}

#[test]
fn close_all_takes_every_child_immediately() {
    let mut s = EmbedSessions::default();
    let (a, b) = (Id::<Document>::mint(), Id::<Document>::mint());
    let dv = viewport(vec![
        DisplayNode::Element(doc_embed("e1", a, Rect::new(0.0, 0.0, 10.0, 10.0), 0.0)),
        DisplayNode::Element(doc_embed("e2", b, Rect::new(20.0, 0.0, 30.0, 10.0), 0.0)),
    ]);
    sync(&mut s, &dv, Instant::<PageLoad>::new(0.0));

    // The board is going away: no debounce, and the sweep empties the
    // registry so a later frame cannot close them twice.
    let got: ambre_core::hash::HashSet<Id<Document>> =
        closed(&close_all(&mut s)).into_iter().collect();
    assert_eq!(
        got,
        [a, b].into_iter().collect::<ambre_core::hash::HashSet<_>>()
    );
    assert!(close_all(&mut s).is_empty());
    assert!(!s.is_open(&a) && !s.is_open(&b));
}

/// `TOILE-UI-338`: when the queue refuses an open, the next frame offers
/// it again. Recording it before it left used to lose it for good: the set
/// marked the work done, so no frame retried. The embed then stayed a blank
/// placeholder until the user left the board.
#[test]
fn an_open_the_channel_refuses_comes_back_next_frame() {
    let mut s = EmbedSessions::default();
    let child = Id::<Document>::mint();
    let dv = board_with(child);

    assert_eq!(
        opened(&sync_refused(&mut s, &dv, Instant::<PageLoad>::new(0.0))),
        vec![child]
    );
    assert!(!s.is_open(&child), "a refused open records nothing");
    // The embed is still in the cull set, so the next frame offers it again.
    assert_eq!(
        opened(&sync(&mut s, &dv, Instant::<PageLoad>::new(16.0))),
        vec![child]
    );
    assert!(s.is_open(&child));
    // And once it is through, it is not offered a third time.
    assert!(sync(&mut s, &dv, Instant::<PageLoad>::new(32.0)).is_empty());
}

/// `TOILE-UI-339`: when the queue refuses a close, the next frame offers
/// it again, so a full queue defers the session rather than leaking it.
/// Forgetting the child before the command left used to leave a session
/// open with nothing that named it, which `close_all` could not reclaim
/// either.
#[test]
fn a_close_the_channel_refuses_comes_back_next_frame() {
    let mut s = EmbedSessions::default();
    let child = Id::<Document>::mint();
    let dv = board_with(child);
    let empty = viewport(Vec::new());
    sync(&mut s, &dv, Instant::<PageLoad>::new(0.0));

    sync(&mut s, &empty, Instant::<PageLoad>::new(0.0)); // countdown armed
    let past = EMBED_CLOSE_DEBOUNCE.get() + 1.0;
    assert_eq!(
        closed(&sync_refused(
            &mut s,
            &empty,
            Instant::<PageLoad>::new(past)
        )),
        vec![child]
    );
    assert!(s.is_open(&child), "a refused close forgets nothing");
    // Still past the deadline: offered again, and taken this time.
    assert_eq!(
        closed(&sync(&mut s, &empty, Instant::<PageLoad>::new(past + 16.0))),
        vec![child]
    );
    assert!(!s.is_open(&child));
}

/// `TOILE-UI-339` on the way out: a child whose close the queue refuses
/// stays in the registry. A caller that tries again still reclaims it.
#[test]
fn close_all_keeps_what_the_channel_refused() {
    let mut s = EmbedSessions::default();
    let (a, b) = (Id::<Document>::mint(), Id::<Document>::mint());
    let dv = viewport(vec![
        DisplayNode::Element(doc_embed("e1", a, Rect::new(0.0, 0.0, 10.0, 10.0), 0.0)),
        DisplayNode::Element(doc_embed("e2", b, Rect::new(20.0, 0.0, 30.0, 10.0), 0.0)),
    ]);
    sync(&mut s, &dv, Instant::<PageLoad>::new(0.0));

    // Only `a` gets through; the queue refuses `b`, which must survive
    // the sweep.
    s.close_all(
        |cmd| matches!(cmd, LogicCommand::CloseDocument { document_id } if document_id == a),
    );
    assert!(!s.is_open(&a), "the close that left is done");
    assert!(s.is_open(&b), "the close that did not leave is still owed");
    assert_eq!(closed(&close_all(&mut s)), vec![b]);
}

#[test]
fn two_embeds_of_the_same_document_share_one_session() {
    let mut s = EmbedSessions::default();
    let child = Id::<Document>::mint();
    // The same document placed twice on one board: the registry keys a
    // session by document, not by element, so this must open exactly one.
    let dv = viewport(vec![
        DisplayNode::Element(doc_embed("e1", child, Rect::new(0.0, 0.0, 10.0, 10.0), 0.0)),
        DisplayNode::Element(doc_embed(
            "e2",
            child,
            Rect::new(20.0, 0.0, 30.0, 10.0),
            0.0,
        )),
    ]);
    assert_eq!(
        opened(&sync(&mut s, &dv, Instant::<PageLoad>::new(0.0))),
        vec![child]
    );
    assert!(sync(&mut s, &dv, Instant::<PageLoad>::new(16.0)).is_empty());
}
