use ambre_core::id::{Connector, Element, Id};
use kurbo::{Point, Rect, Size, Vec2};

use crate::logic::command::{InitContent, ToileCommand, ToileEvent, ToileOutcome};
use crate::logic::document::values::{Anchor, ElementKind, EndCaps, NodeId, PathType, ShapeKind};
use crate::logic::state::ToileState;
use crate::message::{AlignOp, BoolOp, Cap, LockState, PlaceField, Side, Sources, StrokePoint};

const RECT: ElementKind = ElementKind::Shape(ShapeKind::Rect);

fn born(out: &ToileOutcome) -> Id<Element> {
    out.display
        .iter()
        .find_map(|e| match e {
            ToileEvent::ElementCreated { id, .. } => Some(id.clone()),
            _ => None,
        })
        .expect("a created element")
}

fn add(st: &mut ToileState, kind: ElementKind, bounds: (f64, f64, f64, f64)) -> Id<Element> {
    let r = Rect::new(bounds.0, bounds.1, bounds.2, bounds.3);
    born(&st.handle_command(ToileCommand::CreateElement {
        kind,
        at: r.origin(),
        size: r.size(),
        content: InitContent::None,
        fill: None,
        correlate: None,
    }))
}

/// A 200 by 200 frame at `x`, and a 20 by 20 rect at (`x`, `y`).
fn frame(st: &mut ToileState, x: f64) -> Id<Element> {
    add(st, ElementKind::Frame, (x, 0.0, x + 200.0, 200.0))
}

fn rect(st: &mut ToileState, x: f64, y: f64) -> Id<Element> {
    add(st, RECT, (x, y, x + 20.0, y + 20.0))
}

fn drag(st: &mut ToileState, ids: &[&Id<Element>], delta: (f64, f64)) -> ToileOutcome {
    st.handle_command(ToileCommand::MoveElements {
        ids: ids.iter().map(|id| (*id).clone()).collect(),
        delta: Vec2::new(delta.0, delta.1),
    })
}

fn group(st: &mut ToileState, ids: &[&Id<Element>]) -> Id<Element> {
    born(&st.handle_command(ToileCommand::GroupElements {
        ids: ids.iter().map(|id| (*id).clone()).collect(),
    }))
}

fn lock(st: &mut ToileState, id: &Id<Element>) {
    st.handle_command(ToileCommand::LockElements {
        ids: vec![id.clone()],
        lock: LockState::Locked,
    });
}

fn at(st: &ToileState, id: &Id<Element>) -> Point {
    st.bounds_of(id).expect("on the board").origin()
}

fn rank(st: &ToileState, id: &Id<Element>) -> usize {
    st.layer_order()
        .iter()
        .position(|n| n == &NodeId::Element(id.clone()))
        .expect("in the order")
}

/// A second peer holding the board of `a`, each admitting the other.
fn peer_of(a: &mut ToileState) -> ToileState {
    let mut b = ToileState::new();
    b.apply_remote_snapshot(&a.export_snapshot());
    let nonce = ambre_core::FixedBytes::<ambre_core::SessionNonce>::from_array([0; 16]);
    let (pa, pb) = (a.crdt().peer_id(), b.crdt().peer_id());
    a.admit_signer(ambre_core::PeerId::new(pb), b.user_id(), nonce);
    b.admit_signer(ambre_core::PeerId::new(pa), a.user_id(), nonce);
    b
}

/// The caches of `st` equal those of a board loaded from its bytes.
fn assert_caches_whole(st: &ToileState) {
    let mut fresh = ToileState::new();
    fresh
        .import_snapshot(&st.export_snapshot())
        .expect("the bytes load");
    assert_eq!(st.debug_caches(), fresh.debug_caches());
}

/// `TOILE-339`: a drop inside a frame joins it, a drop outside leaves it, and
/// a drop over another frame moves the element there. The top-most frame wins.
#[test]
fn a_drop_joins_the_frame_under_it_and_leaves_the_one_behind() {
    let mut st = ToileState::new();
    let one = frame(&mut st, 0.0);
    let two = frame(&mut st, 300.0);
    let over = add(&mut st, ElementKind::Frame, (400.0, 0.0, 700.0, 200.0));
    let r = rect(&mut st, 0.0, 400.0);

    drag(&mut st, &[&r], (50.0, -350.0));
    assert_eq!(st.membership_of(&one), std::slice::from_ref(&r));
    // Within its frame, a drag changes the place alone.
    drag(&mut st, &[&r], (10.0, 0.0));
    assert_eq!(st.membership_of(&one), std::slice::from_ref(&r));
    drag(&mut st, &[&r], (300.0, 0.0));
    assert!(st.membership_of(&one).is_empty());
    assert_eq!(st.membership_of(&two), std::slice::from_ref(&r));
    // Both frames lie under it now: the one painted last takes it.
    drag(&mut st, &[&r], (80.0, 0.0));
    assert!(st.membership_of(&two).is_empty());
    assert_eq!(st.membership_of(&over), std::slice::from_ref(&r));
    drag(&mut st, &[&r], (0.0, 400.0));
    assert!(st.membership_of(&over).is_empty());
    assert_caches_whole(&st);
}

/// `TOILE-339`: each element of a selection is judged on its own, an
/// alignment and a nudge drop as a drag does.
#[test]
fn each_dropped_element_is_judged_on_its_own() {
    let mut st = ToileState::new();
    let f = frame(&mut st, 0.0);
    let a = rect(&mut st, 10.0, 300.0);
    let b = rect(&mut st, 260.0, 300.0);
    drag(&mut st, &[&a, &b], (0.0, -200.0));
    assert_eq!(st.membership_of(&f), std::slice::from_ref(&a));
    st.handle_command(ToileCommand::AlignElements {
        ids: vec![a.clone(), b.clone()],
        op: AlignOp::Left,
    });
    assert_eq!(st.membership_of(&f), [a, b]);
}

/// `TOILE-340`, `TOILE-350`: a frame dropped whole inside another joins
/// it. One that overlaps an edge does not, and a backdrop larger than the
/// frame stays under.
#[test]
fn a_frame_nests_only_whole() {
    let mut st = ToileState::new();
    let outer = frame(&mut st, 0.0);
    let inner = add(&mut st, ElementKind::Frame, (0.0, 300.0, 100.0, 400.0));
    let backdrop = add(&mut st, RECT, (-100.0, 500.0, 300.0, 900.0));
    drag(&mut st, &[&inner], (110.0, -280.0));
    assert!(st.membership_of(&outer).is_empty(), "it crosses the edge");
    drag(&mut st, &[&inner], (-50.0, 0.0));
    assert_eq!(st.membership_of(&outer), std::slice::from_ref(&inner));
    drag(&mut st, &[&backdrop], (0.0, -600.0));
    assert_eq!(st.membership_of(&outer), std::slice::from_ref(&inner));

    // A shape dropped where both lie joins the inner one, which paints last.
    let r = rect(&mut st, 0.0, 1000.0);
    drag(&mut st, &[&r], (100.0, -940.0));
    assert_eq!(st.membership_of(&inner), std::slice::from_ref(&r));
    // The outer frame carries the inner one and what it holds, each once.
    let before = at(&st, &r);
    drag(&mut st, &[&outer], (7.0, 9.0));
    assert_eq!(at(&st, &r), before + Vec2::new(7.0, 9.0));
    assert_eq!(at(&st, &inner), Point::new(67.0, 29.0));
    assert_eq!(st.membership_of(&outer), [inner]);
}

/// `TOILE-341`: an element drawn, a stroke, a paste, a duplicate and the
/// result of a boolean operation join the frame they land in. A pasted member
/// keeps the frame it came with.
#[test]
fn what_is_born_over_a_frame_joins_it() {
    let mut st = ToileState::new();
    let f = frame(&mut st, 0.0);
    let drawn = rect(&mut st, 10.0, 10.0);
    let stroke = born(
        &st.handle_command(ToileCommand::CommitStroke {
            points: [(50.0, 50.0), (60.0, 60.0)]
                .map(|(x, y)| {
                    StrokePoint::full_pressure(
                        ambre_core::Px::<ambre_core::StoredBoard>::new(x),
                        ambre_core::Px::<ambre_core::StoredBoard>::new(y),
                    )
                })
                .to_vec(),
            style: Default::default(),
        }),
    );
    let twin = born(&st.handle_command(ToileCommand::DuplicateElements {
        ids: vec![drawn.clone()],
        delta: Vec2::new(10.0, 10.0),
    }));
    assert_eq!(
        st.membership_of(&f),
        [drawn.clone(), stroke.clone(), twin.clone()]
    );
    let merged = born(&st.handle_command(ToileCommand::BooleanOp {
        ids: vec![drawn, twin],
        op: BoolOp::Union,
        sources: Sources::Consume,
        correlate: None,
    }));
    assert_eq!(st.membership_of(&f), [stroke, merged]);

    // A small frame and its member, copied over the first frame: the frame
    // joins, and its member stays its own.
    let small = add(&mut st, ElementKind::Frame, (500.0, 0.0, 560.0, 60.0));
    let inside = rect(&mut st, 510.0, 10.0);
    assert_eq!(st.membership_of(&small), [inside]);
    let out = st.handle_command(ToileCommand::DuplicateElements {
        ids: vec![small],
        delta: Vec2::new(-400.0, 100.0),
    });
    let copy = born(&out);
    assert!(st.membership_of(&f).contains(&copy));
    assert_eq!(st.membership_of(&copy).len(), 1);
    assert_eq!(st.membership_of(&f).len(), 3);
    assert_caches_whole(&st);
}

/// `TOILE-342`: one undo takes back the place, the membership and the paint
/// order a drop changed, and one redo brings the three back.
#[test]
fn a_drop_undoes_as_one() {
    let mut st = ToileState::new();
    let r = rect(&mut st, 0.0, 400.0);
    let old = frame(&mut st, 0.0);
    let new = frame(&mut st, 300.0);
    drag(&mut st, &[&r], (50.0, -350.0));
    let seen = |st: &ToileState| {
        (
            at(st, &r),
            st.membership_of(&old),
            st.membership_of(&new),
            st.layer_order().to_vec(),
        )
    };
    let before = seen(&st);
    drag(&mut st, &[&r], (300.0, 0.0));
    let after = seen(&st);
    assert_eq!(after.2, std::slice::from_ref(&r));
    st.handle_command(ToileCommand::Undo);
    assert_eq!(seen(&st), before);
    st.handle_command(ToileCommand::Redo);
    assert_eq!(seen(&st), after);
    assert_caches_whole(&st);
}

/// `TOILE-343`: a dropped group joins as one, by the centre of its box. A
/// member moved inside its group stays the group's.
#[test]
fn a_group_joins_as_one() {
    let mut st = ToileState::new();
    let f = frame(&mut st, 0.0);
    let a = rect(&mut st, 0.0, 300.0);
    let b = rect(&mut st, 40.0, 300.0);
    let g = group(&mut st, &[&a, &b]);
    drag(&mut st, &[&g], (50.0, -200.0));
    assert_eq!(st.membership_of(&f), std::slice::from_ref(&g));
    // The scope of the group is open, and one member leaves the frame's box.
    drag(&mut st, &[&b], (400.0, 0.0));
    assert_eq!(st.membership_of(&g), [a.clone(), b.clone()]);
    assert_eq!(st.membership_of(&f), std::slice::from_ref(&g));
    // Another frame lies under the member, and takes nothing of the group.
    let under = frame(&mut st, 460.0);
    drag(&mut st, &[&b], (5.0, 0.0));
    let (item, kind) = st.placed(&b).expect("the member lies on the board");
    let (taker, _) = st.placed(&under).expect("the frame lies on the board");
    assert_eq!(taker.takes(&item, kind), Side::Inside);
    assert!(st.membership_of(&under).is_empty());
    assert_eq!(st.membership_of(&g), [a, b]);
}

/// `TOILE-344`, `TOILE-033`: a frame and a group carry all they hold, a locked
/// member included. A locked element moves by no gesture of its own, and a
/// locked container stays with its content.
#[test]
fn a_container_carries_its_locked_members() {
    let mut st = ToileState::new();
    let f = frame(&mut st, 0.0);
    let framed = rect(&mut st, 10.0, 10.0);
    let a = rect(&mut st, 0.0, 300.0);
    let b = rect(&mut st, 40.0, 300.0);
    let g = group(&mut st, &[&a, &b]);
    lock(&mut st, &framed);
    lock(&mut st, &a);

    assert!(drag(&mut st, &[&framed], (5.0, 0.0)).update.is_none());
    drag(&mut st, &[&f], (5.0, 0.0));
    drag(&mut st, &[&g], (5.0, 0.0));
    assert_eq!(at(&st, &framed), Point::new(15.0, 10.0));
    assert_eq!(at(&st, &a), Point::new(5.0, 300.0));
    assert_eq!(at(&st, &b), Point::new(45.0, 300.0));
    // A member selected beside its container moves once.
    drag(&mut st, &[&b, &g, &framed, &f], (1.0, 0.0));
    assert_eq!(at(&st, &b), Point::new(46.0, 300.0));
    assert_eq!(at(&st, &framed), Point::new(16.0, 10.0));
    // An alignment carries them too: the frame meets the edge of the group.
    st.handle_command(ToileCommand::AlignElements {
        ids: vec![f.clone(), framed.clone(), g.clone()],
        op: AlignOp::Right,
    });
    assert_eq!(at(&st, &framed) - at(&st, &f), Vec2::new(10.0, 10.0));
    assert_eq!(at(&st, &b) - at(&st, &a), Vec2::new(40.0, 0.0));

    for held in [&f, &g] {
        lock(&mut st, held);
        assert!(drag(&mut st, &[held], (5.0, 0.0)).update.is_none());
    }
}

/// `TOILE-371`: `X` or `Y` written for a frame carries its members as a drag
/// does, a locked one included. The frame lands on the written value, the
/// other axis stays, and one undo brings all back.
#[test]
fn a_written_place_carries_the_members() {
    let v = ambre_core::Px::<ambre_core::Board>::new;
    let mut st = ToileState::new();
    let f = frame(&mut st, 0.0);
    let framed = rect(&mut st, 10.0, 10.0);
    let pinned = rect(&mut st, 40.0, 10.0);
    let bystander = rect(&mut st, 0.0, 400.0);
    lock(&mut st, &pinned);
    let write = |st: &mut ToileState, id: &Id<Element>, field| {
        st.handle_command(ToileCommand::PlaceElement {
            id: id.clone(),
            field,
        })
        .update
        .is_some()
    };
    let read = |st: &ToileState| [&f, &framed, &pinned, &bystander].map(|id| at(st, id));
    let before = read(&st);
    assert!(write(&mut st, &f, PlaceField::X(v(0.3))));
    let by = |p: Point, x: f64, y: f64| p + Vec2::new(x, y);
    let [a, b, c, d] = before;
    let moved = [by(a, 0.3, 0.0), by(b, 0.3, 0.0), by(c, 0.3, 0.0), d];
    assert_eq!(read(&st), moved);
    assert!(write(&mut st, &f, PlaceField::Y(v(-20.0))));
    assert_eq!(at(&st, &f), Point::new(0.3, -20.0));
    assert_eq!(at(&st, &pinned), by(c, 0.3, -20.0));
    st.handle_command(ToileCommand::Undo);
    assert_eq!(read(&st), moved, "one undo, one write");
    st.handle_command(ToileCommand::Undo);
    assert_eq!(read(&st), before);
    // A size leaves the members where they are.
    assert!(write(&mut st, &f, PlaceField::Width(v(150.0))));
    assert_eq!(at(&st, &framed), b);

    // A shape written into the frame joins it, and written out it leaves.
    assert!(write(&mut st, &bystander, PlaceField::Y(v(60.0))));
    assert_eq!(st.holder_of(&bystander), Some(f.clone()));
    assert!(write(&mut st, &bystander, PlaceField::X(v(900.0))));
    assert_eq!(st.holder_of(&bystander), None);
    lock(&mut st, &f);
    assert!(!write(&mut st, &f, PlaceField::X(v(3.0))));
}

/// `TOILE-371`: a peer moves a frame down while `X` is written for it. Both
/// stand, for the frame and for its member.
#[test]
fn a_written_place_keeps_the_axis_a_peer_moved() {
    let mut a = ToileState::new();
    let f = frame(&mut a, 0.0);
    let framed = rect(&mut a, 10.0, 10.0);
    let mut b = peer_of(&mut a);
    let field = PlaceField::X(ambre_core::Px::new(50.0));
    let from_a = a
        .handle_command(ToileCommand::PlaceElement {
            id: f.clone(),
            field,
        })
        .update
        .expect("a delta");
    let from_b = drag(&mut b, &[&f], (0.0, 30.0)).update.expect("a delta");
    a.apply_remote(&from_b);
    b.apply_remote(&from_a);
    for st in [&a, &b] {
        assert_eq!(at(st, &framed), Point::new(60.0, 40.0));
        assert_eq!(at(st, &framed) - at(st, &f), Vec2::new(10.0, 10.0));
    }
}

/// `TOILE-345`: two peers drop one element into two frames at once. Both lists
/// name it, and both peers read one same frame as its holder: that frame alone
/// carries it. The next drop leaves one entry.
#[test]
fn two_drops_into_two_frames_read_as_one_holder() {
    let mut a = ToileState::new();
    let one = frame(&mut a, 0.0);
    let two = frame(&mut a, 300.0);
    let r = rect(&mut a, 0.0, 400.0);
    let mut b = peer_of(&mut a);
    let from_a = drag(&mut a, &[&r], (50.0, -350.0)).update.expect("a delta");
    let from_b = drag(&mut b, &[&r], (350.0, -350.0))
        .update
        .expect("a delta");
    a.apply_remote(&from_b);
    b.apply_remote(&from_a);
    let holder = a.holder_of(&r).expect("held");
    assert_eq!(b.holder_of(&r), Some(holder.clone()));
    let other = if holder == one { &two } else { &one };
    assert!(a.membership_of(other).contains(&r), "both lists name it");

    let place = at(&a, &r);
    drag(&mut a, &[other], (0.0, 500.0));
    assert_eq!(at(&a, &r), place, "the other frame carries nothing");
    drag(&mut a, &[&holder], (3.0, 0.0));
    assert_eq!(at(&a, &r), place + Vec2::new(3.0, 0.0));

    drag(&mut a, &[&r], (0.0, 2000.0));
    for f in [&one, &two] {
        assert!(a.membership_of(f).is_empty());
    }
    assert_caches_whole(&a);
}

/// `TOILE-346`: a peer deletes the frame an element is dropped into. The
/// element stays on the board where it was dropped, on both peers.
#[test]
fn a_drop_into_a_frame_a_peer_deletes_keeps_the_element() {
    let mut a = ToileState::new();
    let f = frame(&mut a, 0.0);
    let r = rect(&mut a, 0.0, 400.0);
    let mut b = peer_of(&mut a);
    let dropped = drag(&mut a, &[&r], (50.0, -350.0)).update.expect("a delta");
    let deleted = b
        .handle_command(ToileCommand::DeleteElements { ids: vec![f] })
        .update
        .expect("a delta");
    a.apply_remote(&deleted);
    b.apply_remote(&dropped);
    for st in [&a, &b] {
        assert_eq!(at(st, &r), Point::new(50.0, 50.0));
        assert_eq!(st.holder_of(&r), None);
        assert_caches_whole(st);
    }
}

/// `TOILE-347`: a frame that grows or drops over an element takes
/// nothing, and a resize that uncovers a member keeps it.
#[test]
fn a_frame_that_covers_an_element_takes_nothing() {
    let mut st = ToileState::new();
    let r = rect(&mut st, 50.0, 50.0);
    let f = add(&mut st, ElementKind::Frame, (300.0, 0.0, 500.0, 200.0));
    let member = rect(&mut st, 450.0, 50.0);
    drag(&mut st, &[&f], (0.0, 10.0));
    st.handle_command(ToileCommand::ResizeElement {
        id: f.clone(),
        new: Rect::from_origin_size(Point::ZERO, Size::new(320.0, 200.0)),
    });
    let drawn = add(&mut st, ElementKind::Frame, (0.0, 0.0, 200.0, 200.0));
    assert_eq!(st.membership_of(&f), [member, drawn.clone()]);
    assert!(st.membership_of(&drawn).is_empty());
    assert_eq!(st.holder_of(&r), None);
    // `TOILE-349`: the frame leaves without what merely lies in its box.
    drag(&mut st, &[&f], (0.0, 500.0));
    assert_eq!(at(&st, &r), Point::new(50.0, 50.0));
}

/// `TOILE-348`: what a frame takes keeps its own order, a group its members,
/// and an arrow rises with the element it ends on.
#[test]
fn a_taken_group_rises_with_its_order_and_its_arrows() {
    let mut st = ToileState::new();
    let a = rect(&mut st, 0.0, 300.0);
    let b = rect(&mut st, 60.0, 300.0);
    let apart = rect(&mut st, 0.0, 600.0);
    let g = group(&mut st, &[&a, &b]);
    let connect = |st: &mut ToileState, from: &Id<Element>, to: &Id<Element>| {
        st.handle_command(ToileCommand::CreateConnector {
            from: from.clone(),
            from_anch: Anchor::Right,
            to: to.clone(),
            to_anch: Anchor::Left,
            path_type: PathType::Straight,
            arrows: EndCaps {
                start: Cap::Plain,
                end: Cap::Arrow,
            },
        });
        match st.layer_order().last() {
            Some(NodeId::Connector(c)) => c.clone(),
            other => panic!("the arrow paints last: {other:?}"),
        }
    };
    let arrow: Id<Connector> = connect(&mut st, &b, &apart);
    let f = frame(&mut st, 0.0);
    let order: Vec<NodeId> = st
        .layer_order()
        .iter()
        .filter(|n| ![NodeId::Element(f.clone()), NodeId::Element(apart.clone())].contains(n))
        .cloned()
        .collect();
    drag(&mut st, &[&g], (50.0, -200.0));
    assert_eq!(st.membership_of(&f), [g]);
    assert!(rank(&st, &apart) < rank(&st, &f));
    let above = rank(&st, &f) + 1;
    assert_eq!(&st.layer_order()[above..], order.as_slice());
    assert!(order.contains(&NodeId::Connector(arrow)));
}

/// A peer can write two frames into each other. A drop of one ends, and takes
/// it out of the other.
#[test]
fn a_drop_ends_on_two_frames_that_hold_each_other() {
    let mut a = ToileState::new();
    let one = add(&mut a, ElementKind::Frame, (0.0, 0.0, 100.0, 100.0));
    let two = add(&mut a, ElementKind::Frame, (500.0, 0.0, 600.0, 100.0));
    let mut b = peer_of(&mut a);
    let hold = |st: &mut ToileState, frame: &Id<Element>, member: &Id<Element>| {
        st.handle_command(ToileCommand::SetFrameChildren {
            frame: frame.clone(),
            add: vec![member.clone()],
            remove: Vec::new(),
        })
        .update
        .expect("a delta")
    };
    let _ = hold(&mut a, &one, &two);
    let from_b = hold(&mut b, &two, &one);
    a.apply_remote(&from_b);
    drag(&mut a, &[&one], (10.0, 0.0));
    assert_eq!(at(&a, &two), Point::new(510.0, 0.0), "carried once");
    assert!(a.membership_of(&two).is_empty());
    assert_eq!(a.membership_of(&one), [two]);
    assert_caches_whole(&a);
}
