use ambre_core::id::{Element, Frame, Id};
use kurbo::{Point, Rect, Size, Vec2};

use crate::logic::command::{
    ClipboardPayload, InitContent, ToileCommand, ToileEvent, ToileOutcome,
};
use crate::logic::document::values::NodeId;
use crate::logic::document::values::{ElementKind, ShapeKind};
use crate::logic::state::ToileState;
use crate::message::{FrameArea, LockState, SlideFormat};

const RECT: ElementKind = ElementKind::Shape(ShapeKind::Rect);

fn made(out: &ToileOutcome) -> Id<Element> {
    out.display
        .iter()
        .find_map(|e| match e {
            ToileEvent::ElementCreated { id, .. } | ToileEvent::SlideAdded(id) => Some(id.clone()),
            _ => None,
        })
        .expect("a created element")
}

fn draw(st: &mut ToileState, kind: ElementKind, x: f64, y: f64, w: f64, h: f64) -> Id<Element> {
    made(&st.handle_command(ToileCommand::CreateElement {
        kind,
        at: Point::new(x, y),
        size: Size::new(w, h),
        content: InitContent::None,
        fill: None,
        correlate: None,
    }))
}

/// A frame of 100 by 50 at (`x`, `y`).
fn slide(st: &mut ToileState, x: f64, y: f64) -> Id<Element> {
    draw(st, ElementKind::Frame, x, y, 100.0, 50.0)
}

fn add(st: &mut ToileState, near: Option<&Id<Element>>, format: SlideFormat) -> Id<Element> {
    made(&st.handle_command(ToileCommand::AddSlide {
        near: near.cloned(),
        at: Point::new(1000.0, 500.0),
        format,
    }))
}

fn show(st: &ToileState) -> Vec<Id<Element>> {
    st.show_order()
        .into_iter()
        .map(Id::<Element>::from)
        .collect()
}

fn frames(ids: &[&Id<Element>]) -> Vec<Id<Frame>> {
    ids.iter()
        .map(|id| Id::<Frame>::from_text(id.as_str().to_owned()))
        .collect()
}

fn write_order(st: &mut ToileState, ids: &[&Id<Element>]) {
    st.handle_command(ToileCommand::SetSlideOrder { order: frames(ids) });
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

/// `TOILE-FEAT-120`: the first slide is 16:9 and centred on the view.
#[test]
fn the_first_slide_is_centred_on_the_view() {
    let mut st = ToileState::new();
    let first = add(&mut st, None, SlideFormat::Current);
    let centre = Point::new(1000.0, 500.0);
    let bounds = Rect::from_center_size(centre, Size::new(1280.0, 720.0));
    assert_eq!(st.bounds_of(&first), Some(bounds));
    assert_eq!(show(&st), [first]);
    assert!(st.slide_order().is_empty(), "no order is written");
}

/// `TOILE-FEAT-121`, `TOILE-FEAT-122`: a slide copies the size of the current
/// one, and lies beside it past what is in the way.
#[test]
fn a_slide_copies_the_current_one_and_covers_nothing() {
    let mut st = ToileState::new();
    let a = slide(&mut st, 0.0, 0.0);
    draw(&mut st, RECT, 200.0, 10.0, 20.0, 20.0);
    let note = draw(&mut st, RECT, 10.0, 10.0, 20.0, 20.0);
    let b = add(&mut st, Some(&note), SlideFormat::Current);
    assert_eq!(st.bounds_of(&b), Some(Rect::new(300.0, 0.0, 400.0, 50.0)));
    let c = add(&mut st, Some(&b), SlideFormat::Standard);
    assert_eq!(st.bounds_of(&c), Some(Rect::new(480.0, 0.0, 580.0, 75.0)));
    assert_eq!(show(&st), [a, b, c]);
    assert!(st.slide_order().is_empty(), "the reading order is enough");
}

/// `TOILE-FEAT-123`: a slide plays right after the current one. The order is
/// written when the reading order would play it elsewhere, and one undo takes
/// the slide and that order back.
#[test]
fn a_slide_plays_right_after_the_current_one() {
    let mut st = ToileState::new();
    let a = slide(&mut st, 0.0, 0.0);
    let b = slide(&mut st, 180.0, 0.0);
    let new = add(&mut st, Some(&a), SlideFormat::Current);
    assert_eq!(st.bounds_of(&new).map(|r| r.x0), Some(360.0));
    assert_eq!(show(&st), [a.clone(), new.clone(), b.clone()]);
    st.handle_command(ToileCommand::Undo);
    assert!(st.slide_order().is_empty());
    assert_eq!(show(&st), [a.clone(), b.clone()]);

    write_order(&mut st, &[&b, &a]);
    let second = add(&mut st, Some(&b), SlideFormat::Current);
    assert_eq!(show(&st), [b.clone(), second.clone(), a.clone()]);
    let last = add(&mut st, None, SlideFormat::Current);
    assert_eq!(
        show(&st),
        [b.clone(), second.clone(), a.clone(), last.clone()]
    );

    // A current slide the order leaves out puts the new one at its end.
    write_order(&mut st, &[&b]);
    let end = add(&mut st, Some(&a), SlideFormat::Current);
    assert_eq!(show(&st), [b, end]);
}

/// `TOILE-FEAT-124`: two peers add a slide after the same one at once. Both
/// stay, both right after it, in one order on each peer.
#[test]
fn two_peers_adding_a_slide_at_once_keep_both() {
    let mut a = ToileState::new();
    let first = slide(&mut a, 0.0, 0.0);
    let last = slide(&mut a, 180.0, 0.0);
    write_order(&mut a, &[&first, &last]);
    let mut b = peer_of(&mut a);
    let near = |id: &Id<Element>| ToileCommand::AddSlide {
        near: Some(id.clone()),
        at: Point::ZERO,
        format: SlideFormat::Current,
    };
    let from_a = a.handle_command(near(&first));
    let from_b = b.handle_command(near(&first));
    a.apply_remote(&from_b.update.clone().expect("a delta"));
    b.apply_remote(&from_a.update.clone().expect("a delta"));
    assert_eq!(show(&a), show(&b));
    let order = show(&a);
    assert_eq!(order.len(), 4);
    assert_eq!((order.first(), order.last()), (Some(&first), Some(&last)));
    for new in [made(&from_a), made(&from_b)] {
        assert!(order.contains(&new));
    }
}

fn payload(out: &ToileOutcome) -> ClipboardPayload {
    out.display
        .iter()
        .find_map(|e| match e {
            ToileEvent::Clipboard(_, payload) => Some(payload.clone()),
            _ => None,
        })
        .expect("a copied payload")
}

/// `TOILE-FEAT-125`: the copy of a slide enters a written order. A duplicate
/// plays right after its original, and pasted slides play last.
#[test]
fn a_copied_slide_enters_the_written_order() {
    let mut st = ToileState::new();
    let a = slide(&mut st, 0.0, 0.0);
    let b = slide(&mut st, 180.0, 0.0);
    let hidden = slide(&mut st, 360.0, 0.0);
    write_order(&mut st, &[&b, &a]);

    let out = st.handle_command(ToileCommand::DuplicateElements {
        ids: vec![a.clone(), b.clone(), hidden.clone()],
        delta: Vec2::new(0.0, 100.0),
    });
    assert!(
        out.display
            .iter()
            .any(|e| matches!(e, ToileEvent::DeckChanged))
    );
    let order = show(&st);
    let at = |i: usize| {
        order
            .get(i)
            .and_then(|id| st.bounds_of(id))
            .map(|r| r.origin())
    };
    assert_eq!(
        order.len(),
        4,
        "a frame out of the show gives a copy out of it"
    );
    assert_eq!((order.first(), order.get(2)), (Some(&b), Some(&a)));
    assert_eq!(at(1), Some(Point::new(180.0, 100.0)));
    assert_eq!(at(3), Some(Point::new(0.0, 100.0)));
    st.handle_command(ToileCommand::Undo);
    assert_eq!(
        show(&st),
        [b.clone(), a.clone()],
        "one undo takes both back"
    );

    // The show plays `b` first. The copies come in the reading order.
    let clip = payload(&st.handle_command(ToileCommand::CopyElements {
        ids: vec![b.clone(), a.clone()],
        ticket: None,
    }));
    st.handle_command(ToileCommand::PasteElements {
        payload: clip,
        at: Point::new(0.0, 400.0),
    });
    let order = show(&st);
    let xs: Vec<_> = order
        .iter()
        .filter_map(|id| st.bounds_of(id))
        .map(|r| r.x0)
        .collect();
    assert_eq!(xs, [180.0, 0.0, 0.0, 180.0]);
}

/// `TOILE-FEAT-125`: no copy writes an order on a board that has none.
#[test]
fn a_copied_slide_writes_no_order_of_its_own() {
    let mut st = ToileState::new();
    let a = slide(&mut st, 0.0, 0.0);
    st.handle_command(ToileCommand::DuplicateElements {
        ids: vec![a.clone()],
        delta: Vec2::new(0.0, 100.0),
    });
    let clip = payload(&st.handle_command(ToileCommand::CopyElements {
        ids: vec![a],
        ticket: None,
    }));
    st.handle_command(ToileCommand::PasteElements {
        payload: clip,
        at: Point::new(0.0, 400.0),
    });
    assert!(st.slide_order().is_empty());
    assert_eq!(show(&st).len(), 3);
}

/// A frame drawn over the box of corners (`x0`, `y0`) and (`x1`, `y1`).
fn frame_over(x0: f64, y0: f64, x1: f64, y1: f64) -> ToileCommand {
    ToileCommand::DrawFrame {
        area: FrameArea::Drawn(Rect::new(x0, y0, x1, y1)),
        correlate: None,
    }
}

/// `TOILE-375`, `TOILE-376`, `TOILE-378`: a frame drawn over elements takes the ones wholly
/// inside it that no container holds, and lies under every element. One undo
/// takes the frame and gives them back.
#[test]
fn a_drawn_frame_takes_what_lies_wholly_inside() {
    let mut st = ToileState::new();
    let inside = draw(&mut st, RECT, 20.0, 20.0, 20.0, 20.0);
    let across = draw(&mut st, RECT, 190.0, 20.0, 20.0, 20.0);
    let fixed = draw(&mut st, RECT, 60.0, 20.0, 20.0, 20.0);
    st.handle_command(ToileCommand::LockElements {
        ids: vec![fixed.clone()],
        lock: LockState::Locked,
    });
    let small = draw(&mut st, ElementKind::Frame, 100.0, 100.0, 50.0, 50.0);
    let held = draw(&mut st, RECT, 110.0, 110.0, 20.0, 20.0);
    let frame = made(&st.handle_command(frame_over(0.0, 0.0, 200.0, 200.0)));
    assert_eq!(st.children_of(&frame), [inside.clone(), small.clone()]);
    assert_eq!(st.children_of(&small), [held]);
    for out in [&across, &fixed] {
        assert_eq!(st.holder_of(out), None);
    }
    assert_eq!(
        st.layer_order().first(),
        Some(&NodeId::Element(frame.clone()))
    );
    st.handle_command(ToileCommand::Undo);
    assert_eq!(st.bounds_of(&frame), None);
    assert_eq!(st.holder_of(&inside), None);
}

/// `TOILE-FEAT-127`: a drawn frame plays last in a written order, wherever it
/// lies. A board with no written order gets none.
#[test]
fn a_drawn_frame_joins_the_end_of_a_written_order() {
    let mut st = ToileState::new();
    let a = slide(&mut st, 0.0, 300.0);
    let b = slide(&mut st, 180.0, 300.0);
    let first = made(&st.handle_command(frame_over(0.0, 0.0, 100.0, 50.0)));
    assert!(st.slide_order().is_empty());
    assert_eq!(show(&st).first(), Some(&first), "the reading order");
    write_order(&mut st, &[&b, &a]);
    let last = made(&st.handle_command(frame_over(200.0, 0.0, 300.0, 50.0)));
    assert_eq!(show(&st), [b.clone(), a.clone(), last]);
    st.handle_command(ToileCommand::Undo);
    assert_eq!(show(&st), [b, a], "one undo takes its place back");
}

/// `TOILE-377`: two peers draw a frame over one element at once. Both frames
/// stay, and one of them holds it, the same on each peer.
#[test]
fn two_frames_drawn_at_once_over_one_element_converge() {
    let mut a = ToileState::new();
    let note = draw(&mut a, RECT, 20.0, 20.0, 20.0, 20.0);
    let mut b = peer_of(&mut a);
    let from_a = a.handle_command(frame_over(0.0, 0.0, 200.0, 200.0));
    let from_b = b.handle_command(frame_over(10.0, 10.0, 90.0, 90.0));
    a.apply_remote(&from_b.update.clone().expect("a delta"));
    b.apply_remote(&from_a.update.clone().expect("a delta"));
    assert_eq!(a.layer_order(), b.layer_order());
    assert_eq!(a.holder_of(&note), b.holder_of(&note));
    let drawn = [made(&from_a), made(&from_b)];
    assert!(a.holder_of(&note).is_some_and(|f| drawn.contains(&f)));
    assert!(drawn.iter().all(|f| b.bounds_of(f).is_some()));
}
