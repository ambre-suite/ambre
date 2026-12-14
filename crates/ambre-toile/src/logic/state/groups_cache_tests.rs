use crate::logic::command::{ToileCommand, ToileError};
use crate::logic::document::values::{ElementKind, ShapeKind};
use ambre_core::crdt::CrdtName as _;
use ambre_core::id::{Element, Id};

use super::super::ToileState;
use super::tests::create;

/// The caches a fresh state builds from `st`'s document.
fn rebuilt_caches(st: &ToileState) -> String {
    let mut fresh = ToileState::new();
    fresh
        .import_snapshot(&st.export_snapshot())
        .expect("a board this build wrote");
    fresh.debug_caches()
}

fn frame_with(st: &mut ToileState, child: &Id<Element>) -> Id<Element> {
    let frame = create(st, ElementKind::Frame);
    st.handle_command(ToileCommand::SetFrameChildren {
        frame: frame.clone(),
        add: vec![child.clone()],
        remove: vec![],
    });
    frame
}

/// `TOILE-273`: a board that refuses the group's map refuses the group, and
/// each member stays in the frame it sat in. The group was once written
/// after the detach, so the cache dropped the frame link the board kept.
#[test]
fn a_refused_group_leaves_each_member_where_it_was() {
    let mut st = ToileState::new();
    let framed = create(&mut st, ElementKind::Shape(ShapeKind::Rect));
    let free = create(&mut st, ElementKind::Shape(ShapeKind::Rect));
    let frame = frame_with(&mut st, &framed);
    // A detached document refuses every write.
    st.doc.detach();
    assert!(st.doc.is_detached(), "the board is detached");

    let refused = st.group_inner(&[framed.clone(), free]);

    assert!(
        matches!(refused, Err(ToileError::WriteFailed)),
        "{refused:?}"
    );
    assert_eq!(st.membership_of(&frame), vec![framed.clone()]);
    assert_eq!(st.parents_of(&framed), std::slice::from_ref(&frame));
    assert_eq!(st.debug_caches(), rebuilt_caches(&st));
}

/// `TOILE-157`, the board side: ungrouping a group that no group or frame
/// holds leaves its children on the board. No parent names them, in the
/// caches or in the document.
#[test]
fn a_top_level_ungroup_hands_its_children_to_the_board() {
    let mut st = ToileState::new();
    let [x, y] = [(); 2].map(|()| create(&mut st, ElementKind::Shape(ShapeKind::Rect)));
    let group = st
        .group_inner(&[x.clone(), y.clone()])
        .expect("a group of two members");
    st.doc.commit();
    assert!(st.parents_of(&group).is_empty(), "the group is top-level");

    st.handle_command(ToileCommand::UngroupElements {
        groups: vec![group.clone()],
    });

    assert!(st.membership_of(&group).is_empty(), "the group is gone");
    for child in [&x, &y] {
        assert_eq!(st.parents_of(child), &[] as &[Id<Element>], "{child:?}");
    }
    assert_eq!(st.debug_caches(), rebuilt_caches(&st));
}

/// `TOILE-049`: an element joins a frame only out of its group. Two
/// concurrent adds leave its id twice on the group's list, and the test
/// writes the two entries directly. Moving it into a frame takes both
/// entries, so it is no longer grouped.
#[test]
fn a_member_listed_twice_leaves_its_group_for_a_frame() {
    let mut st = ToileState::new();
    let [x, y, r] = [(); 3].map(|()| create(&mut st, ElementKind::Shape(ShapeKind::Rect)));
    let group = st.group_inner(&[x, y]).expect("a group of two members");
    st.doc.commit();
    let list = st.children_list(&group).expect("the group's list");
    for _ in 0..2 {
        list.push(r.as_str()).expect("an attached board");
    }
    st.doc.commit();
    let mut st = {
        let mut fresh = ToileState::new();
        fresh
            .import_snapshot(&st.export_snapshot())
            .expect("a board this build wrote");
        fresh
    };
    assert_eq!(st.parents_of(&r), [group.clone(), group.clone()]);

    let frame = frame_with(&mut st, &r);

    assert_eq!(st.parents_of(&r), std::slice::from_ref(&frame));
    assert!(!st.children_of(&group).contains(&r), "still grouped");
    assert_eq!(st.debug_caches(), rebuilt_caches(&st));
}

/// A board stored before `TOILE-271` can name a deleted element on a
/// frame's list. Such a board loads, and a remove of the stale id or a
/// delete of the frame leaves caches equal to a rebuild.
#[test]
fn a_stored_frame_list_naming_a_deleted_element_still_edits() {
    let mut old = ToileState::new();
    let gone = create(&mut old, ElementKind::Shape(ShapeKind::Rect));
    let frame = frame_with(&mut old, &gone);
    // The delete of an older build: the element goes, its entry stays.
    old.doc
        .get_map(super::super::Root::Elements.as_str())
        .delete(gone.as_str())
        .expect("an attached board takes the delete");
    old.doc.commit();
    let stored = old.export_snapshot();
    let load = || {
        let mut st = ToileState::new();
        st.import_snapshot(&stored)
            .expect("a board this build wrote");
        st
    };

    let mut st = load();
    assert!(st.bounds_of(&gone).is_none(), "the element is gone");
    assert_eq!(st.membership_of(&frame), vec![gone.clone()]);
    st.handle_command(ToileCommand::SetFrameChildren {
        frame: frame.clone(),
        add: vec![],
        remove: vec![gone.clone()],
    });
    assert_eq!(st.membership_of(&frame), Vec::<Id<Element>>::new());
    assert_eq!(st.debug_caches(), rebuilt_caches(&st));

    let mut st = load();
    st.handle_command(ToileCommand::DeleteElements { ids: vec![frame] });
    assert_eq!(st.parents_of(&gone), &[] as &[Id<Element>]);
    assert_eq!(st.debug_caches(), rebuilt_caches(&st));
}
