use kurbo::{Point, Size};

use crate::logic::command::{BoolOp, InitContent, Sources, ToileCommand, ToileError, ToileEvent};
use crate::logic::document::values::{ElementKind, NodeId, ShapeKind};
use crate::logic::state::ToileState;
use ambre_core::id::{Element, Id};

fn add_rect(st: &mut ToileState, x: f64, y: f64, w: f64, h: f64) -> Id<Element> {
    add(st, ShapeKind::Rect, x, y, w, h)
}

fn add(st: &mut ToileState, shape: ShapeKind, x: f64, y: f64, w: f64, h: f64) -> Id<Element> {
    let out = st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(shape),
        at: Point::new(x, y),
        size: Size::new(w, h),
        content: InitContent::None,
        fill: None,
        correlate: None,
    });
    match out.display.into_iter().find_map(|e| match e {
        ToileEvent::ElementCreated { id, .. } => Some(id),
        _ => None,
    }) {
        Some(id) => id,
        None => panic!("no ElementCreated"),
    }
}

#[test]
fn union_of_two_rects_makes_one_path_element() {
    let mut st = ToileState::new();
    let a = add_rect(&mut st, 0.0, 0.0, 10.0, 10.0);
    let b = add_rect(&mut st, 5.0, 0.0, 10.0, 10.0);
    let out = st.handle_command(ToileCommand::BooleanOp {
        op: BoolOp::Union,
        ids: vec![a, b],
        sources: Sources::Consume,
        correlate: None,
    });
    // Sources consumed, one result element remains.
    assert_eq!(
        st.element_count(),
        ambre_core::Count::<ambre_core::Elements>::new(1)
    );
    assert!(out.update.is_some(), "should broadcast a CRDT delta");
}

#[test]
fn keep_sources_leaves_inputs() {
    let mut st = ToileState::new();
    let a = add_rect(&mut st, 0.0, 0.0, 10.0, 10.0);
    let b = add_rect(&mut st, 5.0, 0.0, 10.0, 10.0);
    st.handle_command(ToileCommand::BooleanOp {
        op: BoolOp::Union,
        ids: vec![a, b],
        sources: Sources::Keep,
        correlate: None,
    });
    assert_eq!(
        st.element_count(),
        ambre_core::Count::<ambre_core::Elements>::new(3)
    ); // two sources + result
}

#[test]
fn boolean_is_one_undo_item() {
    let mut st = ToileState::new();
    let a = add_rect(&mut st, 0.0, 0.0, 10.0, 10.0);
    let b = add_rect(&mut st, 5.0, 0.0, 10.0, 10.0);
    st.handle_command(ToileCommand::BooleanOp {
        op: BoolOp::Union,
        ids: vec![a, b],
        sources: Sources::Consume,
        correlate: None,
    });
    assert_eq!(
        st.element_count(),
        ambre_core::Count::<ambre_core::Elements>::new(1)
    );
    // One undo restores both sources and removes the result.
    st.handle_command(ToileCommand::Undo);
    assert_eq!(
        st.element_count(),
        ambre_core::Count::<ambre_core::Elements>::new(2)
    );
}

#[test]
fn fewer_than_two_eligible_is_rejected() {
    let mut st = ToileState::new();
    let a = add_rect(&mut st, 0.0, 0.0, 10.0, 10.0);
    let out = st.handle_command(ToileCommand::BooleanOp {
        op: BoolOp::Union,
        ids: vec![a],
        sources: Sources::Consume,
        correlate: None,
    });
    assert_eq!(
        st.element_count(),
        ambre_core::Count::<ambre_core::Elements>::new(1)
    );
    assert!(matches!(
        out.display.first(),
        Some(ToileEvent::Error(ToileError::BooleanNeedsTwo))
    ));
}

/// What the command made of `ids`, once it consumed them.
fn combined(st: &mut ToileState, op: BoolOp, ids: &[&Id<Element>]) -> Id<Element> {
    let out = st.handle_command(ToileCommand::BooleanOp {
        op,
        ids: ids.iter().map(|id| (*id).clone()).collect(),
        sources: Sources::Consume,
        correlate: None,
    });
    let made = out.display.into_iter().find_map(|e| match e {
        ToileEvent::ElementCreated { id, .. } => Some(id),
        _ => None,
    });
    made.expect("one shape is made")
}

/// `TOILE-FEAT-034`: a subtraction cuts the bottom shape, whichever the user
/// selected first.
#[test]
fn a_subtraction_cuts_the_bottom_shape() {
    for flipped in [false, true] {
        let mut st = ToileState::new();
        let bottom = add_rect(&mut st, 0.0, 0.0, 10.0, 10.0);
        let top = add_rect(&mut st, 5.0, 0.0, 10.0, 10.0);
        let ids = if flipped {
            [&top, &bottom]
        } else {
            [&bottom, &top]
        };
        let cut = combined(&mut st, BoolOp::Subtract, &ids);
        let shown = st.bounds_of(&cut).expect("a box");
        assert_eq!(shown, kurbo::Rect::new(0.0, 0.0, 5.0, 10.0));
    }
}

/// `TOILE-FEAT-134`: the result stands where its source stood: under what lay
/// over it, and in its group.
#[test]
fn the_result_takes_the_place_of_its_source() {
    for (op, under) in [(BoolOp::Subtract, 0), (BoolOp::Union, 1)] {
        let mut st = ToileState::new();
        let bottom = add_rect(&mut st, 0.0, 0.0, 10.0, 10.0);
        let between = add_rect(&mut st, 50.0, 0.0, 10.0, 10.0);
        let top = add_rect(&mut st, 5.0, 0.0, 10.0, 10.0);
        let over = add_rect(&mut st, 0.0, 50.0, 10.0, 10.0);
        let made = combined(&mut st, op, &[&bottom, &top]);
        let mut wanted = vec![between, over];
        wanted.insert(under, made);
        let wanted: Vec<_> = wanted.into_iter().map(NodeId::Element).collect();
        assert_eq!(st.layer_order(), wanted, "{op:?}");
    }

    let mut st = ToileState::new();
    let one = add_rect(&mut st, 0.0, 0.0, 10.0, 10.0);
    let two = add_rect(&mut st, 5.0, 0.0, 10.0, 10.0);
    st.handle_command(ToileCommand::GroupElements {
        ids: vec![one.clone(), two.clone()],
    });
    let group = st.enclosing_group(&one).expect("a group");
    let made = combined(&mut st, BoolOp::Union, &[&one, &two]);
    assert_eq!(st.enclosing_group(&made), Some(group));
}

/// `TOILE-FEAT-035`: a line bounds no area, so no combination takes it.
#[test]
fn a_line_is_no_source() {
    let mut st = ToileState::new();
    let one = add_rect(&mut st, 0.0, 0.0, 10.0, 10.0);
    let two = add_rect(&mut st, 5.0, 0.0, 10.0, 10.0);
    let line = add(&mut st, ShapeKind::Line, 0.0, 5.0, 20.0, 0.0);
    combined(&mut st, BoolOp::Union, &[&line, &one, &two]);
    assert!(st.bounds_of(&line).is_some(), "the line stays");
    let left = ambre_core::Count::<ambre_core::Elements>::new(2);
    assert_eq!(st.element_count(), left);
}
