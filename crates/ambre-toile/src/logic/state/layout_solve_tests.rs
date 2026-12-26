use ambre_core::id::{Element, Frame, Id};
use ambre_core::{Board, Px};
use kurbo::{Point, Rect, Size, Vec2};

use crate::logic::command::{InitContent, ToileCommand, ToileEvent, ToileOutcome};
use crate::logic::document::values::{ElementKind, ShapeKind};
use crate::logic::state::ToileState;
use crate::message::{
    Align, AlignOp, AutoLayout, BoolOp, CrossAlign, Direction, LockState, Padding, PlaceField,
    Sizing, Sources,
};

/// A row with a padding of 10 and a gap of 5.
const ROW: AutoLayout = AutoLayout {
    direction: Direction::Horizontal,
    gap: Px::<Board>::new(5.0),
    padding: Padding::uniform(Px::<Board>::new(10.0)),
    align: Align::Start,
    sizing: Sizing::Fixed,
    cross: CrossAlign::Start,
};

fn born(out: &ToileOutcome) -> Id<Element> {
    out.display
        .iter()
        .find_map(|e| match e {
            ToileEvent::ElementCreated { id, .. } => Some(id.clone()),
            _ => None,
        })
        .expect("a created element")
}

fn add(st: &mut ToileState, kind: ElementKind, at: (f64, f64), size: (f64, f64)) -> Id<Element> {
    born(&st.handle_command(ToileCommand::CreateElement {
        kind,
        at: Point::new(at.0, at.1),
        size: Size::new(size.0, size.1),
        content: InitContent::None,
        fill: None,
        correlate: None,
    }))
}

fn card(st: &mut ToileState, x: f64, y: f64) -> Id<Element> {
    add(
        st,
        ElementKind::Shape(ShapeKind::Rect),
        (x, y),
        (20.0, 20.0),
    )
}

fn frame_id(id: &Id<Element>) -> Id<Frame> {
    Id::<Frame>::from_text(id.as_str().to_owned())
}

fn rule(st: &mut ToileState, frame: &Id<Element>, layout: Option<AutoLayout>) -> ToileOutcome {
    st.lay_out(&frame_id(frame), layout)
}

fn take(st: &mut ToileState, frame: &Id<Element>, add: &[&Id<Element>]) {
    st.handle_command(ToileCommand::SetFrameChildren {
        frame: frame.clone(),
        add: add.iter().map(|id| (*id).clone()).collect(),
        remove: Vec::new(),
    });
}

fn drag(st: &mut ToileState, id: &Id<Element>, by: (f64, f64)) -> ToileOutcome {
    st.handle_command(ToileCommand::MoveElements {
        ids: vec![id.clone()],
        delta: Vec2::new(by.0, by.1),
    })
}

fn at(st: &ToileState, id: &Id<Element>) -> (f64, f64, f64, f64) {
    let r = st.element_rect(id).expect("on the board");
    (r.x0, r.y0, r.width(), r.height())
}

/// The place the map of `id` stores.
fn stored(st: &ToileState, id: &Id<Element>) -> (f64, f64, f64, f64) {
    let em = st.element_map(id).expect("on the board");
    let r = super::stored_box(&em).as_stored();
    (r.x0, r.y0, r.width(), r.height())
}

/// The caches a peer builds from the whole board.
fn rebuilt(st: &ToileState) -> String {
    let mut peer = ToileState::new();
    peer.apply_remote_snapshot(&st.export_snapshot());
    peer.debug_caches()
}

/// A 200 by 100 frame at the origin that holds three cards, and its rule.
fn laid(layout: AutoLayout) -> (ToileState, Id<Element>, [Id<Element>; 3]) {
    let mut st = ToileState::new();
    let frame = add(&mut st, ElementKind::Frame, (0.0, 0.0), (200.0, 100.0));
    let cards = [20.0, 70.0, 140.0].map(|x| card(&mut st, x, 40.0));
    take(&mut st, &frame, &cards.each_ref());
    rule(&mut st, &frame, Some(layout));
    (st, frame, cards)
}

/// `TOILE-FEAT-029`, `TOILE-FEAT-030`: the answer to the command shows the
/// members where the rule places them, and a peer sees the same. The document
/// keeps the places the user gave.
#[test]
fn a_rule_places_what_its_frame_holds() {
    let mut st = ToileState::new();
    let frame = add(&mut st, ElementKind::Frame, (0.0, 0.0), (200.0, 100.0));
    let cards = [20.0, 70.0].map(|x| card(&mut st, x, 40.0));
    take(&mut st, &frame, &cards.each_ref());
    st.handle_command(ToileCommand::SetViewport(crate::logic::command::Viewport {
        ..Default::default()
    }));
    let out = rule(&mut st, &frame, Some(ROW));
    let shown: Vec<f64> = out
        .display
        .iter()
        .find_map(|e| match e {
            ToileEvent::ViewportData(view) => Some(view),
            _ => None,
        })
        .expect("a fresh board")
        .nodes
        .iter()
        .filter_map(|node| match node {
            crate::message::DisplayNode::Element(e) if cards.contains(&e.id) => Some(e.bounds.x0),
            _ => None,
        })
        .collect();
    assert_eq!(shown, [10.0, 35.0]);
    assert_eq!(at(&st, &cards[1]), (35.0, 10.0, 20.0, 20.0));
    assert_eq!(stored(&st, &cards[1]), (70.0, 40.0, 20.0, 20.0));
    assert_eq!(st.debug_caches(), rebuilt(&st));
}

/// `TOILE-FEAT-135`: a frame that fits follows what it holds, in both ways, and
/// one inside another gives its size to the outer one.
#[test]
fn a_frame_that_fits_follows_its_content() {
    let fits = AutoLayout {
        sizing: Sizing::Hug,
        ..ROW
    };
    let (mut st, inner, cards) = laid(fits);
    assert_eq!(at(&st, &inner), (0.0, 0.0, 90.0, 40.0));
    let outer = add(&mut st, ElementKind::Frame, (500.0, 500.0), (300.0, 300.0));
    let last = card(&mut st, 550.0, 550.0);
    take(&mut st, &outer, &[&inner, &last]);
    rule(&mut st, &outer, Some(fits));
    assert_eq!(at(&st, &inner), (510.0, 510.0, 90.0, 40.0));
    assert_eq!(at(&st, &cards[0]).0, 520.0, "the inner cards travel");
    assert_eq!(at(&st, &last).0, 605.0);
    assert_eq!(at(&st, &outer).2, 135.0);
    st.handle_command(ToileCommand::DeleteElements {
        ids: vec![cards[2].clone()],
    });
    assert_eq!(at(&st, &inner).2, 65.0);
    assert_eq!(at(&st, &outer).2, 110.0);
    assert_eq!(st.debug_caches(), rebuilt(&st));
}

/// `TOILE-FEAT-137`: a card dragged inside its frame changes its place in the
/// order, and one step of undo gives it back. Dragged out, it leaves.
#[test]
fn a_dragged_card_takes_the_place_it_is_dropped_at() {
    let (mut st, frame, [a, b, c]) = laid(ROW);
    let order = |st: &ToileState| st.children_of(&frame);
    drag(&mut st, &a, (30.0, 0.0));
    assert_eq!(order(&st), [b.clone(), a.clone(), c.clone()]);
    assert_eq!(at(&st, &b).0, 10.0);
    assert_eq!(at(&st, &a).0, 35.0);
    st.handle_command(ToileCommand::Undo);
    assert_eq!(order(&st), [a.clone(), b.clone(), c.clone()]);
    assert_eq!(at(&st, &a).0, 10.0);

    drag(&mut st, &c, (0.0, 300.0));
    assert_eq!(order(&st), [a.clone(), b.clone()]);
    assert_eq!(
        at(&st, &c),
        (60.0, 310.0, 20.0, 20.0),
        "where it was dropped"
    );
    drag(&mut st, &c, (-45.0, -300.0));
    assert_eq!(order(&st), [a, c, b], "and back, between the two");
    assert_eq!(st.debug_caches(), rebuilt(&st));
}

/// `TOILE-FEAT-136`: a new rule takes the members in the order they are read,
/// not the one they came in. The same step of undo gives that order back.
#[test]
fn a_new_rule_keeps_the_order_the_user_sees() {
    let mut st = ToileState::new();
    let frame = add(&mut st, ElementKind::Frame, (0.0, 0.0), (200.0, 100.0));
    let [a, b, c] = [140.0, 20.0, 70.0].map(|x| card(&mut st, x, 40.0));
    take(&mut st, &frame, &[&a, &b, &c]);
    rule(&mut st, &frame, Some(ROW));
    assert_eq!(st.children_of(&frame), [b.clone(), c.clone(), a.clone()]);
    st.handle_command(ToileCommand::Undo);
    assert_eq!(st.children_of(&frame), [a.clone(), b, c]);
    assert_eq!(at(&st, &a).0, 140.0);
}

/// `TOILE-FEAT-139`: a rule cleared leaves each element and the frame where they
/// are drawn, at the size they have, in one step of undo.
#[test]
fn a_cleared_rule_moves_nothing() {
    for sizing in [Sizing::Hug, Sizing::Fill, Sizing::Fixed] {
        let (mut st, frame, cards) = laid(AutoLayout { sizing, ..ROW });
        let all = |st: &ToileState| {
            let mut seen = vec![at(st, &frame)];
            seen.extend(cards.iter().map(|id| at(st, id)));
            seen
        };
        let before = all(&st);
        rule(&mut st, &frame, None);
        assert_eq!(all(&st), before, "{sizing:?}");
        assert_eq!(stored(&st, &cards[2]), before[3]);
        st.handle_command(ToileCommand::Undo);
        assert_eq!(all(&st), before);
        assert_eq!(
            st.auto_layout(&frame_id(&frame)).map(|r| r.sizing),
            Some(sizing)
        );
        assert_eq!(st.debug_caches(), rebuilt(&st));
    }
}

/// `TOILE-FEAT-138`: a resize of a frame that fits fixes it at the size the user
/// gave. The width of a wrapping one is theirs, so it goes on fitting.
#[test]
fn a_resize_fixes_a_frame_that_fits() {
    let sizing = |st: &ToileState, f: &Id<Element>| st.auto_layout(&frame_id(f)).unwrap().sizing;
    let (mut st, frame, _) = laid(AutoLayout {
        sizing: Sizing::Hug,
        ..ROW
    });
    let resize = |st: &mut ToileState, new: Rect| {
        st.handle_command(ToileCommand::ResizeElement {
            id: frame.clone(),
            new,
        });
    };
    resize(&mut st, Rect::new(0.0, 0.0, 300.0, 40.0));
    assert_eq!(at(&st, &frame).2, 300.0);
    assert_eq!(sizing(&st, &frame), Sizing::Fixed);

    let (mut st, frame, cards) = laid(AutoLayout {
        sizing: Sizing::Hug,
        direction: Direction::Wrap,
        ..ROW
    });
    st.handle_command(ToileCommand::PlaceElement {
        id: frame.clone(),
        field: PlaceField::Width(Px::new(70.0)),
    });
    assert_eq!(at(&st, &frame), (0.0, 0.0, 70.0, 65.0), "two rows");
    assert_eq!(at(&st, &cards[2]), (10.0, 35.0, 20.0, 20.0));
    assert_eq!(sizing(&st, &frame), Sizing::Hug);
}

/// `TOILE-FEAT-140`: a stretched card takes the change the user made, on its own
/// size, and its place stays the one of the rule.
#[test]
fn a_resize_of_a_card_changes_its_own_size() {
    let (mut st, _, [a, b, _]) = laid(AutoLayout {
        sizing: Sizing::Fill,
        ..ROW
    });
    let wide = at(&st, &a).2;
    assert!(wide > 50.0);
    st.handle_command(ToileCommand::ResizeElement {
        id: a.clone(),
        new: Rect::from_origin_size((10.0, 10.0), (wide + 6.0, 30.0)),
    });
    assert_eq!(stored(&st, &a).2, 26.0);
    assert_eq!(at(&st, &a).3, 30.0);
    // The field of the panel writes neither the place nor another field.
    let before = at(&st, &b);
    st.handle_command(ToileCommand::PlaceElement {
        id: b.clone(),
        field: PlaceField::X(Px::new(900.0)),
    });
    st.handle_command(ToileCommand::AlignElements {
        ids: vec![a, b.clone()],
        op: AlignOp::Bottom,
    });
    assert_eq!(at(&st, &b), before);
}

/// `TOILE-FEAT-141`: a group in a laid-out frame moves as one, and a member
/// moved inside it moves by the drag alone. What leaves keeps its place.
#[test]
fn a_write_inside_a_card_starts_from_what_is_drawn() {
    let (mut st, frame, [a, b, c]) = laid(ROW);
    let group = born(&st.handle_command(ToileCommand::GroupElements {
        ids: vec![b.clone(), c.clone()],
    }));
    assert_eq!(st.children_of(&frame), [a.clone(), group.clone()]);
    assert_eq!(at(&st, &c).0 - at(&st, &b).0, 25.0, "as they were drawn");
    drag(&mut st, &a, (200.0, 300.0));
    assert_eq!(at(&st, &b).0, 10.0, "the group closes up");
    drag(&mut st, &c, (7.0, 0.0));
    assert_eq!(at(&st, &c).0 - at(&st, &b).0, 32.0);
    let seen = [at(&st, &b), at(&st, &c)];
    st.handle_command(ToileCommand::UngroupElements {
        groups: vec![group.clone()],
    });
    assert_eq!(st.children_of(&frame), [b.clone(), c.clone()]);
    st.handle_command(ToileCommand::RemoveFromFrames {
        ids: vec![b.clone()],
    });
    assert_eq!(at(&st, &b), seen[0]);
    assert_eq!(st.debug_caches(), rebuilt(&st));
}

/// `TOILE-FEAT-141`: shapes combined inside a group of a laid-out frame leave
/// one where they were drawn.
#[test]
fn a_combination_inside_a_card_lands_where_the_shapes_are() {
    let (mut st, _, [a, b, c]) = laid(AutoLayout {
        gap: Px::<Board>::ZERO,
        ..ROW
    });
    st.handle_command(ToileCommand::GroupElements {
        ids: vec![a.clone(), b.clone(), c.clone()],
    });
    let made = born(&st.handle_command(ToileCommand::BooleanOp {
        op: BoolOp::Union,
        ids: vec![a, b],
        sources: Sources::Consume,
        correlate: None,
    }));
    assert_eq!(at(&st, &made), (10.0, 10.0, 40.0, 20.0));
    assert_eq!(at(&st, &c).0, 50.0);
    assert_eq!(st.debug_caches(), rebuilt(&st));
}

/// `TOILE-FEAT-142`: a copy of cards lands spaced as they are drawn.
#[test]
fn a_copy_of_cards_keeps_what_is_drawn() {
    let (mut st, _, [a, b, _]) = laid(ROW);
    let out = st.handle_command(ToileCommand::DuplicateElements {
        ids: vec![a, b],
        delta: Vec2::new(0.0, 500.0),
    });
    let made: Vec<Id<Element>> = out
        .display
        .iter()
        .filter_map(|e| match e {
            ToileEvent::ElementCreated { id, .. } => Some(id.clone()),
            _ => None,
        })
        .collect();
    let [first, second] = &made[..] else {
        panic!("two copies");
    };
    assert_eq!(at(&st, first), (10.0, 510.0, 20.0, 20.0));
    assert_eq!(at(&st, second), (35.0, 510.0, 20.0, 20.0));
}

/// `TOILE-FEAT-143`, `TOILE-FEAT-144`: a turned card takes the room it covers.
/// A rule that fills the frame widens the others and leaves it as it is. A
/// locked frame keeps its rule.
#[test]
fn a_turned_card_takes_its_upright_room() {
    let (mut st, frame, [a, b, _]) = laid(ROW);
    st.handle_command(ToileCommand::ResizeElement {
        id: a.clone(),
        new: Rect::new(10.0, 10.0, 50.0, 30.0),
    });
    st.handle_command(ToileCommand::RotateElement {
        id: a.clone(),
        radians: ambre_core::Radians::new(std::f64::consts::FRAC_PI_2),
    });
    assert!((at(&st, &b).0 - 35.0).abs() < 1e-6, "{:?}", at(&st, &b));
    let fill = AutoLayout {
        sizing: Sizing::Fill,
        ..ROW
    };
    let width = at(&st, &b).2;
    rule(&mut st, &frame, Some(fill));
    let turned = at(&st, &a);
    assert_eq!((turned.2, turned.3), (40.0, 20.0));
    assert!(at(&st, &b).2 > width);
    st.handle_command(ToileCommand::LockElements {
        ids: vec![frame.clone()],
        lock: LockState::Locked,
    });
    assert!(rule(&mut st, &frame, None).update.is_none());
    assert!(st.auto_layout(&frame_id(&frame)).is_some());
}

/// `TOILE-385`: a frame a peer put in itself ends the solve.
#[test]
fn a_frame_in_itself_ends_the_solve() {
    let (mut st, frame, _) = laid(ROW);
    let list = st.children_list(&frame).expect("a frame");
    let _ = list.push(frame.as_str());
    st.doc.commit();
    st.rebuild_caches();
    assert_eq!(at(&st, &frame).0, 0.0);
}
