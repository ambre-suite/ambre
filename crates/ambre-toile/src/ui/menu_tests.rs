use super::*;
use crate::message::{
    DisplayElement, DisplayGeom, DisplayNode, DisplayViewport, ElementStyle, Viewport,
};
use kurbo::Affine;

fn eid(s: &str) -> Id<Element> {
    Id::<Element>::from_text(s.to_owned())
}

fn elem(
    id: &str,
    kind: ElementKind,
    bounds: Rect,
    locked: crate::message::LockState,
) -> DisplayElement {
    DisplayElement {
        id: eid(id),
        kind,
        transform: Affine::IDENTITY,
        bounds,
        locked,
        style: ElementStyle::default(),
        geom: match kind {
            ElementKind::Group => DisplayGeom::Group,
            ElementKind::Frame => DisplayGeom::Frame(String::new()),
            _ => DisplayGeom::Rect(String::new().into()),
        },
        link: None,
        group: None,
        frame: None,
        laid: None,
        placed_by: Default::default(),
    }
}

fn viewport(nodes: Vec<DisplayElement>) -> DisplayViewport {
    DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: Px::<Board>::new(20.0),
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Viewport::default(),
        nodes: nodes.into_iter().map(DisplayNode::Element).collect(),
    }
}

/// The selection's whole display data, as Logic sends it (off-screen
/// included). The tests build a viewport holding the whole selection, so the
/// extracted elements are the same set.
fn els(dv: &DisplayViewport) -> Vec<DisplayElement> {
    dv.nodes
        .iter()
        .filter_map(|n| match n {
            DisplayNode::Element(e) => Some(e.clone()),
            _ => None,
        })
        .collect()
}

fn r(x0: f64, y0: f64, x1: f64, y1: f64) -> Rect {
    Rect::new(x0, y0, x1, y1)
}

/// `TOILE-IO-192`, `TOILE-IO-189`: a frame selected alone offers its image, which
/// resolves to the PNG export of that frame. A sticky, or the frame with
/// another element, offers none and sends nothing.
#[test]
fn a_lone_frame_offers_its_png_and_nothing_else_does() {
    let unlocked = crate::message::LockState::Unlocked;
    let dv = viewport(vec![
        elem("f", ElementKind::Frame, r(0.0, 0.0, 100.0, 50.0), unlocked),
        elem(
            "s",
            ElementKind::Sticky,
            r(200.0, 0.0, 210.0, 10.0),
            unlocked,
        ),
    ]);
    let offers = |selection: &[Id<Element>]| {
        let scope = ctx_scope_for(selection, None, &els(&dv), &[], &dv);
        context_menu_ids(&scope).contains(&Some(EXPORT_FRAME_PNG))
    };
    assert!(offers(&[eid("f")]));
    assert!(!offers(&[eid("s")]));
    assert!(!offers(&[eid("f"), eid("s")]));
    let sent = resolve_menu_command(EXPORT_FRAME_PNG, &[eid("f")], None, &els(&dv), &dv)
        .expect("the resolver knows the entry");
    assert!(matches!(
        sent.as_slice(),
        [ToileCommand::Interop(ambre_bus::interop::InteropRequest::Export(
            crate::message::ToileExport::Png(crate::message::PngScope::Frame(id))
        ))] if *id == eid("f")
    ));
    let none = resolve_menu_command(EXPORT_FRAME_PNG, &[eid("s")], None, &els(&dv), &dv)
        .expect("the resolver knows the entry");
    assert!(none.is_empty());
}

/// `TOILE-UI-047`: an entry that does not apply is left out. One unlocked
/// element in no frame gets no ungroup, unlock, align, distribute or frame
/// entry, and the empty board gets paste and select all alone.
#[test]
fn an_entry_that_does_not_apply_is_left_out() {
    let dv = viewport(vec![elem(
        "a",
        ElementKind::Sticky,
        r(0.0, 0.0, 10.0, 10.0),
        crate::message::LockState::Unlocked,
    )]);
    let scope = ctx_scope_for(&[eid("a")], None, &els(&dv), &[], &dv);
    let ids: Vec<StaticKey<Commands>> = context_menu_ids(&scope).into_iter().flatten().collect();
    for omitted in [
        UNGROUP,
        UNLOCK,
        ALIGN_LEFT,
        DISTRIBUTE_H,
        ADD_TO_FRAME,
        REMOVE_FROM_FRAME,
    ] {
        assert!(!ids.contains(&omitted), "{omitted:?} does not apply");
    }
    let empty: Vec<StaticKey<Commands>> = context_menu_ids(&CtxScope::default())
        .into_iter()
        .flatten()
        .collect();
    assert_eq!(empty, [CUT, COPY, PASTE], "the clipboard alone");
}

/// `CHROME-216`: over a lone unlocked element, the menu lists the rows of
/// the mockup in its groups. The clipboard comes first, then duplicate and
/// delete, then the link and the reactions, then the order, the group and the
/// lock. Group joins two elements or more, so the entry builder disables it
/// for a lone shape. No single step shows.
#[test]
fn a_lone_shape_menu_lists_the_rows_of_the_mockup() {
    let dv = viewport(vec![elem(
        "a",
        ElementKind::Sticky,
        r(0.0, 0.0, 10.0, 10.0),
        crate::message::LockState::Unlocked,
    )]);
    let mut scope = ctx_scope_for(&[eid("a")], None, &els(&dv), &[], &dv);
    scope.marks.votable = Votable::Yes;
    assert_eq!(
        context_menu_ids(&scope),
        [
            Some(CUT),
            Some(COPY),
            Some(PASTE),
            None,
            Some(DUPLICATE),
            Some(DELETE),
            None,
            Some(crate::ui::menu_bar::LINK_SET),
            Some(REACT_THUMBSUP),
            Some(REACT_HEART),
            Some(REACT_CHECK),
            Some(REACT_PARTY),
            Some(VOTE),
            None,
            Some(BRING_FRONT),
            Some(SEND_BACK),
            Some(GROUP),
            Some(LOCK),
        ]
    );
    assert!(
        resolve_menu_command(GROUP, &[eid("a")], None, &els(&dv), &dv)
            .is_some_and(|commands| commands.is_empty()),
        "one element forms no group, and the entry sends nothing"
    );
    let dv = viewport(vec![
        elem(
            "a",
            ElementKind::Sticky,
            r(0.0, 0.0, 10.0, 10.0),
            crate::message::LockState::Unlocked,
        ),
        elem(
            "b",
            ElementKind::Sticky,
            r(20.0, 0.0, 30.0, 10.0),
            crate::message::LockState::Unlocked,
        ),
    ]);
    let scope = ctx_scope_for(&[eid("a"), eid("b")], None, &els(&dv), &[], &dv);
    let ids: Vec<Option<StaticKey<Commands>>> = context_menu_ids(&scope);
    assert_eq!(
        ids.get(12..16),
        Some(&[Some(BRING_FRONT), Some(SEND_BACK), Some(GROUP), Some(LOCK)][..]),
        "a pair keeps group between the order and the lock"
    );
}

/// `TOILE-UI-150`: where two frames hold the selection, the entries
/// target the front-most one, the later in the painted order.
#[test]
fn overlapping_frames_resolve_to_the_front_most() {
    let dv = viewport(vec![
        elem(
            "back",
            ElementKind::Frame,
            r(0.0, 0.0, 100.0, 100.0),
            crate::message::LockState::Unlocked,
        ),
        elem(
            "front",
            ElementKind::Frame,
            r(5.0, 5.0, 50.0, 50.0),
            crate::message::LockState::Unlocked,
        ),
        elem(
            "a",
            ElementKind::Sticky,
            r(10.0, 10.0, 20.0, 20.0),
            crate::message::LockState::Unlocked,
        ),
    ]);
    let scope = ctx_scope_for(&[eid("a")], None, &els(&dv), &[], &dv);
    assert_eq!(scope.containing_frame, Some(eid("front")));
}

#[test]
fn react_emoji_resolves_to_one_command_for_the_selection() {
    let dv = viewport(vec![
        elem(
            "a",
            ElementKind::Sticky,
            r(0.0, 0.0, 10.0, 10.0),
            crate::message::LockState::Unlocked,
        ),
        elem(
            "b",
            ElementKind::Sticky,
            r(0.0, 0.0, 10.0, 10.0),
            crate::message::LockState::Unlocked,
        ),
    ]);
    let cmds =
        resolve_menu_command(REACT_THUMBSUP, &[eid("a"), eid("b")], None, &els(&dv), &dv).unwrap();
    match cmds.as_slice() {
        [ToileCommand::ToggleReaction { targets, kind }] => {
            let names: Vec<&str> = targets.iter().map(|t| t.as_str()).collect();
            assert_eq!(names, ["a", "b"]);
            assert_eq!(
                *kind,
                ReactionKind::Emoji(ambre_bus::Emoji::from("\u{1F44D}"))
            );
        }
        other => panic!("expected one toggle, got {other:?}"),
    }
}

/// `TOILE-UI-146`: an emoji entry over no element emits no command.
#[test]
fn an_emoji_over_nothing_emits_no_command() {
    let dv = viewport(vec![]);
    for (id, _) in REACTION_EMOJI {
        let commands = resolve_menu_command(*id, &[], None, &[], &dv).expect("a known entry");
        assert!(commands.is_empty(), "{id:?}: {commands:?}");
    }
}

#[test]
fn empty_selection_is_empty_canvas_scope() {
    let dv = viewport(vec![]);
    let scope = ctx_scope_for(&[], None, &els(&dv), &[], &dv);
    assert_eq!(scope, CtxScope::default());
    assert_eq!(scope.site, ClickSite::Canvas);
}

#[test]
fn single_unlocked_element_scope() {
    let dv = viewport(vec![elem(
        "a",
        ElementKind::Sticky,
        r(0.0, 0.0, 10.0, 10.0),
        crate::message::LockState::Unlocked,
    )]);
    let scope = ctx_scope_for(&[eid("a")], None, &els(&dv), &[], &dv);
    assert_eq!(scope.site, ClickSite::Selection);
    assert_eq!(scope.count, Count::<Elements>::new(1));
    assert!(!scope.multi());
    assert_eq!(scope.groups, GroupHeld::NoGroup);
    assert_eq!(scope.locks, LockMix::Unlocked);
}

#[test]
fn multi_selection_enables_group() {
    let dv = viewport(vec![
        elem(
            "a",
            ElementKind::Sticky,
            r(0.0, 0.0, 10.0, 10.0),
            crate::message::LockState::Unlocked,
        ),
        elem(
            "b",
            ElementKind::Sticky,
            r(20.0, 0.0, 30.0, 10.0),
            crate::message::LockState::Unlocked,
        ),
    ]);
    let scope = ctx_scope_for(&[eid("a"), eid("b")], None, &els(&dv), &[], &dv);
    assert!(scope.multi());
    assert_eq!(scope.count, Count::<Elements>::new(2));
}

#[test]
fn group_and_locked_flags() {
    let dv = viewport(vec![
        elem(
            "g",
            ElementKind::Group,
            r(0.0, 0.0, 10.0, 10.0),
            crate::message::LockState::Unlocked,
        ),
        elem(
            "l",
            ElementKind::Sticky,
            r(0.0, 0.0, 5.0, 5.0),
            crate::message::LockState::Locked,
        ),
    ]);
    let scope = ctx_scope_for(&[eid("g"), eid("l")], None, &els(&dv), &[], &dv);
    assert_eq!(scope.groups, GroupHeld::Group);
    assert_eq!(scope.locks, LockMix::Both);
}

#[test]
fn containing_frame_detected() {
    let dv = viewport(vec![
        elem(
            "f",
            ElementKind::Frame,
            r(0.0, 0.0, 100.0, 100.0),
            crate::message::LockState::Unlocked,
        ),
        elem(
            "a",
            ElementKind::Sticky,
            r(10.0, 10.0, 20.0, 20.0),
            crate::message::LockState::Unlocked,
        ),
    ]);
    let scope = ctx_scope_for(&[eid("a")], None, &els(&dv), &[], &dv);
    assert_eq!(scope.containing_frame, Some(eid("f")));
}

#[test]
fn no_frame_when_selection_outside() {
    let dv = viewport(vec![
        elem(
            "f",
            ElementKind::Frame,
            r(0.0, 0.0, 30.0, 30.0),
            crate::message::LockState::Unlocked,
        ),
        elem(
            "a",
            ElementKind::Sticky,
            r(100.0, 100.0, 110.0, 110.0),
            crate::message::LockState::Unlocked,
        ),
    ]);
    let scope = ctx_scope_for(&[eid("a")], None, &els(&dv), &[], &dv);
    assert_eq!(scope.containing_frame, None);
}

/// `TOILE-UI-384`: an element a frame holds, dragged out of that frame's
/// box, is still offered removal. Adding needs a box that holds it, so
/// add is not offered.
#[test]
fn a_framed_element_outside_every_box_is_offered_removal() {
    let dv = viewport(vec![
        elem(
            "f",
            ElementKind::Frame,
            r(0.0, 0.0, 30.0, 30.0),
            crate::message::LockState::Unlocked,
        ),
        elem(
            "a",
            ElementKind::Sticky,
            r(100.0, 100.0, 110.0, 110.0),
            crate::message::LockState::Unlocked,
        ),
    ]);
    let scope = ctx_scope_for(&[eid("a")], None, &els(&dv), &[eid("a")], &dv);
    assert_eq!(scope.framed, FrameHeld::Framed);
    let ids: Vec<StaticKey<Commands>> = context_menu_ids(&scope).into_iter().flatten().collect();
    assert!(ids.contains(&REMOVE_FROM_FRAME), "removal not offered");
    assert!(
        !ids.contains(&ADD_TO_FRAME),
        "add offered with no frame box"
    );
}

/// `TOILE-UI-047`: a box that holds an element no frame lists offers add,
/// never a removal that would change nothing.
#[test]
fn an_unframed_element_inside_a_box_is_offered_add_only() {
    let dv = viewport(vec![
        elem(
            "f",
            ElementKind::Frame,
            r(0.0, 0.0, 100.0, 100.0),
            crate::message::LockState::Unlocked,
        ),
        elem(
            "a",
            ElementKind::Sticky,
            r(10.0, 10.0, 20.0, 20.0),
            crate::message::LockState::Unlocked,
        ),
    ]);
    let scope = ctx_scope_for(&[eid("a")], None, &els(&dv), &[], &dv);
    let ids: Vec<StaticKey<Commands>> = context_menu_ids(&scope).into_iter().flatten().collect();
    assert!(ids.contains(&ADD_TO_FRAME));
    assert!(!ids.contains(&REMOVE_FROM_FRAME));
}

/// The culled viewport holds only `a`; `b` is off-screen but in the
/// selection data Logic sent. The scope counts and flags both
/// (`TOILE-UI-134`).
#[test]
fn off_screen_selection_counts_in_scope() {
    let dv = viewport(vec![elem(
        "a",
        ElementKind::Sticky,
        r(0.0, 0.0, 10.0, 10.0),
        crate::message::LockState::Unlocked,
    )]);
    let selected = vec![
        elem(
            "a",
            ElementKind::Sticky,
            r(0.0, 0.0, 10.0, 10.0),
            crate::message::LockState::Unlocked,
        ),
        elem(
            "b",
            ElementKind::Sticky,
            r(1000.0, 1000.0, 1010.0, 1010.0),
            crate::message::LockState::Locked,
        ),
    ];
    let scope = ctx_scope_for(&[eid("a"), eid("b")], None, &selected, &[], &dv);
    assert_eq!(scope.count, Count::<Elements>::new(2));
    assert!(scope.multi());
    assert_eq!(scope.locks, LockMix::Both);
}

/// A lock mix that has read both states stays `Both`, whatever it reads
/// next, and an empty one offers neither command.
#[test]
fn a_lock_mix_keeps_both_states_once_read() {
    use LockState::{Locked, Unlocked};
    assert!(!LockMix::Empty.any_locked() && !LockMix::Empty.any_unlocked());
    let both = LockMix::Empty.with(Locked).with(Unlocked);
    assert_eq!(both, LockMix::Both);
    assert_eq!(both.with(Locked), LockMix::Both);
    assert_eq!(both.with(Unlocked), LockMix::Both);
    assert!(both.any_locked() && both.any_unlocked());
    assert_eq!(LockMix::Empty.with(Locked).with(Locked), LockMix::Locked);
    assert_eq!(LockMix::Empty.with(Unlocked), LockMix::Unlocked);
}

#[test]
fn copy_cut_delete_resolve() {
    let dv = viewport(vec![elem(
        "a",
        ElementKind::Sticky,
        r(0.0, 0.0, 10.0, 10.0),
        crate::message::LockState::Unlocked,
    )]);
    let sel = vec![eid("a")];
    assert!(matches!(
        resolve_menu_command(COPY, &sel, None, &els(&dv), &dv).unwrap().as_slice(),
        [ToileCommand::CopyElements { ids, .. }] if ids == &sel
    ));
    assert!(matches!(
        resolve_menu_command(CUT, &sel, None, &els(&dv), &dv)
            .unwrap()
            .as_slice(),
        [
            ToileCommand::CopyElements { .. },
            ToileCommand::CutElements { .. }
        ]
    ));
    assert!(matches!(
        resolve_menu_command(DELETE, &sel, None, &els(&dv), &dv).unwrap().as_slice(),
        [ToileCommand::DeleteElements { ids }] if ids == &sel
    ));
}

#[test]
fn duplicate_carries_nudge() {
    let dv = viewport(vec![elem(
        "a",
        ElementKind::Sticky,
        r(0.0, 0.0, 10.0, 10.0),
        crate::message::LockState::Unlocked,
    )]);
    let out = resolve_menu_command(DUPLICATE, &[eid("a")], None, &els(&dv), &dv).unwrap();
    assert!(matches!(
        out.as_slice(),
        [ToileCommand::DuplicateElements { delta, .. }]
            if *delta == duplicate_delta()
    ));
}

#[test]
fn group_ungroup_resolve() {
    let dv = viewport(vec![
        elem(
            "g",
            ElementKind::Group,
            r(0.0, 0.0, 10.0, 10.0),
            crate::message::LockState::Unlocked,
        ),
        elem(
            "a",
            ElementKind::Sticky,
            r(0.0, 0.0, 5.0, 5.0),
            crate::message::LockState::Unlocked,
        ),
    ]);
    assert!(matches!(
        resolve_menu_command(GROUP, &[eid("a"), eid("g")], None, &els(&dv), &dv)
            .unwrap()
            .as_slice(),
        [ToileCommand::GroupElements { .. }]
    ));
    // Ungroup emits only for the group node, not the plain sticky.
    let out = resolve_menu_command(UNGROUP, &[eid("a"), eid("g")], None, &els(&dv), &dv).unwrap();
    assert!(matches!(
        out.as_slice(),
        [ToileCommand::UngroupElements { groups }] if groups == &[eid("g")]
    ));
}

/// `TOILE-094`: the menu entry and the chord each send one ungroup for a
/// selection of several groups, never one per id.
#[test]
fn ungrouping_a_selection_sends_one_command() {
    let dv = viewport(vec![
        elem(
            "g",
            ElementKind::Group,
            r(0.0, 0.0, 10.0, 10.0),
            crate::message::LockState::Unlocked,
        ),
        elem(
            "h",
            ElementKind::Group,
            r(20.0, 0.0, 30.0, 10.0),
            crate::message::LockState::Unlocked,
        ),
        elem(
            "a",
            ElementKind::Sticky,
            r(0.0, 0.0, 5.0, 5.0),
            crate::message::LockState::Unlocked,
        ),
    ]);
    let sel = [eid("g"), eid("a"), eid("h")];
    let out = resolve_menu_command(UNGROUP, &sel, None, &els(&dv), &dv).unwrap();
    assert!(matches!(
        out.as_slice(),
        [ToileCommand::UngroupElements { groups }] if groups == &[eid("g"), eid("h")]
    ));
    assert!(matches!(
        ungroup_chord(&sel),
        Some(ToileCommand::UngroupElements { groups }) if groups == sel
    ));
    assert!(ungroup_chord(&[]).is_none());
}

#[test]
fn reorder_is_one_command_for_the_selection() {
    let dv = viewport(vec![
        elem(
            "a",
            ElementKind::Sticky,
            r(0.0, 0.0, 5.0, 5.0),
            crate::message::LockState::Unlocked,
        ),
        elem(
            "b",
            ElementKind::Sticky,
            r(6.0, 0.0, 10.0, 5.0),
            crate::message::LockState::Unlocked,
        ),
    ]);
    let out =
        resolve_menu_command(BRING_FRONT, &[eid("a"), eid("b")], None, &els(&dv), &dv).unwrap();
    assert!(matches!(
        out.as_slice(),
        [ToileCommand::ReorderAll {
            nodes,
            to: ZTarget::Front,
        }] if nodes.len() == 2
    ));
}

#[test]
fn lock_unlock_resolve() {
    let dv = viewport(vec![elem(
        "a",
        ElementKind::Sticky,
        r(0.0, 0.0, 10.0, 10.0),
        crate::message::LockState::Unlocked,
    )]);
    assert!(matches!(
        resolve_menu_command(LOCK, &[eid("a")], None, &els(&dv), &dv)
            .unwrap()
            .as_slice(),
        [ToileCommand::LockElements {
            lock: crate::message::LockState::Locked,
            ..
        }]
    ));
    assert!(matches!(
        resolve_menu_command(UNLOCK, &[eid("a")], None, &els(&dv), &dv)
            .unwrap()
            .as_slice(),
        [ToileCommand::LockElements {
            lock: crate::message::LockState::Unlocked,
            ..
        }]
    ));
}

#[test]
fn add_to_frame_targets_container() {
    let dv = viewport(vec![
        elem(
            "f",
            ElementKind::Frame,
            r(0.0, 0.0, 100.0, 100.0),
            crate::message::LockState::Unlocked,
        ),
        elem(
            "a",
            ElementKind::Sticky,
            r(10.0, 10.0, 20.0, 20.0),
            crate::message::LockState::Unlocked,
        ),
    ]);
    let out = resolve_menu_command(ADD_TO_FRAME, &[eid("a")], None, &els(&dv), &dv).unwrap();
    assert!(matches!(
        out.as_slice(),
        [ToileCommand::SetFrameChildren { frame, add, remove }]
            if frame == &eid("f") && add == &vec![eid("a")] && remove.is_empty()
    ));
}

/// `TOILE-UI-149`: the removal names the selection and no frame, even when
/// a frame other than the element's parent contains its box. Logic resolves
/// the parent.
#[test]
fn remove_from_frame_names_no_frame() {
    let dv = viewport(vec![
        elem(
            "f",
            ElementKind::Frame,
            r(0.0, 0.0, 100.0, 100.0),
            crate::message::LockState::Unlocked,
        ),
        elem(
            "a",
            ElementKind::Sticky,
            r(10.0, 10.0, 20.0, 20.0),
            crate::message::LockState::Unlocked,
        ),
    ]);
    let out = resolve_menu_command(REMOVE_FROM_FRAME, &[eid("a")], None, &els(&dv), &dv).unwrap();
    assert!(matches!(
        out.as_slice(),
        [ToileCommand::RemoveFromFrames { ids }] if ids == &vec![eid("a")]
    ));
}

#[test]
fn paste_and_select_all_are_ui_only() {
    let dv = viewport(vec![]);
    assert!(
        resolve_menu_command(PASTE, &[], None, &els(&dv), &dv)
            .unwrap()
            .is_empty()
    );
    assert!(
        resolve_menu_command(SELECT_ALL, &[], None, &els(&dv), &dv)
            .unwrap()
            .is_empty()
    );
}

/// `TOILE-UI-152`: an id the resolver does not know is refused, never passed
/// as a view-only intent.
#[test]
fn an_unknown_id_is_refused_not_ui_only() {
    let dv = viewport(vec![]);
    assert!(
        resolve_menu_command(
            StaticKey::<Commands>::new("toile.unknown"),
            &[],
            None,
            &els(&dv),
            &dv
        )
        .is_none()
    );
}

/// Every align id resolves to one batch over the whole selection. The
/// arithmetic is Logic's, because the culled display does not carry the
/// boxes that sit off screen.
#[test]
fn an_align_id_resolves_to_one_batch_over_the_selection() {
    let dv = viewport(vec![
        elem(
            "a",
            ElementKind::Sticky,
            r(0.0, 0.0, 10.0, 10.0),
            crate::message::LockState::Unlocked,
        ),
        elem(
            "b",
            ElementKind::Sticky,
            r(40.0, 0.0, 10.0, 10.0),
            crate::message::LockState::Unlocked,
        ),
    ]);
    let sel = [eid("a"), eid("b")];
    for (id, want) in [
        (ALIGN_LEFT, AlignOp::Left),
        (ALIGN_HCENTER, AlignOp::HCenter),
        (ALIGN_RIGHT, AlignOp::Right),
        (ALIGN_TOP, AlignOp::Top),
        (ALIGN_VCENTER, AlignOp::VCenter),
        (ALIGN_BOTTOM, AlignOp::Bottom),
        (DISTRIBUTE_H, AlignOp::DistributeH),
        (DISTRIBUTE_V, AlignOp::DistributeV),
    ] {
        let out = resolve_menu_command(id, &sel, None, &els(&dv), &dv).unwrap();
        assert!(
            matches!(
                out.as_slice(),
                [ToileCommand::AlignElements { ids, op }]
                    if ids.as_slice() == sel && *op == want
            ),
            "{id:?} resolved to {out:?}"
        );
    }
}

/// `TOILE-UI-126`: a locked selection omits the entries that would move or
/// remove it. Cut, delete, duplicate and the four z-order moves go; copy,
/// paste and unlock stay.
#[test]
fn a_locked_selection_omits_move_and_remove_entries() {
    use crate::message::LockState::{Locked, Unlocked};
    let at = r(0.0, 0.0, 10.0, 10.0);
    let dv = viewport(vec![
        elem("held", ElementKind::Group, at, Locked),
        elem("free", ElementKind::Sticky, at, Unlocked),
    ]);
    // The locked one alone, then beside a free one.
    for selection in [vec![eid("held")], vec![eid("held"), eid("free")]] {
        let scope = ctx_scope_for(&selection, None, &els(&dv), &[], &dv);
        let ids: Vec<StaticKey<Commands>> =
            context_menu_ids(&scope).into_iter().flatten().collect();
        for omitted in [
            CUT,
            DELETE,
            DUPLICATE,
            BRING_FRONT,
            FORWARD,
            BACKWARD,
            SEND_BACK,
            UNGROUP,
        ] {
            assert!(
                !ids.contains(&omitted),
                "{omitted:?} must be omitted when locked"
            );
        }
        for kept in [COPY, PASTE, UNLOCK] {
            assert!(ids.contains(&kept), "{kept:?} must stay when locked");
        }
        assert_eq!(ids.contains(&LOCK), selection.len() == 2);
    }
}

/// `TOILE-UI-564`, `TOILE-UI-567`: the menu offers the link over one unlocked
/// element alone. Each selection keeps the reactions, locked or not.
#[test]
fn the_menu_links_one_unlocked_element() {
    use crate::message::LockState::{Locked, Unlocked};
    let at = r(0.0, 0.0, 10.0, 10.0);
    let dv = viewport(vec![
        elem("held", ElementKind::Sticky, at, Locked),
        elem("free", ElementKind::Sticky, at, Unlocked),
        elem("other", ElementKind::Sticky, at, Unlocked),
    ]);
    for (selection, linked) in [
        (vec![eid("free")], true),
        (vec![eid("held")], false),
        (vec![eid("free"), eid("other")], false),
    ] {
        let scope = ctx_scope_for(&selection, None, &els(&dv), &[], &dv);
        let ids: Vec<_> = context_menu_ids(&scope).into_iter().flatten().collect();
        let link = ids.contains(&crate::ui::menu_bar::LINK_SET);
        assert_eq!(link, linked, "{selection:?}");
        assert!(ids.contains(&REACT_HEART), "{selection:?} takes a reaction");
    }
}

/// An unlocked selection keeps the full clipboard and z-order sets.
#[test]
fn an_unlocked_selection_keeps_the_full_set() {
    let dv = viewport(vec![elem(
        "a",
        ElementKind::Sticky,
        r(0.0, 0.0, 10.0, 10.0),
        crate::message::LockState::Unlocked,
    )]);
    let scope = ctx_scope_for(&[eid("a")], None, &els(&dv), &[], &dv);
    let ids: Vec<StaticKey<Commands>> = context_menu_ids(&scope).into_iter().flatten().collect();
    for kept in [CUT, COPY, PASTE, DUPLICATE, DELETE, BRING_FRONT, SEND_BACK] {
        assert!(ids.contains(&kept), "{kept:?} must stay when unlocked");
    }
}
