use ambre_core::crdt::CrdtName as _;
use kurbo::{Point, Size};

use crate::logic::command::{InitContent, ToileCommand, ToileEvent, ToileOutcome};
use crate::logic::document::values::{ElementKind, NodeId, ShapeKind};
use crate::message::{DisplayNode, LockState};
use ambre_core::id::{Element, Id};

use super::super::{Root, ToileState};

pub(super) fn create(st: &mut ToileState, kind: ElementKind) -> Id<Element> {
    let out: ToileOutcome = st.handle_command(ToileCommand::CreateElement {
        kind,
        at: Point::ZERO,
        size: Size::new(10.0, 10.0),
        content: InitContent::None,
        fill: None,
        correlate: None,
    });
    out.display
        .iter()
        .find_map(|e| match e {
            ToileEvent::ElementCreated { id, .. } => Some(id.clone()),
            _ => None,
        })
        .expect("a create names its element")
}

/// `LOCALE-001`, `LOCALE-004`, `LOCALE-005`: a board carries one locale,
/// two peers setting it at once converge, and a save and an open keep it.
#[test]
fn the_board_locale_converges_and_survives_a_reopen() {
    let tag = |t: &str| ambre_client_core::DocumentLocale::parse(t).unwrap();
    let mut alice = ToileState::new();
    let mut bob = ToileState::new();
    assert_eq!(
        alice.document_locale(),
        ambre_client_core::DocumentLocale::NONE
    );
    let from_alice = alice.handle_command(ToileCommand::SetDocumentLocale { locale: tag("fr") });
    let from_bob = bob.handle_command(ToileCommand::SetDocumentLocale { locale: tag("de") });
    alice.apply_remote(from_bob.update.as_ref().expect("a set is one delta"));
    bob.apply_remote(from_alice.update.as_ref().expect("a set is one delta"));
    assert_eq!(alice.document_locale(), bob.document_locale());
    let mut reopened = ToileState::new();
    reopened.import_snapshot(&alice.export_snapshot()).unwrap();
    assert_eq!(reopened.document_locale(), alice.document_locale());
}

/// `TOILE-UI-427`, `TOILE-UI-430`: the background is one register of the
/// board. The scaffold's grey and a clear colour read as the theme's
/// ground. A write is one undo item, and two peers converge on it.
#[test]
fn the_board_ground_is_one_undoable_register_that_converges() {
    use crate::logic::state::names::{BoardKey, board};
    use crate::message::{BoardEdit, BoardGround};
    let ground = |g| ToileCommand::EditBoard(BoardEdit::Ground(g));
    let mint = BoardGround::Tint(ambre_core::Rgba::from_bits(0xE6F4_EAFF));
    let sky = BoardGround::Tint(ambre_core::Rgba::from_bits(0xE8F1_FBFF));
    let mut alice = ToileState::new();
    let mut bob = ToileState::new();
    assert_eq!(
        alice.derive_viewport().ground,
        BoardGround::Theme,
        "the scaffold's grey"
    );
    let _ = board(&alice.doc).insert(BoardKey::BgColor, 0i64);
    assert_eq!(alice.board_ground(), BoardGround::Theme, "a clear colour");
    let _ = board(&alice.doc).insert(BoardKey::BgColor, 1.5);
    assert_eq!(
        alice.board_ground(),
        BoardGround::Theme,
        "a register of another kind"
    );
    assert!(
        alice
            .handle_command(ground(BoardGround::Theme))
            .update
            .is_none()
    );
    let mut from_alice = vec![alice.handle_command(ground(mint))];
    assert_eq!(alice.derive_viewport().ground, mint);
    from_alice.push(alice.handle_command(ToileCommand::Undo));
    assert_eq!(
        alice.board_ground(),
        BoardGround::Theme,
        "one undo takes it back"
    );
    from_alice.push(alice.handle_command(ToileCommand::Redo));
    from_alice.push(alice.handle_command(ground(BoardGround::Theme)));
    assert_eq!(
        alice.board_ground(),
        BoardGround::Theme,
        "back on the theme"
    );
    let from_bob = bob.handle_command(ground(sky));
    alice.apply_remote(from_bob.update.as_ref().expect("a write is one delta"));
    for out in &from_alice {
        bob.apply_remote(out.update.as_ref().expect("a write is one delta"));
    }
    assert_eq!(alice.board_ground(), bob.board_ground());
}

/// `TOILE-011`: the clamp ends on a paint order holding a duplicate entry,
/// as two concurrent rewrites leave one. It once moved by the materialized
/// order's indices, which the duplicate shifts, and looped forever.
#[test]
fn the_frame_clamp_ends_on_a_duplicate_entry() {
    let mut st = ToileState::new();
    let r = create(&mut st, ElementKind::Shape(ShapeKind::Rect));
    let f = create(&mut st, ElementKind::Frame);
    let tag = NodeId::Element(r.clone()).encode();
    let _ = st
        .doc
        .get_movable_list(Root::Layers.as_str())
        .insert(0, tag.as_str());
    st.doc.commit();
    st.rematerialize_layers();

    st.handle_command(ToileCommand::SetFrameChildren {
        frame: f.clone(),
        add: vec![r.clone()],
        remove: vec![],
    });
    let at = |id: &Id<Element>| {
        st.layer_order()
            .iter()
            .position(|n| n == &NodeId::Element(id.clone()))
    };
    assert!(at(&f) < at(&r), "the child paints below its frame");
}

/// Bind `ids` into a group and name it.
fn group(st: &mut ToileState, ids: Vec<Id<Element>>) -> Id<Element> {
    st.handle_command(ToileCommand::GroupElements { ids: ids.clone() });
    let first = ids.first().expect("a group binds members");
    st.enclosing_group(first).expect("the binding made a group")
}

/// `TOILE-276`: a peer writes a group into its own list, and two groups
/// into each other's. The delta reaches the incremental path, so both
/// groups keep a box and the alignment expands them. A move and an
/// alignment of either group end, and the move reaches each leaf once.
#[test]
fn a_group_cycle_a_peer_writes_ends_a_move_and_an_alignment() {
    let mut peer = ToileState::new();
    let rect = ElementKind::Shape(ShapeKind::Rect);
    let leaves: Vec<Id<Element>> = (0..4).map(|_| create(&mut peer, rect)).collect();
    let g1 = group(&mut peer, leaves.iter().take(2).cloned().collect());
    let g2 = group(&mut peer, leaves.iter().skip(2).cloned().collect());
    let mut st = ToileState::new();
    st.apply_remote_snapshot(&peer.export_snapshot());
    let base = peer.doc.oplog_vv();
    for (holder, member) in [(&g1, &g1), (&g1, &g2), (&g2, &g1)] {
        let list = peer.children_list(holder).expect("a group holds a list");
        list.push(member.as_str()).expect("a raw member");
    }
    peer.doc.commit();
    let delta = peer
        .doc
        .export(loro::ExportMode::updates(&base))
        .expect("a delta");
    st.apply_remote(&ambre_core::Payload::<ambre_core::DeltaBytes>::new(delta));
    assert!(
        st.bounds.contains_key(&g1) && st.bounds.contains_key(&g2),
        "both groups keep a box, so the alignment reaches them"
    );

    assert!(st.under_lock(&leaves).is_empty(), "the climb ends");
    let before: Vec<_> = leaves.iter().map(|l| st.bounds.get(l).copied()).collect();
    st.handle_command(ToileCommand::MoveElements {
        ids: vec![g1.clone()],
        delta: kurbo::Vec2::new(5.0, 0.0),
    });
    for (leaf, was) in leaves.iter().zip(before) {
        let moved = was.map(|r| r.x0 + 5.0);
        assert_eq!(st.bounds.get(leaf).map(|r| r.x0), moved, "moved once");
    }
    // The walk to the texts inside ends too, with each leaf once
    // (`TOILE-UI-589`).
    let mut texts = st.grouped_texts(std::slice::from_ref(&g1));
    texts.sort();
    let mut all = leaves.clone();
    all.sort();
    assert_eq!(texts, all);
    st.handle_command(ToileCommand::AlignElements {
        ids: vec![g1, g2],
        op: crate::logic::align::AlignOp::Left,
    });
}

/// `TOILE-306`, audit `P48`: a peer writes twenty thousand groups, each
/// one the only member of the next. A fresh board opens them, and a move
/// of the top group reaches the leaf, on a call stack of 1 MiB. The leaf
/// walk recursed once per level, and each recomputation of the boxes took
/// a pass per level.
#[test]
fn twenty_thousand_nested_groups_open_and_move_on_a_small_stack() {
    let mut peer = ToileState::new();
    let leaf = create(&mut peer, ElementKind::Shape(ShapeKind::Rect));
    let elements = peer.doc.get_map(Root::Elements.as_str());
    let mut inner = leaf.clone();
    for level in 0..20_000 {
        let id = Id::<Element>::from_text(format!("nest-{level:05}"));
        let em = super::Fields::<super::ElementKey>::new(
            elements
                .insert_container(id.as_str(), loro::LoroMap::new())
                .expect("a group map"),
        );
        super::em_seed_group(&em);
        em.insert_container(super::ElementKey::Children, loro::LoroMovableList::new())
            .expect("a member list")
            .push(inner.as_str())
            .expect("the member");
        inner = id;
    }
    peer.doc.commit();
    let (snapshot, top) = (peer.export_snapshot(), inner);
    let moved = std::thread::Builder::new()
        .stack_size(1024 * 1024)
        .spawn(move || {
            let mut st = ToileState::new();
            st.apply_remote_snapshot(&snapshot);
            let before = st.bounds.get(&leaf).copied();
            let top_box = st.bounds.get(&top).copied();
            st.handle_command(ToileCommand::MoveElements {
                ids: vec![top.clone()],
                delta: kurbo::Vec2::new(5.0, 0.0),
            });
            (
                before == top_box,
                st.bounds.get(&leaf).map(|r| r.x0) == before.map(|r| r.x0 + 5.0),
                st.bounds.get(&top).map(|r| r.x0) == before.map(|r| r.x0 + 5.0),
            )
        })
        .expect("a thread")
        .join()
        .expect("no stack overflow");
    assert_eq!(
        moved,
        (true, true, true),
        "(top box, leaf moved, top moved)"
    );
}

/// `TOILE-UI-006`, `TOILE-UI-241`: the members of a locked group read as locked
/// on both peers, so no pick and no select-all takes one. One undo of the lock
/// frees them.
#[test]
fn a_locked_group_locks_its_members_on_every_peer() {
    let mut ada = ToileState::new();
    let rect = ElementKind::Shape(ShapeKind::Rect);
    let members: Vec<Id<Element>> = (0..2).map(|_| create(&mut ada, rect)).collect();
    let free = create(&mut ada, rect);
    let holder = group(&mut ada, members.clone());
    ada.handle_command(ToileCommand::LockElements {
        ids: vec![holder.clone()],
        lock: LockState::Locked,
    });
    let mut bob = ToileState::new();
    bob.apply_remote_snapshot(&ada.export_snapshot());
    let locks = |st: &ToileState| {
        let shown = st.derive_viewport();
        [&members[0], &members[1], &holder, &free].map(|id| {
            shown.nodes.iter().any(
                |n| matches!(n, DisplayNode::Element(e) if e.id == *id && e.locked.is_locked()),
            )
        })
    };
    for st in [&mut ada, &mut bob] {
        assert_eq!(locks(st), [true, true, true, false]);
        let out = st.handle_command(ToileCommand::RequestBoardIds);
        assert!(
            matches!(&out.display[0], ToileEvent::BoardIds(ids) if *ids == [free.clone()]),
            "select-all took a locked member"
        );
    }
    ada.handle_command(ToileCommand::Undo);
    assert_eq!(locks(&ada), [false; 4]);
}
