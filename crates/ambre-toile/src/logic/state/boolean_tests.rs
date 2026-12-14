use kurbo::{Point, Size};

use crate::logic::command::{BoolOp, InitContent, Sources, ToileCommand, ToileError, ToileEvent};
use crate::logic::document::values::{ElementKind, ShapeKind};
use crate::logic::state::ToileState;
use ambre_core::id::{Element, Id};

fn add_rect(st: &mut ToileState, x: f64, y: f64, w: f64, h: f64) -> Id<Element> {
    let out = st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Rect),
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
