//! The commit-free `*_inner` helpers (`toile-import-export`). Several creates,
//! a restyle and a group must share ONE `doc.commit()` and collapse to ONE
//! undo item, the invariant `apply_import` relies on.

use crate::message::LookEdit;
use ambre_core::index::Pos;
use ambre_core::{Px, Rgba, StoredBoard};
use kurbo::{Point, Size};

use crate::logic::align::AlignOp;
use crate::logic::command::{
    DisplayGeom, DisplayNode, ElementCreation, InitContent, ToileCommand, ToileEvent,
};
use crate::logic::document::values::{ElementKind, ElementStyle, NodeId, ShapeKind};
use crate::logic::state::ToileState;
use ambre_bus::Token;
use ambre_core::id::{Element, Id, User};
use ambre_core::{Authored, Instant};

/// The label of `id`, or `None` when its map holds no body.
fn label_of(st: &ToileState, id: &Id<Element>) -> Option<String> {
    st.debug_viewport().nodes.into_iter().find_map(|n| match n {
        DisplayNode::Element(e) if &e.id == id => e.geom.body().map(|body| body.text().to_owned()),
        _ => None,
    })
}

/// The one element a create or a paste answers.
fn made(out: &crate::logic::command::ToileOutcome) -> Id<Element> {
    out.display
        .iter()
        .find_map(|e| match e {
            ToileEvent::ElementCreated { id, .. } => Some(id.clone()),
            _ => None,
        })
        .expect("an element is made")
}

/// `TOILE-313`: a shape keeps a label through a cut and its undo. A paste
/// carries one too, even from a shape of version 2 that held none.
#[test]
fn a_shape_keeps_its_label_through_a_cut_undo_and_a_paste() {
    let mut st = ToileState::new();
    let id = made(&st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Rect),
        at: Point::ZERO,
        size: Size::new(100.0, 60.0),
        content: InitContent::None,
        fill: None,
        correlate: None,
    }));
    st.handle_command(ToileCommand::DeleteElements {
        ids: vec![id.clone()],
    });
    assert_eq!(label_of(&st, &id), None, "the cut takes the shape");
    st.handle_command(ToileCommand::Undo);
    assert_eq!(
        label_of(&st, &id).as_deref(),
        Some(""),
        "the undo brings the label back"
    );
    let wrote = st.handle_command(ToileCommand::SetText {
        id: id.clone(),
        base: String::new().into(),
        text: "Discovery".into(),
    });
    assert!(wrote.update.is_some(), "the restored label takes words");
    assert_eq!(label_of(&st, &id).as_deref(), Some("Discovery"));

    // A shape of version 2: its map holds no body.
    let _ = st
        .element_map(&id)
        .expect("the shape")
        .delete(super::ElementKey::Body);
    st.doc.commit();
    let copy = st.handle_command(ToileCommand::CopyElements {
        ids: vec![id.clone()],
        ticket: None,
    });
    let payload = copy
        .display
        .iter()
        .find_map(|e| match e {
            ToileEvent::Clipboard(_, p) => Some(p.clone()),
            _ => None,
        })
        .expect("a payload");
    let pasted = made(&st.handle_command(ToileCommand::PasteElements {
        payload,
        at: Point::new(0.0, 200.0),
    }));
    assert_ne!(pasted, id);
    assert_eq!(
        label_of(&st, &pasted).as_deref(),
        Some(""),
        "the paste carries a label"
    );
}

fn rect_at(st: &mut ToileState, x: f64) -> Id<Element> {
    st.create_element_inner(
        ElementKind::Shape(ShapeKind::Rect),
        Point::new(x, 0.0),
        Size::new(10.0, 10.0),
        InitContent::None,
        None,
    )
    .expect("create")
}

/// `TOILE-IO-059`: an image create naming an import slot Sync has not
/// answered is refused, so the slot's token never lands in the document.
#[test]
fn an_image_naming_a_pending_slot_is_refused() {
    let mut st = ToileState::new();
    let refused = st.create_element_inner(
        ElementKind::Image,
        Point::ZERO,
        Size::new(10.0, 10.0),
        InitContent::Image(crate::logic::command::MediaRef::Pending(
            Pos::<crate::logic::command::ImportSlot>::ZERO,
        )),
        None,
    );
    assert_eq!(
        refused,
        Err(crate::logic::command::ToileError::ContentKindMismatch)
    );
    assert_eq!(
        st.element_count(),
        ambre_core::Count::<ambre_core::Elements>::ZERO
    );
}

#[test]
fn many_inner_creates_share_one_undo_item() {
    let mut st = ToileState::new();
    for i in 0..5 {
        rect_at(&mut st, i as f64 * 20.0);
    }
    st.doc.commit();
    assert_eq!(
        st.element_count(),
        ambre_core::Count::<ambre_core::Elements>::new(5)
    );
    // A single Undo unwinds all five: they landed in one commit.
    st.handle_command(ToileCommand::Undo);
    assert_eq!(
        st.element_count(),
        ambre_core::Count::<ambre_core::Elements>::ZERO
    );
}

#[test]
fn create_restyle_and_group_are_one_undo_item() {
    let mut st = ToileState::new();
    let a = rect_at(&mut st, 0.0);
    let b = rect_at(&mut st, 20.0);
    let style = ElementStyle {
        fill: Some(Rgba::from_bits(0x3366_CCFF)),
        ..ElementStyle::default()
    };
    assert!(st.restyle_inner(std::slice::from_ref(&a), &style));
    assert!(st.group_inner(&[a, b]).is_ok());
    st.doc.commit();
    st.rematerialize_layers();
    st.recompute_groups();
    // Two rects plus the group element.
    assert_eq!(
        st.element_count(),
        ambre_core::Count::<ambre_core::Elements>::new(3)
    );
    // One Undo removes the whole batch (creates + restyle + group).
    st.handle_command(ToileCommand::Undo);
    assert_eq!(
        st.element_count(),
        ambre_core::Count::<ambre_core::Elements>::ZERO
    );
}

/// A session whose counter reached `u32::MAX` mints no further id. Each
/// create refuses, and the element that holds the last id keeps its box:
/// a repeated id would overwrite it.
#[test]
fn a_spent_counter_refuses_each_create_and_overwrites_nothing() {
    use crate::logic::command::ToileError;
    let mut st = ToileState::new();
    let a = rect_at(&mut st, 0.0);
    st.counter = crate::message::IdCounter::new(u32::MAX - 1);
    let last = rect_at(&mut st, 20.0);
    assert!(last.as_str().ends_with("_ffffffff"));
    st.doc.commit();
    let refused = st.create_element_inner(
        ElementKind::Shape(ShapeKind::Rect),
        Point::new(90.0, 90.0),
        Size::new(5.0, 5.0),
        InitContent::None,
        None,
    );
    assert_eq!(refused, Err(ToileError::IdsExhausted));
    assert_eq!(
        st.group_inner(&[a.clone(), last.clone()]),
        Err(ToileError::IdsExhausted)
    );
    let pasted = st.handle_command(ToileCommand::DuplicateElements {
        ids: vec![a],
        delta: kurbo::Vec2::new(5.0, 5.0),
    });
    assert!(
        pasted
            .display
            .iter()
            .any(|e| matches!(e, ToileEvent::Error(ToileError::IdsExhausted)))
    );
    st.doc.commit();
    assert_eq!(
        st.element_count(),
        ambre_core::Count::<ambre_core::Elements>::new(2)
    );
    assert_eq!(
        st.bounds.get(&last).map(|r| (r.x0, r.width())),
        Some((20.0, 10.0))
    );
}

/// A stroke, an arrow, a boolean result and a comment thread each need a
/// fresh id. With the counter spent, each answers the same refusal and
/// writes nothing (`TOILE-270`).
#[test]
fn a_spent_counter_refuses_every_other_create_and_writes_nothing() {
    use crate::logic::command::ToileError;
    use crate::message::{
        Anchor, BoolOp, Cap, CommentAnchor, EndCaps, PathType, Sources, StrokePoint,
    };
    let mut st = ToileState::new();
    st.set_user_id(Id::<User>::mint());
    let a = rect_at(&mut st, 0.0);
    let b = rect_at(&mut st, 5.0);
    st.doc.commit();
    st.counter = crate::message::IdCounter::new(u32::MAX);
    let vv = st.doc.oplog_vv();
    let doc = st.doc.get_deep_value();
    let point =
        |x: f32| StrokePoint::full_pressure(Px::<StoredBoard>::new(x), Px::<StoredBoard>::new(x));
    let commands = [
        (
            "stroke",
            ToileCommand::CommitStroke {
                points: vec![point(0.0), point(4.0)],
                style: ElementStyle::default(),
            },
        ),
        (
            "arrow",
            ToileCommand::CreateConnector {
                from: a.clone(),
                from_anch: Anchor::Right,
                to: b.clone(),
                to_anch: Anchor::Left,
                path_type: PathType::Straight,
                arrows: EndCaps {
                    start: Cap::Plain,
                    end: Cap::Arrow,
                },
            },
        ),
        (
            "boolean",
            ToileCommand::BooleanOp {
                op: BoolOp::Union,
                ids: vec![a, b],
                sources: Sources::Consume,
                correlate: None,
            },
        ),
        (
            "comment",
            ToileCommand::CreateComment {
                anchor: CommentAnchor::Point(Point::new(1.0, 1.0)),
                body: "late".to_owned(),
                ts: Instant::<Authored>::new(1),
            },
        ),
    ];
    for (name, command) in commands {
        let out = st.handle_command(command);
        assert!(
            out.display
                .iter()
                .any(|e| matches!(e, ToileEvent::Error(ToileError::IdsExhausted))),
            "{name}"
        );
        assert_eq!(st.doc.get_deep_value(), doc, "{name}");
    }
    st.doc.commit();
    assert_eq!(st.doc.oplog_vv(), vv, "nothing left pending");
}

/// A group refused for want of an id writes nothing first. Its members
/// stay in the group they sat in, the caches hold, and no detach is left
/// pending to ride along with the next commit.
#[test]
#[cfg(not(target_arch = "wasm32"))] // `debug_caches` is a host helper
fn a_group_refused_at_the_top_leaves_its_members_where_they_sat() {
    use crate::logic::command::ToileError;
    let mut st = ToileState::new();
    let a = rect_at(&mut st, 0.0);
    let b = rect_at(&mut st, 20.0);
    let first = st.group_inner(&[a.clone(), b.clone()]).expect("group");
    st.doc.commit();
    st.counter = crate::message::IdCounter::new(u32::MAX);
    let doc_before = st.doc.get_deep_value();
    let caches_before = st.debug_caches();
    let vv_before = st.doc.oplog_vv();
    assert_eq!(
        st.group_inner(&[a.clone(), b.clone()]),
        Err(ToileError::IdsExhausted)
    );
    assert_eq!(st.doc.get_deep_value(), doc_before);
    assert_eq!(st.debug_caches(), caches_before);
    st.doc.commit();
    assert_eq!(st.doc.oplog_vv(), vv_before);
    assert_eq!(st.parents_of(&a).to_vec(), vec![first.clone()]);
    assert_eq!(st.parents_of(&b).to_vec(), vec![first]);
}

/// A rect of `w` x 10 at `(x, y)`, committed on its own. Each fixture is
/// then its own undo item, and the alignment under test is the last one.
fn rect(st: &mut ToileState, x: f64, y: f64, w: f64) -> Id<Element> {
    let id = st
        .create_element_inner(
            ElementKind::Shape(ShapeKind::Rect),
            Point::new(x, y),
            Size::new(w, 10.0),
            InitContent::None,
            None,
        )
        .expect("create");
    st.doc.commit();
    id
}

/// `TOILE-037`: the whole batch is one undo item, and one Undo puts every
/// element back where it was.
#[test]
fn an_alignment_is_one_undo_item() {
    let mut st = ToileState::new();
    let a = rect(&mut st, 0.0, 0.0, 10.0);
    let b = rect(&mut st, 40.0, 30.0, 10.0);
    let c = rect(&mut st, 90.0, 60.0, 10.0);
    let before: Vec<_> = [&a, &b, &c]
        .map(|id| st.bounds_of(id).expect("bounds"))
        .into();

    st.handle_command(ToileCommand::AlignElements {
        ids: vec![a.clone(), b.clone(), c.clone()],
        op: AlignOp::Left,
    });
    assert!(
        [&a, &b, &c]
            .iter()
            .all(|id| st.bounds_of(id).expect("bounds").x0 == 0.0)
    );

    st.handle_command(ToileCommand::Undo);
    let after: Vec<_> = [&a, &b, &c]
        .map(|id| st.bounds_of(id).expect("bounds"))
        .into();
    assert_eq!(before, after, "one undo unwinds the whole batch");
}

/// `TOILE-204`: an element the selection does not name keeps its place, and
/// so does the axis the operation does not work on.
#[test]
fn an_alignment_moves_only_what_it_names() {
    let mut st = ToileState::new();
    let a = rect(&mut st, 0.0, 0.0, 10.0);
    let b = rect(&mut st, 40.0, 30.0, 10.0);
    let bystander = rect(&mut st, 500.0, 500.0, 10.0);

    st.handle_command(ToileCommand::AlignElements {
        ids: vec![a, b.clone()],
        op: AlignOp::Right,
    });
    assert_eq!(st.bounds_of(&bystander).expect("bounds").x0, 500.0);
    assert_eq!(st.bounds_of(&b).expect("bounds").y0, 30.0);
}

/// `TOILE-234`: a locked element neither moves nor sets the reference edge.
#[test]
fn a_locked_element_takes_no_part() {
    let mut st = ToileState::new();
    let background = rect(&mut st, -500.0, 0.0, 10.0);
    let a = rect(&mut st, 0.0, 0.0, 10.0);
    let b = rect(&mut st, 40.0, 0.0, 10.0);
    st.handle_command(ToileCommand::LockElements {
        ids: vec![background.clone()],
        lock: crate::message::LockState::Locked,
    });

    st.handle_command(ToileCommand::AlignElements {
        ids: vec![background.clone(), a.clone(), b.clone()],
        op: AlignOp::Left,
    });
    assert_eq!(st.bounds_of(&background).expect("bounds").x0, -500.0);
    // The union is the two unlocked boxes, so they meet at 0, not at -500.
    assert_eq!(st.bounds_of(&a).expect("bounds").x0, 0.0);
    assert_eq!(st.bounds_of(&b).expect("bounds").x0, 0.0);
}

/// `TOILE-053`: a group aligns by its own box and carries its subtree, the
/// way a drag does.
#[test]
fn a_group_aligns_as_one_box() {
    let mut st = ToileState::new();
    let a = rect(&mut st, 100.0, 0.0, 10.0);
    let b = rect(&mut st, 130.0, 0.0, 10.0);
    let group = st.group_inner(&[a.clone(), b.clone()]).expect("group");
    st.doc.commit();
    st.rematerialize_layers();
    st.recompute_groups();
    let far = rect(&mut st, 0.0, 40.0, 10.0);

    st.handle_command(ToileCommand::AlignElements {
        ids: vec![group.clone(), far],
        op: AlignOp::Left,
    });
    // The group's left edge lands on the union edge, and both members moved
    // by the same amount.
    assert_eq!(st.bounds_of(&group).expect("bounds").x0, 0.0);
    assert_eq!(st.bounds_of(&a).expect("bounds").x0, 0.0);
    assert_eq!(st.bounds_of(&b).expect("bounds").x0, 30.0);
}

/// An alignment that would write nothing writes nothing: no commit, so no
/// undo item and no delta for the peers.
#[test]
fn an_alignment_that_changes_nothing_mints_no_undo_item() {
    let mut st = ToileState::new();
    let a = rect(&mut st, 0.0, 0.0, 10.0);
    let b = rect(&mut st, 0.0, 40.0, 10.0);
    st.handle_command(ToileCommand::AlignElements {
        ids: vec![a.clone(), b],
        op: AlignOp::Left,
    });
    // The last undo item is still the second create, which it unwinds.
    st.handle_command(ToileCommand::Undo);
    assert_eq!(
        st.element_count(),
        ambre_core::Count::<ambre_core::Elements>::new(1)
    );
    assert!(st.bounds_of(&a).is_some());
}

/// `TOILE-129`: a delete that names one node preserves an entry this build
/// cannot decode, instead of destroying it on an unrelated write.
#[test]
fn a_delete_preserves_an_undecodable_layer_entry() {
    let mut st = ToileState::new();
    let a = rect(&mut st, 0.0, 0.0, 10.0);
    let b = rect(&mut st, 40.0, 0.0, 10.0);
    st.debug_push_layer_raw("X:future_tag");

    st.handle_command(ToileCommand::DeleteElements {
        ids: vec![a.clone()],
    });

    let raw = st.debug_raw_layers();
    let a_entry = NodeId::Element(a).encode();
    let b_entry = NodeId::Element(b).encode();
    assert!(
        raw.iter().any(|s| s == "X:future_tag"),
        "the undecodable entry survives the unrelated delete"
    );
    assert!(
        raw.iter().any(|s| s == &b_entry),
        "the untouched entry survives"
    );
    assert!(
        !raw.iter().any(|s| s == &a_entry),
        "the deleted entry is gone"
    );
}

/// `TOILE-061`: deleting one element of a board of 200 changes the order
/// by one entry. The change a peer receives holds a handful of operations,
/// not one per surviving node, and the survivors keep their order.
#[test]
fn a_delete_rewrites_no_other_layer_entry() {
    let mut st = ToileState::new();
    let ids: Vec<_> = (0..200)
        .map(|i| rect(&mut st, i as f64 * 20.0, 0.0, 10.0))
        .collect();
    let before = st.debug_raw_layers();
    let ops = st.doc.len_ops();

    st.handle_command(ToileCommand::DeleteElements {
        ids: vec![ids[100].clone()],
    });

    let gone = NodeId::Element(ids[100].clone()).encode();
    let expected: Vec<_> = before.into_iter().filter(|s| s != &gone).collect();
    assert_eq!(
        st.debug_raw_layers(),
        expected,
        "the survivors keep their order"
    );
    let spent = st.doc.len_ops() - ops;
    assert!(spent < 10, "one delete costs {spent} operations");
}

/// `TOILE-UI-174`: a restyle of a whole selection overwrites the fill, the
/// border and the opacity. Each member keeps its own corner radius and shadow,
/// and the look of its text.
#[test]
fn a_restyle_preserves_the_fields_no_surface_shows() {
    let mut st = ToileState::new();
    let a = rect(&mut st, 0.0, 0.0, 10.0);
    let b = rect(&mut st, 40.0, 0.0, 10.0);
    // Seed two members with differing hidden fields, whole (the import path).
    let shadow = crate::message::Shadow {
        color: Rgba::from_bits(0x0000_0000),
        dx: Px::<StoredBoard>::new(1.0),
        dy: Px::<StoredBoard>::new(1.0),
        blur: Px::<StoredBoard>::new(2.0),
    };
    let style_a = ElementStyle {
        fill: Some(Rgba::from_bits(0xff00_00ff)),
        corner: Px::<StoredBoard>::new(12.0),
        shadow: Some(shadow),
        font: crate::message::FontSpec {
            weight: ambre_core::Bounded::<ambre_core::FontWeight>::new(600).unwrap(),
            underline: ambre_core::Underline::Underlined,
            ..Default::default()
        },
        text_color: Some(Rgba::from_bits(0x1122_33ff)),
        align: Some(ambre_core::TextAlign::Right),
        place: Some(ambre_core::cell::CellVAlign::Bottom),
        ..ElementStyle::default()
    };
    let style_b = ElementStyle {
        fill: Some(Rgba::from_bits(0x00ff_00ff)),
        corner: Px::<StoredBoard>::ZERO,
        shadow: None,
        font: crate::message::FontSpec {
            weight: ambre_core::Bounded::<ambre_core::FontWeight>::REGULAR,
            ..Default::default()
        },
        ..ElementStyle::default()
    };
    st.restyle_inner(std::slice::from_ref(&a), &style_a);
    st.restyle_inner(std::slice::from_ref(&b), &style_b);
    st.doc.commit();

    // Restyle both with a shared fill change.
    st.handle_command(ToileCommand::RestyleElements {
        ids: vec![a.clone(), b.clone()],
        edits: LookEdit::all_of(&ElementStyle {
            fill: Some(Rgba::from_bits(0x0000_ffff)),
            ..ElementStyle::default()
        }),
    });

    // The hidden fields survive; the shown fill changes on both.
    assert_eq!(st.style_of(&a).corner, Px::<StoredBoard>::new(12.0));
    assert!(st.style_of(&a).shadow.is_some());
    assert_eq!(
        st.style_of(&a),
        ElementStyle {
            fill: Some(Rgba::from_bits(0x0000_ffff)),
            ..style_a
        }
    );
    assert_eq!(st.style_of(&b).corner, Px::<StoredBoard>::ZERO);
    assert!(st.style_of(&b).shadow.is_none());
    assert_eq!(
        st.style_of(&b).font.weight,
        ambre_core::Bounded::<ambre_core::FontWeight>::REGULAR
    );
    assert_eq!(st.style_of(&a).fill, Some(Rgba::from_bits(0x0000_ffff)));
    assert_eq!(st.style_of(&b).fill, Some(Rgba::from_bits(0x0000_ffff)));
}

/// `TOILE-UI-194`: a create echoes its correlate token, so a deferred open
/// can match this reply and no other create's.
#[test]
fn a_create_echoes_its_correlate_token() {
    let token = Token::<ElementCreation>::FIRST.next();
    let mut st = ToileState::new();
    let out = st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Rect),
        at: Point::new(0.0, 0.0),
        size: Size::new(10.0, 10.0),
        content: InitContent::None,
        fill: None,
        correlate: Some(token),
    });
    assert!(out.display.iter().any(|e| matches!(
        e,
        ToileEvent::ElementCreated { correlate: Some(echo), .. } if *echo == token
    )));
}

/// `TOILE-UI-209`: a locked element refuses the text write, so the screen
/// must not echo a body the write will not take.
#[test]
fn a_locked_element_refuses_a_text_write() {
    let mut st = ToileState::new();
    let id = st
        .create_element_inner(
            ElementKind::Sticky,
            Point::new(0.0, 0.0),
            Size::new(120.0, 80.0),
            InitContent::Text("hello".into()),
            None,
        )
        .expect("create");
    st.doc.commit();
    st.handle_command(ToileCommand::LockElements {
        ids: vec![id.clone()],
        lock: crate::message::LockState::Locked,
    });
    st.handle_command(ToileCommand::SetText {
        id: id.clone(),
        base: "hello".into(),
        text: "changed".into(),
    });
    let body = st
        .debug_viewport()
        .nodes
        .into_iter()
        .find_map(|n| match n {
            DisplayNode::Element(e) if e.id == id => match e.geom {
                DisplayGeom::Sticky(t) => Some(t),
                _ => None,
            },
            _ => None,
        })
        .expect("the sticky is on the board");
    assert_eq!(
        body,
        "hello".into(),
        "the refused write leaves the body unchanged"
    );
}
