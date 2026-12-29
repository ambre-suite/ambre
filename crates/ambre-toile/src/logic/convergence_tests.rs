//! Engine lifecycle tests and the 2-peer CRDT convergence property test.
//!
//! The convergence test drives two independent [`ToileState`]s. It relays every
//! local `update` delta to the other peer through `apply_remote`. It then
//! asserts that the two peers reach an identical `LoroDoc`, and identical
//! derived caches (`bounds` / `layers`). The whiteboard has no computed values
//! to compare, only state and derived structures.

use crate::message::{LookEdit, PlaceField, RankStep};
use ambre_core::index::{Len, Pos};
use ambre_core::{Board, Px, Rgba, StoredBoard};
use ambre_core::{Char, Count, Elements, StepDirection};
use kurbo::{Point, Rect, Size, Vec2};
use proptest::prelude::*;

use ambre_core::id::{Connector, Document, Element, Frame, Id, Thread, User};

use crate::logic::align::AlignOp;
use crate::logic::autolayout::{Align, AutoLayout, CrossAlign, Direction, Sizing};
use crate::logic::command::{
    BoolOp, Broadcast, CommentAnchor, DisplayGeom, DisplayNode, End, InitContent, PresencePayload,
    PresentMode, ReactionKind, Slide, StatsRequestKind, TextDelta, ThreadMessage, ToileCommand,
    ToileError, ToileEvent, ZTarget,
};
use crate::logic::document::values::{
    Anchor, ElementKind, ElementStyle, EndCaps, FlowShape, LinkTarget, NodeId, PathType, ShapeKind,
    StrokePoint,
};
use crate::logic::state::{PRESENCE_TTL, ToileState};
use ambre_bus::Authored;
use ambre_core::crdt::CrdtName as _;
use ambre_core::{Instant, PageLoad};

// -----------------------------------------------------------------------------
// Lifecycle unit tests
// -----------------------------------------------------------------------------

/// `TOILE-265`: a reader that opened a board and wrote nothing holds no
/// history of its own. Each change it then receives follows the history it
/// holds, so the engine imports it at the cost of the change.
#[test]
fn a_reader_that_sent_nothing_holds_no_history_of_its_own() {
    let mut author = ToileState::new();
    let id = create_rect(&mut author, Point::new(0.0, 0.0), Size::new(10.0, 10.0));
    let mut reader = ToileState::new();
    reader.apply_remote_snapshot(&author.export_snapshot());
    assert_eq!(
        reader.history(),
        author.history(),
        "the scaffolding is shared"
    );
    let out = author.handle_command(ToileCommand::MoveElements {
        ids: vec![id],
        delta: Vec2::new(5.0, 0.0),
    });
    reader.apply_remote(&out.update.expect("a move writes"));
    assert_eq!(reader.history(), author.history());
}

/// Holds `SYNC-101` for Toile: a remote delta answers display events alone,
/// and the next local delta carries none of the remote peer's operations.
#[test]
fn a_remote_change_is_never_re_broadcast() {
    let mut a = ToileState::new();
    let mut b = ToileState::new();
    // B's own genesis goes out with its first edit, before any import.
    create_rect(&mut b, Point::new(0.0, 0.0), Size::new(10.0, 10.0));
    let from_a = a
        .handle_command(ToileCommand::CreateElement {
            kind: ElementKind::Shape(ShapeKind::Rect),
            at: Point::new(50.0, 0.0),
            size: Size::new(10.0, 10.0),
            content: InitContent::None,
            fill: None,
            correlate: None,
        })
        .update
        .expect("a create writes");
    let events = b.apply_remote(&from_a);
    assert!(events.iter().any(|e| matches!(e, ToileEvent::BoardChanged)));

    let out = b.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Rect),
        at: Point::new(90.0, 0.0),
        size: Size::new(10.0, 10.0),
        content: InitContent::None,
        fill: None,
        correlate: None,
    });
    let from_b = out.update.expect("a create writes");
    let sent = loro::LoroDoc::decode_import_blob_meta(from_a.as_bytes(), false).expect("a delta");
    let meta = loro::LoroDoc::decode_import_blob_meta(from_b.as_bytes(), false).expect("a delta");
    for peer in sent.partial_end_vv.keys() {
        assert_eq!(
            meta.partial_end_vv.get(peer),
            meta.partial_start_vv.get(peer),
            "the delta re-exports none of A's operations"
        );
    }
}

/// `TOILE-092`: a peer's move of one element on a board of 500 refreshes that
/// element alone. The receiving board resolves no element map and walks no
/// index, and the moved element lands where the peer put it.
#[test]
fn a_remote_move_walks_no_board() {
    let mut a = ToileState::new();
    let ids: Vec<Id<Element>> = (0..500)
        .map(|i| {
            create_rect(
                &mut a,
                Point::new(i as f64 * 20.0, 0.0),
                Size::new(10.0, 10.0),
            )
        })
        .collect();
    let mut b = ToileState::new();
    b.apply_remote_snapshot(&a.export_snapshot());
    let walks = b.board_walks();
    let out = a.handle_command(ToileCommand::MoveElements {
        ids: vec![ids[7].clone()],
        delta: Vec2::new(0.0, 300.0),
    });
    b.apply_remote(&out.update.expect("a move writes"));
    assert_eq!(
        b.board_walks(),
        walks,
        "the refresh resolved no element map"
    );
    assert_eq!(b.index_walks(), 0, "the refresh walked no index");
    assert_eq!(b.bounds_of(&ids[7]), a.bounds_of(&ids[7]));
}

/// `TOILE-292`: the undo and the redo of a move on a board of 500 each
/// refresh the moved element alone. Neither resolves the element map nor walks
/// the index, and the element lands back where each step puts it.
#[test]
fn an_undone_move_walks_no_board() {
    let mut st = ToileState::new();
    let ids: Vec<Id<Element>> = (0..500)
        .map(|i| {
            create_rect(
                &mut st,
                Point::new(i as f64 * 20.0, 0.0),
                Size::new(10.0, 10.0),
            )
        })
        .collect();
    let before = st.bounds_of(&ids[7]);
    st.handle_command(ToileCommand::MoveElements {
        ids: vec![ids[7].clone()],
        delta: Vec2::new(0.0, 300.0),
    });
    let after = st.bounds_of(&ids[7]);
    for (command, expected) in [(ToileCommand::Undo, before), (ToileCommand::Redo, after)] {
        let (walks, index) = (st.board_walks(), st.index_walks());
        assert!(
            st.handle_command(command).update.is_some(),
            "the step writes"
        );
        assert_eq!(st.board_walks(), walks, "the step resolved no element map");
        assert_eq!(st.index_walks(), index, "the step walked no index");
        assert_eq!(st.bounds_of(&ids[7]), expected);
    }
}

fn created_id(out: &crate::logic::command::ToileOutcome) -> Id<Element> {
    out.display
        .iter()
        .find_map(|e| match e {
            ToileEvent::ElementCreated { id, .. } => Some(id.clone()),
            _ => None,
        })
        .expect("expected an ElementCreated event")
}

fn create_rect(st: &mut ToileState, at: Point, size: Size) -> Id<Element> {
    let out = st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Rect),
        at,
        size,
        content: InitContent::None,
        fill: None,
        correlate: None,
    });
    assert!(out.update.is_some(), "a create must produce a CRDT delta");
    created_id(&out)
}

#[test]
fn create_registers_bounds_and_layer() {
    let mut st = ToileState::new();
    let id = create_rect(&mut st, Point::new(10.0, 20.0), Size::new(100.0, 50.0));
    assert_eq!(st.element_count(), Count::<Elements>::new(1));
    assert_eq!(st.bounds_of(&id), Some(Rect::new(10.0, 20.0, 110.0, 70.0)));
    assert_eq!(st.layer_order(), &[NodeId::Element(id)]);
}

/// Read an element's plaintext body from the derived viewport (Phase 0 stores it
/// as `DisplayGeom::Sticky` for a sticky, `DisplayGeom::Text` for a text element).
fn body_of(st: &ToileState, id: &Id<Element>) -> Option<String> {
    st.debug_viewport().nodes.iter().find_map(|n| match n {
        DisplayNode::Element(e) if &e.id == id => e.geom.body().map(|body| body.text().to_owned()),
        _ => None,
    })
}

#[test]
fn set_text_overwrites_sticky_body() {
    let mut st = ToileState::new();
    let out = st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Sticky,
        at: Point::new(0.0, 0.0),
        size: Size::new(120.0, 80.0),
        content: InitContent::Text("hello".into()),
        fill: None,
        correlate: None,
    });
    let id = created_id(&out);
    assert_eq!(body_of(&st, &id).as_deref(), Some("hello"));

    let out = st.handle_command(ToileCommand::SetText {
        id: id.clone(),
        base: "hello".into(),
        text: "bonjour monde".into(),
    });
    assert!(
        out.update.is_some(),
        "a text edit must produce a CRDT delta"
    );
    assert_eq!(body_of(&st, &id).as_deref(), Some("bonjour monde"));
}

/// `TOILE-UI-064`: the whole-body write an editor sends at its close is one
/// undo item, however far the body moved. One undo restores the body it
/// opened on.
#[test]
fn a_body_write_is_one_undo_item() {
    let mut st = ToileState::new();
    let id = create_sticky(&mut st, Point::ZERO, "hi");
    set_body(&mut st, &id, "hi", "oh, hi there!");
    st.handle_command(ToileCommand::Undo);
    assert_eq!(body_of(&st, &id).as_deref(), Some("hi"));
}

#[test]
fn set_text_rejects_a_non_text_element() {
    let mut st = ToileState::new();
    // A line has no area, so it carries no label (`TOILE-309`).
    let id = created_id(&st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Line),
        at: Point::ZERO,
        size: Size::new(10.0, 10.0),
        content: InitContent::None,
        fill: None,
        correlate: None,
    }));
    let out = st.handle_command(ToileCommand::SetText {
        id,
        base: String::new().into(),
        text: "nope".into(),
    });
    assert!(
        out.update.is_none(),
        "rejected edit must not mutate the doc"
    );
    assert!(matches!(
        out.display.first(),
        Some(ToileEvent::Error(
            crate::logic::command::ToileError::ContentKindMismatch
        ))
    ));
}

/// Write `text` over the body `st` holds now, as an editor opened on it would.
fn set_body(
    st: &mut ToileState,
    id: &Id<Element>,
    base: &str,
    text: &str,
) -> crate::logic::command::ToileOutcome {
    st.handle_command(ToileCommand::SetText {
        id: id.clone(),
        base: base.into(),
        text: text.into(),
    })
}

/// Two authors write one body at once, each sending the whole body as the
/// editor does, then each receives the other's delta.
fn race_two_bodies(a: &mut ToileState, b: &mut ToileState, id: &Id<Element>, ta: &str, tb: &str) {
    let base = body_of(a, id).expect("a body");
    let da = set_body(a, id, &base, ta)
        .update
        .expect("A's edit broadcasts a delta");
    let db = set_body(b, id, &base, tb)
        .update
        .expect("B's edit broadcasts a delta");
    b.apply_remote(&da);
    a.apply_remote(&db);
}

/// `TOILE-030`: two authors typing in one note both keep their words. Each
/// sends the whole body, and the write merges it character by character, so
/// neither sentence is lost to the other.
#[test]
fn two_authors_typing_in_one_note_both_keep_their_words() {
    for kind in [ElementKind::Sticky, ElementKind::Text] {
        let mut a = ToileState::new();
        let mut b = ToileState::new();
        let id = created_id(&a.handle_command(ToileCommand::CreateElement {
            kind,
            at: Point::ZERO,
            size: Size::new(120.0, 80.0),
            content: InitContent::Text("buy milk".into()),
            fill: None,
            correlate: None,
        }));
        b.apply_remote_snapshot(&a.export_snapshot());

        race_two_bodies(&mut a, &mut b, &id, "buy milk and eggs", "please buy milk");

        let merged = body_of(&a, &id).expect("a body");
        assert_eq!(
            Some(&merged),
            body_of(&b, &id).as_ref(),
            "the bodies diverged"
        );
        assert_eq!(
            merged, "please buy milk and eggs",
            "{kind:?} lost a sentence"
        );
    }
}

/// Every closed shape, each of which carries a label (`TOILE-309`).
const CLOSED_SHAPES: [ShapeKind; 7] = [
    ShapeKind::Rect,
    ShapeKind::Ellipse,
    ShapeKind::Triangle,
    ShapeKind::Flow(FlowShape::Diamond),
    ShapeKind::Flow(FlowShape::Parallelogram),
    ShapeKind::Flow(FlowShape::Cylinder),
    ShapeKind::Flow(FlowShape::Hexagon),
];

/// `TOILE-309`: each closed shape is born with an empty label. Two authors typing its first words at once both keep them, since
/// both type into the text the birth seeded.
#[test]
fn two_authors_typing_a_shape_label_both_keep_their_words() {
    for shape in CLOSED_SHAPES {
        let mut a = ToileState::new();
        let mut b = ToileState::new();
        let id = created_id(&a.handle_command(ToileCommand::CreateElement {
            kind: ElementKind::Shape(shape),
            at: Point::ZERO,
            size: Size::new(220.0, 120.0),
            content: InitContent::None,
            fill: None,
            correlate: None,
        }));
        b.apply_remote_snapshot(&a.export_snapshot());
        assert_eq!(
            body_of(&a, &id).as_deref(),
            Some(""),
            "{shape:?} has a label"
        );

        race_two_bodies(&mut a, &mut b, &id, "Discovery", "First");

        let merged = body_of(&a, &id).expect("a label");
        assert_eq!(
            Some(&merged),
            body_of(&b, &id).as_ref(),
            "the labels diverged"
        );
        assert!(
            merged.contains("Discovery") && merged.contains("First"),
            "{shape:?} lost a word: {merged:?}"
        );
    }
    // A path carries no label: its body overwrite is refused.
    let mut st = ToileState::new();
    let mut path = kurbo::BezPath::new();
    path.move_to((0.0, 0.0));
    path.line_to((5.0, 5.0));
    let id = created_id(&st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Path),
        at: Point::ZERO,
        size: Size::new(10.0, 10.0),
        content: InitContent::Path(path),
        fill: None,
        correlate: None,
    }));
    assert_eq!(body_of(&st, &id), None);
    assert!(set_body(&mut st, &id, "", "nope").update.is_none());
}

/// `TOILE-UI-381`: B opens an editor on "buy milk", and A's edit lands before
/// B closes it. B's close names the body it opened on, so it adds B's words
/// to A's rather than deleting them. A peer that writes no change keeps the
/// stored body whole.
#[test]
fn an_open_editor_keeps_a_peers_edit() {
    let mut a = ToileState::new();
    let mut b = ToileState::new();
    let id = create_sticky(&mut a, Point::ZERO, "buy milk");
    b.apply_remote_snapshot(&a.export_snapshot());

    let opened = body_of(&b, &id).expect("a body");
    let da = set_body(&mut a, &id, "buy milk", "please buy milk")
        .update
        .expect("A's edit broadcasts a delta");
    b.apply_remote(&da);
    let db = set_body(&mut b, &id, &opened, "buy milk and eggs")
        .update
        .expect("B's close broadcasts a delta");
    a.apply_remote(&db);

    assert_eq!(
        body_of(&b, &id).as_deref(),
        Some("please buy milk and eggs")
    );
    assert_eq!(body_of(&a, &id), body_of(&b, &id), "the bodies diverged");

    let unchanged = set_body(&mut b, &id, "buy milk", "buy milk");
    assert!(unchanged.update.is_none(), "an unchanged close wrote");
    assert_eq!(
        body_of(&b, &id).as_deref(),
        Some("please buy milk and eggs")
    );
}

/// `TOILE-UI-382`: the view echoes a close as `merge_text` over the body it
/// opened on, the body its viewport shows, and the typed body. On a note and
/// on a caption, that echo is the very text Logic then writes, so a peer's
/// words never leave the screen.
#[test]
fn a_close_echo_paints_what_the_document_keeps() {
    use crate::logic::text_merge::merge_text;

    let mut a = ToileState::new();
    let mut b = ToileState::new();
    let id = create_sticky(&mut a, Point::ZERO, "buy milk");
    let c = create_connector(&mut a);
    a.handle_command(ToileCommand::SetConnectorLabel {
        id: c.clone(),
        base: String::new(),
        text: "cost".into(),
    });
    b.apply_remote_snapshot(&a.export_snapshot());

    let da = set_body(&mut a, &id, "buy milk", "please buy milk")
        .update
        .expect("A's edit broadcasts a delta");
    b.apply_remote(&da);
    let shown = body_of(&b, &id).expect("a body");
    let echo = merge_text("buy milk", &shown, "buy milk and eggs");
    set_body(&mut b, &id, "buy milk", "buy milk and eggs");
    assert_eq!(echo, "please buy milk and eggs", "the echo lost A's words");
    assert_eq!(
        body_of(&b, &id),
        Some(echo),
        "the echo is not what Logic wrote"
    );

    let da = a
        .handle_command(ToileCommand::SetConnectorLabel {
            id: c.clone(),
            base: "cost".into(),
            text: "unit cost".into(),
        })
        .update
        .expect("A's caption broadcasts a delta");
    b.apply_remote(&da);
    let echo = merge_text("cost", &caption(&b, &c), "cost in EUR");
    b.handle_command(ToileCommand::SetConnectorLabel {
        id: c.clone(),
        base: "cost".into(),
        text: "cost in EUR".into(),
    });
    assert_eq!(echo, "unit cost in EUR", "the echo lost A's caption words");
    assert_eq!(caption(&b, &c), echo, "the echo is not what Logic wrote");
}

/// `TOILE-030`: a pasted note is born with a body two authors share, and a
/// pasted arrow keeps its caption. Both are texts on the board, which the
/// copy carries as their string.
#[test]
fn a_pasted_note_and_arrow_keep_their_text() {
    let mut st = ToileState::new();
    let note = create_sticky(&mut st, Point::ZERO, "draft");
    let other = create_rect(&mut st, Point::new(200.0, 0.0), Size::new(10.0, 10.0));
    let arrow = connect(&mut st, note.clone(), other.clone());
    st.handle_command(ToileCommand::SetConnectorLabel {
        id: arrow,
        base: String::new(),
        text: "next".to_owned(),
    });

    let copy = st.handle_command(ToileCommand::CopyElements {
        ids: vec![note, other],
        ticket: None,
    });
    let paste = st.handle_command(ToileCommand::PasteElements {
        payload: clip_of(&copy),
        at: Point::new(0.0, 400.0),
    });
    let pasted = created_ids(&paste)
        .into_iter()
        .find(|id| body_of(&st, id).is_some_and(|b| !b.is_empty()))
        .expect("the note is pasted");
    assert_eq!(body_of(&st, &pasted).as_deref(), Some("draft"));
    let pasted_arrow = st.connector_ids().pop().expect("the arrow is pasted");
    assert_eq!(
        caption(&st, &pasted_arrow),
        "next",
        "the copy lost its caption"
    );

    let mut peer = ToileState::new();
    peer.apply_remote_snapshot(&st.export_snapshot());
    race_two_bodies(&mut st, &mut peer, &pasted, "draft one", "a draft");
    assert_eq!(body_of(&st, &pasted).as_deref(), Some("a draft one"));
    assert_eq!(body_of(&st, &pasted), body_of(&peer, &pasted));
}

#[test]
fn move_translates_bounds() {
    let mut st = ToileState::new();
    let id = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    st.handle_command(ToileCommand::MoveElements {
        ids: vec![id.clone()],
        delta: Vec2::new(5.0, 7.0),
    });
    assert_eq!(st.bounds_of(&id), Some(Rect::new(5.0, 7.0, 15.0, 17.0)));
}

#[test]
fn locked_element_ignores_move() {
    let mut st = ToileState::new();
    let id = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    st.handle_command(ToileCommand::LockElements {
        ids: vec![id.clone()],
        lock: crate::message::LockState::Locked,
    });
    st.handle_command(ToileCommand::MoveElements {
        ids: vec![id.clone()],
        delta: Vec2::new(100.0, 100.0),
    });
    assert_eq!(st.bounds_of(&id), Some(Rect::new(0.0, 0.0, 10.0, 10.0)));
}

#[test]
fn delete_drops_owned_connectors() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(100.0, 0.0), Size::new(10.0, 10.0));
    st.handle_command(ToileCommand::CreateConnector {
        from: a.clone(),
        from_anch: Anchor::Right,
        to: b.clone(),
        to_anch: Anchor::Left,
        path_type: PathType::Straight,
        arrows: EndCaps {
            start: crate::message::Cap::Plain,
            end: crate::message::Cap::Arrow,
        },
    });
    // One element node + one element node + one connector node.
    assert_eq!(st.layer_order().len(), 3);
    st.handle_command(ToileCommand::DeleteElements {
        ids: vec![a.clone()],
    });
    // The deleted element and the now-orphaned connector are both gone.
    assert_eq!(st.element_count(), Count::<Elements>::new(1));
    assert_eq!(st.layer_order(), &[NodeId::Element(b)]);
}

// -----------------------------------------------------------------------------
// Connector captions (toile-connectors)
// -----------------------------------------------------------------------------

/// Join two fresh rects with a straight arrow and answer its minted id.
fn create_connector(st: &mut ToileState) -> Id<Connector> {
    let a = create_rect(st, Point::ZERO, Size::new(10.0, 10.0));
    let b = create_rect(st, Point::new(100.0, 0.0), Size::new(10.0, 10.0));
    st.handle_command(ToileCommand::CreateConnector {
        from: a,
        from_anch: Anchor::Right,
        to: b,
        to_anch: Anchor::Left,
        path_type: PathType::Straight,
        arrows: EndCaps {
            start: crate::message::Cap::Plain,
            end: crate::message::Cap::Arrow,
        },
    });
    // The newest connector is the last node in the paint order, which is where
    // a create puts it. Taking the first would answer an earlier arrow.
    st.layer_order()
        .iter()
        .rev()
        .find_map(|n| match n {
            NodeId::Connector(c) => Some(c.clone()),
            NodeId::Element(_) => None,
        })
        .expect("a create leaves the connector in the paint order")
}

/// The kind and the ends of the line the board shows for arrow `id`.
fn wire_shown(st: &ToileState, id: &Id<Connector>) -> (PathType, EndCaps) {
    st.debug_viewport()
        .nodes
        .into_iter()
        .find_map(|n| match n {
            DisplayNode::Connector(c) if &c.id == id => Some((c.path_type, c.arrows)),
            _ => None,
        })
        .expect("the board shows the arrow")
}

/// `TOILE-379`: each part of the line of an arrow is a field of its own. Two
/// peers who change two of them at once keep both. An edit that changes
/// nothing writes nothing, and one undo takes an edit back.
#[test]
fn two_peers_change_two_parts_of_one_line() {
    use crate::message::{Cap, WireEdit};
    let mut a = ToileState::new();
    let id = create_connector(&mut a);
    let mut b = ToileState::new();
    b.apply_remote_snapshot(&a.export_snapshot());
    let edit = |st: &mut ToileState, edit| {
        st.handle_command(ToileCommand::EditWires {
            ids: vec![id.clone()],
            edit,
        })
        .update
    };
    let elbow = edit(&mut a, WireEdit::Route(PathType::Elbow)).expect("a write");
    let start = edit(&mut b, WireEdit::Cap(End::From, Cap::Arrow)).expect("a write");
    let end = edit(&mut b, WireEdit::Cap(End::To, Cap::Plain)).expect("a write");
    let _ = a.apply_remote(&start);
    let _ = a.apply_remote(&end);
    let _ = b.apply_remote(&elbow);
    let both = (
        PathType::Elbow,
        EndCaps {
            start: Cap::Arrow,
            end: Cap::Plain,
        },
    );
    assert_eq!(wire_shown(&a, &id), both);
    assert_eq!(wire_shown(&b, &id), both);
    assert!(edit(&mut a, WireEdit::Route(PathType::Elbow)).is_none());
    a.handle_command(ToileCommand::Undo);
    assert_eq!(wire_shown(&a, &id).0, PathType::Straight);
}

/// `TOILE-382`: an edit of a line leaves the ends, the style, the caption and
/// the paint order as they were.
#[test]
fn an_edit_of_a_line_touches_nothing_else() {
    use crate::message::{Cap, WireEdit};
    let mut st = ToileState::new();
    let id = create_connector(&mut st);
    st.handle_command(ToileCommand::SetConnectorLabel {
        id: id.clone(),
        base: String::new(),
        text: "owns".into(),
    });
    let rest = |st: &ToileState| {
        let ends = painted_ends(st);
        (
            ends,
            conn_style(st, &id),
            caption(st, &id),
            st.layer_order().to_vec(),
        )
    };
    let before = rest(&st);
    for edit in [
        WireEdit::Route(PathType::Curved),
        WireEdit::Cap(End::From, Cap::Arrow),
        WireEdit::Cap(End::To, Cap::Plain),
    ] {
        let ids = vec![id.clone()];
        let out = st.handle_command(ToileCommand::EditWires { ids, edit });
        assert!(out.update.is_some(), "{edit:?}");
        assert_eq!(rest(&st), before, "{edit:?}");
    }
}

/// `TOILE-380`: one missing arrow refuses the whole edit.
#[test]
fn an_edit_of_a_missing_arrow_writes_nothing() {
    use crate::message::WireEdit;
    let mut st = ToileState::new();
    let id = create_connector(&mut st);
    let out = st.handle_command(ToileCommand::EditWires {
        ids: vec![id.clone(), Id::<Connector>::from_text("gone".into())],
        edit: WireEdit::Route(PathType::Curved),
    });
    assert!(out.update.is_none());
    assert!(matches!(
        out.display.as_slice(),
        [ToileEvent::Error(ToileError::NoSuchConnector(_))]
    ));
    assert_eq!(wire_shown(&st, &id).0, PathType::Straight);
}

/// Read a connector's caption back out of the derived viewport -- the same
/// string the UI paints.
fn caption(st: &ToileState, id: &Id<Connector>) -> String {
    st.debug_viewport()
        .nodes
        .iter()
        .find_map(|n| match n {
            DisplayNode::Connector(c) if &c.id == id => Some(c.label.clone()),
            _ => None,
        })
        .expect("the connector is in the viewport")
}

/// Read a connector's style back out of the derived viewport.
fn conn_style(st: &ToileState, id: &Id<Connector>) -> ElementStyle {
    st.debug_viewport()
        .nodes
        .iter()
        .find_map(|n| match n {
            DisplayNode::Connector(c) if &c.id == id => Some(c.style.clone()),
            _ => None,
        })
        .expect("the connector is in the viewport")
}

/// `TOILE-046`: an arrow carries its own style, so a user can colour and
/// thicken it without touching any other arrow.
#[test]
fn an_arrow_carries_its_own_style() {
    let mut st = ToileState::new();
    let one = create_connector(&mut st);
    let two = create_connector(&mut st);
    let red = ElementStyle {
        stroke: Some(Rgba::from_bits(0xCC22_22FF)),
        stroke_w: Px::<StoredBoard>::new(6.0),
        ..Default::default()
    };

    let out = st.handle_command(ToileCommand::RestyleConnectors {
        ids: vec![one.clone()],
        edits: LookEdit::all_of(&red),
    });
    assert!(out.update.is_some(), "a restyle broadcasts a delta");
    let got = conn_style(&st, &one);
    assert_eq!(got.stroke, red.stroke);
    assert_eq!(got.stroke_w, red.stroke_w);
    // The second arrow keeps its own style: the register is per connector.
    assert_eq!(conn_style(&st, &two).stroke, None);
}

/// `TOILE-352`: one restyle writes every arrow it names, and one undo takes
/// it back from all of them.
#[test]
fn a_restyle_of_many_arrows_is_one_undo_item() {
    let mut st = ToileState::new();
    let arrows = [create_connector(&mut st), create_connector(&mut st)];
    let stroke = Some(Rgba::from_bits(0xCC22_22FF));
    let red = ElementStyle {
        stroke,
        ..Default::default()
    };
    st.handle_command(ToileCommand::RestyleConnectors {
        ids: arrows.to_vec(),
        edits: LookEdit::all_of(&red),
    });
    assert!(arrows.iter().all(|c| conn_style(&st, c).stroke == stroke));
    st.handle_command(ToileCommand::Undo);
    assert!(arrows.iter().all(|c| conn_style(&st, c).stroke.is_none()));
}

/// `TOILE-351`: elements and arrows deleted together go and come back as one.
/// A locked element stays, and the arrow between two others goes by its own id.
#[test]
fn elements_and_arrows_delete_as_one_undo_item() {
    let mut st = ToileState::new();
    let named = create_connector(&mut st);
    let kept = create_connector(&mut st);
    let lone = create_rect(&mut st, Point::new(0.0, 300.0), Size::new(10.0, 10.0));
    let locked = create_rect(&mut st, Point::new(0.0, 400.0), Size::new(10.0, 10.0));
    st.handle_command(ToileCommand::LockElements {
        ids: vec![locked.clone()],
        lock: crate::message::LockState::Locked,
    });
    let before = (live_ids(&st), st.layer_order().to_vec());
    let nodes = vec![
        NodeId::Element(lone.clone()),
        NodeId::Element(locked.clone()),
        NodeId::Connector(named.clone()),
    ];
    st.handle_command(ToileCommand::DeleteNodes { nodes });
    assert_eq!(st.connector_ids(), std::slice::from_ref(&kept));
    let live = live_ids(&st);
    assert!(!live.contains(&lone) && live.contains(&locked));
    assert_eq!(live.len(), before.0.len() - 1, "the ends of the arrow stay");
    assert_eq!(st.layer_order().len(), before.1.len() - 2);
    st.handle_command(ToileCommand::Undo);
    assert_eq!((live_ids(&st), st.layer_order().to_vec()), before);

    // An id the board lost refuses the whole delete.
    let out = st.handle_command(ToileCommand::DeleteNodes {
        nodes: vec![
            NodeId::Element(lone),
            NodeId::Connector(Id::<Connector>::from_text("nope".into())),
        ],
    });
    assert!(out.update.is_none());
    assert_eq!((live_ids(&st), st.layer_order().to_vec()), before);
}

/// `TOILE-UI-452`, the stored half: an arrow is born with no colour of its
/// own. Each screen paints it in the ink of the ground it shows. Its width
/// is the default one.
#[test]
fn a_new_arrow_carries_no_colour_of_its_own() {
    let mut st = ToileState::new();
    let arrow = create_connector(&mut st);
    let style = conn_style(&st, &arrow);
    assert_eq!(style.stroke, None, "the ink follows the ground");
    assert_eq!(style.stroke_w, ElementStyle::default().stroke_w);
}

/// `TOILE-283`: the board refuses a restyle whole when it does not hold the arrow.
#[test]
fn restyling_a_missing_arrow_is_refused() {
    let mut st = ToileState::new();
    let out = st.handle_command(ToileCommand::RestyleConnectors {
        ids: vec![Id::<Connector>::from_text("nope".into())],
        edits: LookEdit::all_of(&ElementStyle::default()),
    });
    assert!(out.update.is_none(), "a refused restyle writes nothing");
    assert!(
        out.display
            .iter()
            .any(|e| matches!(e, ToileEvent::Error(ToileError::NoSuchConnector(_)))),
    );
}

/// `TOILE-284`: a caption written on an arrow comes back on the arrow's display node.
#[test]
fn a_caption_reaches_the_viewport() {
    let mut st = ToileState::new();
    let c = create_connector(&mut st);
    assert_eq!(caption(&st, &c), "", "an arrow is born without a caption");
    let out = st.handle_command(ToileCommand::SetConnectorLabel {
        id: c.clone(),
        base: String::new(),
        text: "owns".into(),
    });
    assert!(out.update.is_some(), "a caption broadcasts a delta");
    assert_eq!(caption(&st, &c), "owns");
}

/// The board refuses a caption on an arrow nobody holds, and writes nothing.
#[test]
fn captioning_a_missing_arrow_is_refused() {
    let mut st = ToileState::new();
    let out = st.handle_command(ToileCommand::SetConnectorLabel {
        id: Id::<Connector>::from_text("nope".into()),
        base: String::new(),
        text: "hi".into(),
    });
    assert!(out.update.is_none(), "a refused caption writes nothing");
    assert!(
        out.display
            .iter()
            .any(|e| matches!(e, ToileEvent::Error(ToileError::NoSuchConnector(_)))),
    );
}

/// `TOILE-047`: two peers captioning one arrow converge character by character.
/// The whole caption travels on the wire, but the handler diffs it into the
/// `label` char-CRDT, so the handler drops neither side's typing whole.
#[test]
fn concurrent_captions_converge() {
    let mut a = ToileState::new();
    let mut b = ToileState::new();
    let c = create_connector(&mut a);
    // B takes the board, and with it the caption container seeded at birth.
    b.apply_remote_snapshot(&a.export_snapshot());

    // Both start from "cost" and edit a different end of it, unaware of each
    // other: A prepends, B appends.
    a.handle_command(ToileCommand::SetConnectorLabel {
        id: c.clone(),
        base: String::new(),
        text: "cost".into(),
    });
    b.apply_remote_snapshot(&a.export_snapshot());

    let da = a
        .handle_command(ToileCommand::SetConnectorLabel {
            id: c.clone(),
            base: "cost".into(),
            text: "unit cost".into(),
        })
        .update
        .expect("A's caption broadcasts a delta");
    let db = b
        .handle_command(ToileCommand::SetConnectorLabel {
            id: c.clone(),
            base: "cost".into(),
            text: "cost in EUR".into(),
        })
        .update
        .expect("B's caption broadcasts a delta");

    b.apply_remote(&da);
    a.apply_remote(&db);

    let merged = caption(&a, &c);
    assert_eq!(merged, caption(&b, &c), "concurrent captions diverged");
    assert!(
        merged.contains("unit") && merged.contains("EUR"),
        "both edits must survive a merge, got {merged:?}"
    );
}

/// `TOILE-263`: a peer's caption edit that lands while this viewer's caption
/// editor is open survives the close. The close names the caption the editor
/// opened on, so only this viewer's own change is written over the peer's.
#[test]
fn an_open_caption_editor_keeps_a_peers_edit() {
    let mut a = ToileState::new();
    let mut b = ToileState::new();
    let c = create_connector(&mut a);
    a.handle_command(ToileCommand::SetConnectorLabel {
        id: c.clone(),
        base: String::new(),
        text: "cost".into(),
    });
    b.apply_remote_snapshot(&a.export_snapshot());

    // B opens its editor on "cost". A's edit lands on B while it is open.
    let da = a
        .handle_command(ToileCommand::SetConnectorLabel {
            id: c.clone(),
            base: "cost".into(),
            text: "unit cost".into(),
        })
        .update
        .expect("A's caption broadcasts a delta");
    b.apply_remote(&da);

    // B closes with its own typing, still based on "cost".
    let db = b
        .handle_command(ToileCommand::SetConnectorLabel {
            id: c.clone(),
            base: "cost".into(),
            text: "cost in EUR".into(),
        })
        .update
        .expect("B's caption broadcasts a delta");
    a.apply_remote(&db);

    assert_eq!(
        caption(&b, &c),
        "unit cost in EUR",
        "B's close lost A's edit"
    );
    assert_eq!(caption(&a, &c), caption(&b, &c), "the captions diverged");
}

#[test]
fn reorder_to_back_moves_node() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(20.0, 0.0), Size::new(10.0, 10.0));
    // b starts on top; send it to the back.
    st.handle_command(ToileCommand::ReorderAll {
        nodes: vec![NodeId::Element(b.clone())],
        to: ZTarget::Back,
    });
    assert_eq!(st.layer_order(), &[NodeId::Element(b), NodeId::Element(a)]);
}

#[test]
fn commit_stroke_creates_drawing() {
    let mut st = ToileState::new();
    let out = st.handle_command(ToileCommand::CommitStroke {
        points: vec![
            StrokePoint::full_pressure(Px::<StoredBoard>::new(0.0), Px::<StoredBoard>::new(0.0)),
            StrokePoint::full_pressure(Px::<StoredBoard>::new(10.0), Px::<StoredBoard>::new(5.0)),
        ],
        style: ElementStyle::default(),
    });
    let id = created_id(&out);
    assert!(st.bounds_of(&id).is_some());
    assert_eq!(st.element_count(), Count::<Elements>::new(1));
}

#[test]
fn selection_stats_spans_offscreen_elements() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(1000.0, 1000.0), Size::new(10.0, 10.0));
    let out = st.handle_command(ToileCommand::RequestSelectionStats {
        ids: vec![a, b],
        kind: StatsRequestKind::Band,
    });
    match &out.display[0] {
        ToileEvent::SelectionStats(s) => {
            assert_eq!(s.count.get(), 2);
            assert_eq!(s.bounds, Some(Rect::new(0.0, 0.0, 1010.0, 1010.0)));
        }
        other => panic!("expected SelectionStats, got {other:?}"),
    }
}

#[test]
fn selection_stats_empty_ids_span_whole_board() {
    // Empty ids = whole-board extent, for View -> Fit (`toile-viewport`):
    // the union of every element's bounds, regardless of the (UI-only) selection.
    let mut st = ToileState::new();
    let _a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let _b = create_rect(&mut st, Point::new(500.0, 300.0), Size::new(40.0, 20.0));
    let out = st.handle_command(ToileCommand::RequestSelectionStats {
        ids: vec![],
        kind: StatsRequestKind::Fit,
    });
    match &out.display[0] {
        ToileEvent::SelectionStats(s) => {
            assert_eq!(s.count.get(), 2);
            assert_eq!(s.bounds, Some(Rect::new(0.0, 0.0, 540.0, 320.0)));
        }
        other => panic!("expected SelectionStats, got {other:?}"),
    }
}

/// `TOILE-117`: a count of zero comes back with no rectangle, here for an empty
/// list on an empty board.
#[test]
fn selection_stats_empty_ids_on_empty_board_is_none() {
    let mut st = ToileState::new();
    let out = st.handle_command(ToileCommand::RequestSelectionStats {
        ids: vec![],
        kind: StatsRequestKind::Fit,
    });
    match &out.display[0] {
        ToileEvent::SelectionStats(s) => {
            assert_eq!(s.count.get(), 0);
            assert_eq!(s.bounds, None);
        }
        other => panic!("expected SelectionStats, got {other:?}"),
    }
}

/// The count of one stats request, as `(count, bounds)`.
fn stats_of(st: &mut ToileState, ids: Vec<Id<Element>>) -> (u32, Option<Rect>) {
    let out = st.handle_command(ToileCommand::RequestSelectionStats {
        ids,
        kind: StatsRequestKind::Band,
    });
    match &out.display[..] {
        [ToileEvent::SelectionStats(s)] => (s.count.get(), s.bounds),
        other => panic!("expected one SelectionStats, got {other:?}"),
    }
}

/// `TOILE-117`: a selection whose every id the board has dropped counts
/// zero down the per-id branch, and a zero count carries no rectangle.
#[test]
fn a_selection_the_board_dropped_counts_zero_with_no_rect() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(50.0, 0.0), Size::new(10.0, 10.0));
    let keep = create_rect(&mut st, Point::new(500.0, 0.0), Size::new(10.0, 10.0));
    st.handle_command(ToileCommand::DeleteElements {
        ids: vec![a.clone(), b.clone()],
    });
    assert_eq!(stats_of(&mut st, vec![a, b]), (0, None));
    // The board is not empty, so the count did not read it whole.
    assert_eq!(stats_of(&mut st, vec![keep]).0, 1);
}

/// `TOILE-118`: an id the board no longer holds does not stop the walk.
/// The count counts the live ids around it and spans them alone.
#[test]
fn a_stale_id_does_not_stop_the_count() {
    let mut st = ToileState::new();
    let gone = create_rect(&mut st, Point::new(-900.0, -900.0), Size::new(10.0, 10.0));
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(100.0, 40.0), Size::new(20.0, 20.0));
    st.handle_command(ToileCommand::DeleteElements {
        ids: vec![gone.clone()],
    });
    let never = Id::<Element>::from_text("never-was".into());
    let ids = vec![gone.clone(), a, never, b, gone];
    assert_eq!(
        stats_of(&mut st, ids),
        (2, Some(Rect::new(0.0, 0.0, 120.0, 60.0)))
    );
}

/// `TOILE-UI-043`, the Logic side: the painted sequence is the board's one
/// order, elements and connectors interleaved, and a frame's children follow
/// their frame.
#[test]
fn the_painted_sequence_is_the_board_order() {
    let mut st = ToileState::new();
    let c = create_connector(&mut st);
    let a = create_rect(&mut st, Point::new(10.0, 10.0), Size::new(10.0, 10.0));
    let f = create_frame(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    let b = create_rect(&mut st, Point::new(300.0, 10.0), Size::new(10.0, 10.0));
    st.handle_command(ToileCommand::SetFrameChildren {
        frame: f.clone(),
        add: vec![a.clone()],
        remove: vec![],
    });
    let painted: Vec<NodeId> = st
        .debug_viewport()
        .nodes
        .iter()
        .map(|n| match n {
            DisplayNode::Element(e) => NodeId::Element(e.id.clone()),
            DisplayNode::Connector(k) => NodeId::Connector(k.id.clone()),
        })
        .collect();
    assert_eq!(painted, st.layer_order(), "the walk is the order");
    let at = |n: NodeId| painted.iter().position(|p| *p == n).expect("painted");
    let (conn, frame) = (at(NodeId::Connector(c)), at(NodeId::Element(f)));
    assert!(
        conn > 0 && conn < painted.len() - 1,
        "the arrow is interleaved"
    );
    assert_eq!(
        at(NodeId::Element(a)),
        frame + 1,
        "the child follows its frame"
    );
    assert!(at(NodeId::Element(b)) > frame);
}

/// The reply names the request it answers. The Logic thread echoes the kind
/// token back, so a surface spends only its own answer (`TOILE-UI-108`).
#[test]
fn selection_stats_echoes_the_request_kind() {
    let mut st = ToileState::new();
    create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    for kind in [
        StatsRequestKind::Band,
        StatsRequestKind::Fit,
        StatsRequestKind::FindFocus,
        StatsRequestKind::Recentre,
        StatsRequestKind::BoardCount,
    ] {
        let out = st.handle_command(ToileCommand::RequestSelectionStats { ids: vec![], kind });
        match &out.display[0] {
            ToileEvent::SelectionStats(s) => assert_eq!(s.kind, kind),
            other => panic!("expected SelectionStats, got {other:?}"),
        }
    }
}

/// `TOILE-UI-107`: the band's ask for the board count, an empty id list,
/// counts every element of the board, off-screen included.
#[test]
fn the_board_count_counts_every_element_of_the_board() {
    let mut st = ToileState::new();
    create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    create_rect(&mut st, Point::new(5000.0, -5000.0), Size::new(10.0, 10.0));
    create_rect(&mut st, Point::new(20.0, 20.0), Size::new(10.0, 10.0));
    let out = st.handle_command(ToileCommand::RequestSelectionStats {
        ids: vec![],
        kind: StatsRequestKind::BoardCount,
    });
    match &out.display[0] {
        ToileEvent::SelectionStats(s) => {
            assert_eq!(s.count.get(), 3);
            assert_eq!(s.kind, StatsRequestKind::BoardCount);
        }
        other => panic!("expected SelectionStats, got {other:?}"),
    }
}

/// `RequestSelectionData` answers for the whole selection, off-screen included
/// (`TOILE-UI-070`, `TOILE-UI-134`).
#[test]
fn selection_data_includes_offscreen_elements() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(1000.0, 1000.0), Size::new(10.0, 10.0));
    let out = st.handle_command(ToileCommand::RequestSelectionData {
        ids: vec![a.clone(), b.clone()],
    });
    match &out.display[0] {
        ToileEvent::SelectionData { elements, .. } => {
            let ids: Vec<_> = elements.iter().map(|e| e.id.clone()).collect();
            assert!(
                ids.contains(&a) && ids.contains(&b),
                "off-screen b included"
            );
        }
        other => panic!("expected SelectionData, got {other:?}"),
    }
}

/// `TOILE-UI-385`: the selection's data names the requested ids the board no
/// longer holds, a peer's deletion included, so the view can drop them.
#[test]
fn selection_data_names_the_ids_a_peer_deleted() {
    let mut a = ToileState::new();
    let mut b = ToileState::new();
    let kept = create_rect(&mut a, Point::ZERO, Size::new(10.0, 10.0));
    let gone = create_rect(&mut a, Point::new(20.0, 0.0), Size::new(10.0, 10.0));
    b.apply_remote_snapshot(&a.export_snapshot());
    let delta = a
        .handle_command(ToileCommand::DeleteElements {
            ids: vec![gone.clone()],
        })
        .update
        .expect("the delete broadcasts a delta");
    b.apply_remote(&delta);

    let out = b.handle_command(ToileCommand::RequestSelectionData {
        ids: vec![kept.clone(), gone.clone()],
    });
    match out.display.as_slice() {
        [
            ToileEvent::SelectionData {
                elements, missing, ..
            },
        ] => {
            assert_eq!(missing, &vec![gone]);
            assert_eq!(elements.len(), 1);
            assert_eq!(elements.first().map(|e| &e.id), Some(&kept));
        }
        other => panic!("expected SelectionData, got {other:?}"),
    }
}

/// `RequestBoardIds` returns every element id, off-screen included, which is the
/// whole board select-all must cover (`TOILE-UI-033`).
#[test]
fn board_ids_returns_every_element() {
    let mut st = ToileState::new();
    create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    create_rect(&mut st, Point::new(1000.0, 1000.0), Size::new(10.0, 10.0));
    let out = st.handle_command(ToileCommand::RequestBoardIds);
    match &out.display[0] {
        ToileEvent::BoardIds(ids) => assert_eq!(ids.len(), 2),
        other => panic!("expected BoardIds, got {other:?}"),
    }
}

/// `TOILE-UI-033`: select-all covers an element the `layers` order omits. The
/// board holds it and the paint walk draws it, so a select-all
/// reading the order alone would be short of exactly that element.
#[test]
fn board_ids_covers_an_element_the_order_omits() {
    let mut st = ToileState::new();
    let listed = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let omitted = create_rect(&mut st, Point::new(40.0, 0.0), Size::new(10.0, 10.0));
    st.debug_remove_layer_entry(&NodeId::Element(omitted.clone()));

    let out = st.handle_command(ToileCommand::RequestBoardIds);
    match &out.display[0] {
        ToileEvent::BoardIds(ids) => {
            let mut want = vec![listed, omitted];
            want.sort();
            assert_eq!(ids, &want, "select-all takes the board, not the order");
        }
        other => panic!("expected BoardIds, got {other:?}"),
    }
}

/// `TOILE-UI-241`: select-all obeys the exclusions a pick obeys -- a locked
/// element and a group node never join the board's id list.
#[test]
fn board_ids_excludes_locked_and_group_nodes() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(40.0, 0.0), Size::new(10.0, 10.0));
    let c = create_rect(&mut st, Point::new(80.0, 0.0), Size::new(10.0, 10.0));
    st.handle_command(ToileCommand::LockElements {
        ids: vec![a.clone()],
        lock: crate::message::LockState::Locked,
    });
    st.handle_command(ToileCommand::GroupElements {
        ids: vec![b.clone(), c.clone()],
    });

    let out = st.handle_command(ToileCommand::RequestBoardIds);
    match &out.display[0] {
        ToileEvent::BoardIds(ids) => {
            // The locked rect and the group node are gone; the members stay.
            assert!(!ids.contains(&a));
            assert!(ids.contains(&b));
            assert!(ids.contains(&c));
            assert_eq!(ids.len(), 2, "locked + group nodes are excluded");
        }
        other => panic!("expected BoardIds, got {other:?}"),
    }
}

#[test]
fn group_and_drawing_are_not_creatable() {
    let mut st = ToileState::new();
    for kind in [ElementKind::Group, ElementKind::Drawing] {
        let out = st.handle_command(ToileCommand::CreateElement {
            kind,
            at: Point::ZERO,
            size: Size::new(10.0, 10.0),
            content: InitContent::None,
            fill: None,
            correlate: None,
        });
        assert!(matches!(
            out.display.first(),
            Some(ToileEvent::Error(
                crate::logic::command::ToileError::NotCreatable { .. }
            ))
        ));
        assert_eq!(st.element_count(), Count::<Elements>::ZERO);
    }
}

// -----------------------------------------------------------------------------
// Find (board text search,)
// -----------------------------------------------------------------------------

fn create_sticky(st: &mut ToileState, at: Point, body: &str) -> Id<Element> {
    let out = st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Sticky,
        at,
        size: Size::new(80.0, 80.0),
        content: InitContent::Text(body.into()),
        fill: None,
        correlate: None,
    });
    created_id(&out)
}

fn find(
    st: &mut ToileState,
    query: &str,
    options: crate::logic::command::FindOptions,
    from: Option<Id<Element>>,
) -> crate::logic::command::FindResults {
    find_dir(st, query, options, from, StepDirection::Forward)
}

fn find_dir(
    st: &mut ToileState,
    query: &str,
    options: crate::logic::command::FindOptions,
    from: Option<Id<Element>>,
    direction: StepDirection,
) -> crate::logic::command::FindResults {
    let out = st.handle_command(ToileCommand::Find {
        query: ambre_bus::app::find::FindText::new(query.to_owned())
            .map(|text| ambre_bus::app::find::FindQuery::new(text, options)),
        from,
        direction,
    });
    assert!(out.update.is_none(), "Find must not mutate the CRDT");
    out.display
        .into_iter()
        .find_map(|e| match e {
            ToileEvent::FindResults(r) => Some(r),
            _ => None,
        })
        .expect("expected a FindResults event")
}

#[test]
fn find_matches_in_z_order_and_is_case_insensitive_by_default() {
    let mut st = ToileState::new();
    let a = create_sticky(&mut st, Point::ZERO, "Hello world");
    let _b = create_sticky(&mut st, Point::new(200.0, 0.0), "nothing here");
    let c = create_sticky(&mut st, Point::new(400.0, 0.0), "another HELLO");

    let opts = crate::logic::command::FindOptions::default();
    let r = find(&mut st, "hello", opts, None);
    // Both stickies match (case folded); hits follow the `layers` paint order.
    assert_eq!(r.hits, vec![a.clone(), c.clone()]);
    // A fresh search focuses the first hit.
    assert_eq!(r.focus, Some(a));
}

/// `TOILE-247` and `TOILE-082`: a frame the user named is held under that name
/// and found by it. That is the field the search walk has always read and
/// nothing wrote.
#[test]
fn a_named_frame_is_found_by_its_title() {
    let mut st = ToileState::new();
    let frame = create_frame(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    let opts = crate::logic::command::FindOptions::default();
    assert!(
        find(&mut st, "agenda", opts, None).hits.is_empty(),
        "an unnamed frame matches nothing"
    );

    let out = st.handle_command(ToileCommand::RenameFrame {
        frame: frame.clone(),
        name: "  Agenda  ".into(),
    });
    assert!(out.update.is_some(), "a name broadcasts a delta");
    assert_eq!(
        st.frame_name(&frame).unwrap_or_default(),
        "Agenda",
        "the name is trimmed"
    );
    assert_eq!(find(&mut st, "agenda", opts, None).hits, vec![frame]);
}

/// `TOILE-248`, `TOILE-249`, `TOILE-250` and `TOILE-251`: what a naming does
/// besides naming. One undo item, a bounded title, silence on a no-op, and a
/// refusal for anything that is not a frame.
#[test]
fn naming_a_frame_is_bounded_undoable_and_refused_off_a_frame() {
    let mut st = ToileState::new();
    let frame = create_frame(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    st.handle_command(ToileCommand::RenameFrame {
        frame: frame.clone(),
        name: "Agenda".into(),
    });

    // One undo item: the name goes, the frame stays.
    st.handle_command(ToileCommand::Undo);
    assert_eq!(st.frame_name(&frame).unwrap_or_default(), "");
    assert_eq!(st.element_count(), Count::<Elements>::new(1));
    st.handle_command(ToileCommand::Redo);
    assert_eq!(st.frame_name(&frame).unwrap_or_default(), "Agenda");

    // The same name again writes nothing at all.
    let out = st.handle_command(ToileCommand::RenameFrame {
        frame: frame.clone(),
        name: "Agenda".into(),
    });
    assert!(out.update.is_none() && out.display.is_empty());

    // A title no document should carry is cut to the bound.
    let long = "x".repeat(crate::message::FRAME_NAME_MAX.to_usize() + 50);
    st.handle_command(ToileCommand::RenameFrame {
        frame: frame.clone(),
        name: long,
    });
    assert_eq!(
        st.frame_name(&frame).unwrap_or_default().chars().count(),
        crate::message::FRAME_NAME_MAX.to_usize()
    );

    // Anything that is not a frame is refused, and keeps its own body.
    let sticky = create_sticky(&mut st, Point::new(400.0, 0.0), "note");
    let out = st.handle_command(ToileCommand::RenameFrame {
        frame: sticky.clone(),
        name: "Agenda".into(),
    });
    assert!(out.update.is_none(), "the refusal wrote to the document");
    assert!(
        out.display
            .iter()
            .any(|e| matches!(e, ToileEvent::Error(ToileError::ContentKindMismatch))),
        "the refusal said nothing: {:?}",
        out.display
    );
    assert_eq!(st.frame_name(&sticky), None, "a sticky carries no title");
}

/// `TOILE-252`: two users naming one frame at once converge on one writer's
/// whole name. A character-wise text would interleave them into a third title
/// nobody typed.
#[test]
fn concurrent_names_converge_on_one_whole_name() {
    let mut a = ToileState::new();
    let frame = create_frame(&mut a, Point::ZERO, Size::new(200.0, 200.0));
    let mut b = ToileState::new();
    b.apply_remote_snapshot(&a.export_snapshot());

    let da = a
        .handle_command(ToileCommand::RenameFrame {
            frame: frame.clone(),
            name: "Agenda".into(),
        })
        .update
        .expect("a delta");
    let db = b
        .handle_command(ToileCommand::RenameFrame {
            frame: frame.clone(),
            name: "Roadmap".into(),
        })
        .update
        .expect("a delta");
    b.apply_remote(&da);
    a.apply_remote(&db);

    let merged = a.frame_name(&frame).unwrap_or_default();
    assert_eq!(
        merged,
        b.frame_name(&frame).unwrap_or_default(),
        "the two names diverged"
    );
    assert!(
        merged == "Agenda" || merged == "Roadmap",
        "a blend of the two: {merged:?}"
    );
}

#[test]
fn find_focus_wraps_after_from() {
    let mut st = ToileState::new();
    let a = create_sticky(&mut st, Point::ZERO, "match");
    let b = create_sticky(&mut st, Point::new(200.0, 0.0), "match");

    let opts = crate::logic::command::FindOptions::default();
    // Resuming from the first hit focuses the second.
    let r = find(&mut st, "match", opts, Some(a.clone()));
    assert_eq!(r.focus, Some(b.clone()));
    // Resuming from the last hit wraps to the first.
    let r = find(&mut st, "match", opts, Some(b.clone()));
    assert_eq!(r.focus, Some(a.clone()));
}

/// `FIND-015`: an edit took the resume point out of the hits, so it is no
/// longer usable. The step elects the first hit, not the one after it.
#[test]
fn a_resume_point_edited_away_restarts_at_the_first_hit() {
    let mut st = ToileState::new();
    let a = create_sticky(&mut st, Point::ZERO, "match");
    let b = create_sticky(&mut st, Point::new(200.0, 0.0), "match");
    let c = create_sticky(&mut st, Point::new(400.0, 0.0), "match");
    let opts = crate::logic::command::FindOptions::default();
    assert_eq!(
        find(&mut st, "match", opts, Some(b.clone())).focus,
        Some(c.clone())
    );

    set_body(&mut st, &b, "match", "gone");
    for direction in [StepDirection::Forward, StepDirection::Backward] {
        let r = find_dir(&mut st, "match", opts, Some(b.clone()), direction);
        assert_eq!(r.hits, vec![a.clone(), c.clone()]);
        assert_eq!(r.focus, Some(a.clone()), "direction: {direction:?}");
    }
}

/// `FIND-002`: the walk covers the whole board, not the camera. A hit far
/// outside the visible set is found and elected.
#[test]
fn a_search_finds_a_hit_far_outside_the_camera() {
    let mut st = ToileState::new();
    let near = create_sticky(&mut st, Point::ZERO, "needle");
    let far = create_sticky(&mut st, Point::new(1.0e6, 1.0e6), "needle");
    st.handle_command(ToileCommand::SetViewport(crate::logic::index::Viewport {
        center: Point::ZERO,
        zoom: ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(1.0),
        size: Size::new(800.0, 600.0),
    }));
    let visible: Vec<Id<Element>> = st
        .debug_viewport()
        .nodes
        .into_iter()
        .filter_map(|node| match node {
            DisplayNode::Element(e) => Some(e.id),
            DisplayNode::Connector(_) => None,
        })
        .collect();
    assert_eq!(visible, vec![near.clone()], "the far note is off camera");

    let opts = crate::logic::command::FindOptions::default();
    let r = find(&mut st, "needle", opts, Some(near.clone()));
    assert_eq!(r.hits, vec![near, far.clone()]);
    assert_eq!(r.focus, Some(far));
}

#[test]
fn find_backward_steps_to_previous_hit_wrapping() {
    let mut st = ToileState::new();
    let a = create_sticky(&mut st, Point::ZERO, "match");
    let b = create_sticky(&mut st, Point::new(200.0, 0.0), "match");

    let opts = crate::logic::command::FindOptions::default();
    // Backward from the second hit focuses the first.
    let r = find_dir(
        &mut st,
        "match",
        opts,
        Some(b.clone()),
        StepDirection::Backward,
    );
    assert_eq!(r.focus, Some(a.clone()));
    // Backward from the first hit wraps to the last.
    let r = find_dir(&mut st, "match", opts, Some(a), StepDirection::Backward);
    assert_eq!(r.focus, Some(b));
}

#[test]
fn find_honors_match_case_and_whole_word() {
    let mut st = ToileState::new();
    let exact = create_sticky(&mut st, Point::ZERO, "Cat");
    let _lower = create_sticky(&mut st, Point::new(200.0, 0.0), "cat");
    let substr = create_sticky(&mut st, Point::new(400.0, 0.0), "Cathedral");

    let case = crate::logic::command::FindOptions {
        case: ambre_core::CaseMatch::Sensitive,
        word: ambre_core::WordMatch::Anywhere,
    };
    let r = find(&mut st, "Cat", case, None);
    // Case-sensitive: "Cat" and "Cathedral" (substring) match, "cat" does not.
    assert_eq!(r.hits, vec![exact.clone(), substr]);

    let whole = crate::logic::command::FindOptions {
        case: ambre_core::CaseMatch::Sensitive,
        word: ambre_core::WordMatch::WholeWord,
    };
    let r = find(&mut st, "Cat", whole, None);
    // Whole-word + case: only the standalone "Cat" survives.
    assert_eq!(r.hits, vec![exact]);
}

/// `TOILE-080`: an element the paint order omits is still found. It comes
/// after the ordered hits, and the omitted ones come in identity order.
#[test]
fn find_reaches_an_element_the_order_omits() {
    let mut st = ToileState::new();
    let listed = create_sticky(&mut st, Point::ZERO, "plan");
    let mut omitted: Vec<Id<Element>> = (1..=3)
        .map(|i| create_sticky(&mut st, Point::new(f64::from(i) * 100.0, 0.0), "plan"))
        .collect();
    for id in &omitted {
        st.debug_remove_layer_entry(&NodeId::Element(id.clone()));
    }
    let r = find(&mut st, "plan", Default::default(), None);
    omitted.sort();
    let mut want = vec![listed];
    want.extend(omitted);
    assert_eq!(r.hits, want);
}

/// `TOILE-314`: a shape's label is found as a note's body is, under the same
/// options, in paint order among the notes. A line carries no label.
#[test]
fn find_reaches_the_label_of_a_shape() {
    let mut st = ToileState::new();
    let note = create_sticky(&mut st, Point::ZERO, "Launch plan");
    let mut shapes = Vec::new();
    for (i, kind) in (0..).zip(CLOSED_SHAPES) {
        let out = st.handle_command(ToileCommand::CreateElement {
            kind: ElementKind::Shape(kind),
            at: Point::new(100.0 * f64::from(i + 1), 0.0),
            size: Size::new(80.0, 40.0),
            content: InitContent::None,
            fill: None,
            correlate: None,
        });
        let id = created_id(&out);
        st.handle_command(ToileCommand::SetText {
            id: id.clone(),
            base: String::new().into(),
            text: format!("PLAN {i}").into(),
        });
        shapes.push(id);
    }
    let opts = crate::logic::command::FindOptions::default();
    let mut want = vec![note];
    want.extend(shapes.iter().cloned());
    assert_eq!(find(&mut st, "plan", opts, None).hits, want);
    let exact = crate::logic::command::FindOptions {
        case: ambre_core::CaseMatch::Sensitive,
        ..opts
    };
    assert_eq!(find(&mut st, "PLAN", exact, None).hits, shapes);
    let whole = crate::logic::command::FindOptions {
        word: ambre_core::WordMatch::WholeWord,
        ..opts
    };
    assert_eq!(
        find(&mut st, "1", whole, None).hits,
        shapes.get(1).cloned().into_iter().collect::<Vec<_>>()
    );
}

#[test]
fn find_ignores_non_text_elements_and_empty_query() {
    let mut st = ToileState::new();
    let _rect = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    create_sticky(&mut st, Point::new(200.0, 0.0), "findme");

    let opts = crate::logic::command::FindOptions::default();
    // A shape's empty label holds no text, so its kind name matches nothing.
    assert!(find(&mut st, "rect", opts, None).hits.is_empty());
    // An empty query clears the result set (the UI's "panel closed" signal).
    let r = find(&mut st, "", opts, None);
    assert!(r.hits.is_empty());
    assert!(r.focus.is_none());
    // A real match still resolves.
    assert_eq!(find(&mut st, "findme", opts, None).hits.len(), 1);
}

// -----------------------------------------------------------------------------
// Ephemeral presence
// -----------------------------------------------------------------------------

/// The live peer set the events carry (`PRESENCE-009`): one event, the whole
/// set, which the view adopts as it stands.
fn live_set(events: Vec<ToileEvent>) -> Vec<crate::logic::command::PresenceUpdate> {
    events
        .into_iter()
        .find_map(|e| match e {
            ToileEvent::PeerPresence(peers) => Some(peers),
            _ => None,
        })
        .expect("expected a PeerPresence event")
}

/// A presence sample with a cursor and nothing else.
fn sample_at(x: f64, y: f64) -> PresencePayload {
    PresencePayload {
        cursor: Some(Point::new(x, y)),
        ..PresencePayload::default()
    }
}

/// Broadcast `payload` from `st` at `now` and return the ephemeral.
fn presence_frame(
    st: &mut ToileState,
    payload: PresencePayload,
    now: Instant<PageLoad>,
) -> ambre_core::Payload<ambre_core::EphemeralBytes> {
    st.handle_command(ToileCommand::Presence { payload, now })
        .ephemeral
        .expect("presence broadcasts an ephemeral")
}

/// `TOILE-286`: the board holds no user id until the session seeds one, and
/// that id afterwards.
#[test]
fn identity_is_seeded_and_read_back() {
    // #1: my_user_id is `None` until SessionReady, then the dispatcher seeds it.
    let mut st = ToileState::new();
    assert!(st.user_id().is_none());
    let me = Id::<User>::mint();
    st.set_user_id(me);
    assert_eq!(st.user_id(), Some(me));
}

#[test]
fn a_stroke_in_flight_reaches_the_other_users() {
    // `TOILE-106`: each sample of a stroke being drawn rides presence, so the
    // other boards see the pen move instead of waiting for the commit. The
    // board it rides is never touched: an in-flight stroke is not document
    // state until release (`TOILE-105`).
    let mut drawer = ToileState::new();
    let tail = vec![
        StrokePoint {
            x: Px::<StoredBoard>::new(10.0),
            y: Px::<StoredBoard>::new(10.0),
            pressure: ambre_core::Bounded::<crate::message::UnitFraction>::HALF,
        },
        StrokePoint {
            x: Px::<StoredBoard>::new(12.0),
            y: Px::<StoredBoard>::new(14.0),
            pressure: ambre_core::Bounded::<crate::message::UnitFraction>::new(0.6)
                .expect("a pressure inside 0 ..= 1"),
        },
    ];
    let out = drawer.handle_command(ToileCommand::Presence {
        payload: PresencePayload {
            name: None,
            cursor: Some(Point::new(12.0, 14.0)),
            selection: Vec::new(),
            live_stroke: Some(tail.clone()),
            laser: None,
            present_slide: None,
        },
        now: Instant::<PageLoad>::new(1_000.0),
    });
    assert!(out.update.is_none(), "a stroke in flight writes nothing");
    let frame = out.ephemeral.expect("the sample broadcasts");

    let mut watcher = ToileState::new();
    let drawer_id = Id::<User>::mint();
    watcher.apply_ephemeral(drawer_id, &frame);
    assert_eq!(
        watcher
            .peer_presence(&drawer_id)
            .and_then(|p| p.live_stroke.clone()),
        Some(tail),
        "the watcher sees no pen"
    );
    assert_eq!(
        watcher.element_count(),
        Count::<Elements>::ZERO,
        "nothing landed on the board"
    );
}

#[test]
fn presence_command_broadcasts_ephemeral_only() {
    // A local presence sample rides the ephemeral leg. The board emits no
    // display event while the live set holds steady, and no CRDT delta. The UI
    // draws its own cursor.
    let mut st = ToileState::new();
    let a = create_sticky(&mut st, Point::ZERO, "note");
    let payload = PresencePayload {
        name: None,
        cursor: Some(Point::new(12.0, 34.0)),
        selection: vec![a],
        live_stroke: None,
        laser: Some(Point::new(50.0, 60.0)),
        present_slide: None,
    };
    let out = st.handle_command(ToileCommand::Presence {
        payload,
        now: Instant::<PageLoad>::new(1_000.0),
    });
    assert!(out.display.is_empty(), "presence emits no display event");
    assert!(out.update.is_none(), "presence is never a CRDT delta");
    assert!(
        out.ephemeral.is_some(),
        "presence must broadcast an ephemeral"
    );
    // `TOILE-183`: the sample pushed no undo item. The first undo takes back
    // the sticky, the last edit before it.
    st.handle_command(ToileCommand::Undo);
    assert_eq!(
        st.element_count(),
        Count::<Elements>::ZERO,
        "the first undo took the sticky back"
    );
}

#[test]
fn the_outbound_sample_carries_the_session_display_name() {
    // TOILE-UI-076: the name comes from the session this thread already holds,
    // so a collaborator reads a name and not a hex prefix. It is cosmetic
    // (`PRESENCE-004`): it travels beside the sample and decides nothing.
    let mut sender = ToileState::new();
    sender
        .set_display_name(ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada").unwrap());
    let frame = presence_frame(
        &mut sender,
        sample_at(1.0, 2.0),
        Instant::<PageLoad>::new(0.0),
    );

    let mut rx = ToileState::new();
    let peers = live_set(rx.apply_ephemeral(Id::<User>::mint(), &frame));
    assert_eq!(peers.len(), 1);
    assert_eq!(peers[0].presence.name.as_ref().unwrap().as_str(), "Ada");

    // A session with no name yet sends none, and the receiver falls back to the
    // short handle rather than paint an empty chip.
    let mut anonymous = ToileState::new();
    let frame = presence_frame(
        &mut anonymous,
        sample_at(3.0, 4.0),
        Instant::<PageLoad>::new(0.0),
    );
    let peers = live_set(rx.apply_ephemeral(Id::<User>::mint(), &frame));
    assert!(peers.iter().any(|p| p.presence.name.is_none()));
}

#[test]
fn a_peer_who_stops_sending_leaves_the_live_set() {
    // TOILE-185 / TOILE-UI-075 / PRESENCE-009: a departure is the absence of an
    // entry. No departure signal exists anywhere. The peer ages out against the
    // clock the local samples carry, and the event that says so is the whole
    // set.
    let mut sender = ToileState::new();
    let frame = presence_frame(
        &mut sender,
        sample_at(5.0, 5.0),
        Instant::<PageLoad>::new(0.0),
    );

    let mut rx = ToileState::new();
    // The receiver's clock starts at the first local sample.
    rx.handle_command(ToileCommand::Presence {
        payload: PresencePayload::default(),
        now: Instant::<PageLoad>::new(1_000.0),
    });
    let alice = Id::<User>::mint();
    assert_eq!(live_set(rx.apply_ephemeral(alice, &frame)).len(), 1);

    // Still inside the TTL: Alice is live, and the local sample says nothing new.
    let out = rx.handle_command(ToileCommand::Presence {
        payload: PresencePayload::default(),
        now: Instant::<PageLoad>::new(1_000.0 + PRESENCE_TTL.get() - 1.0),
    });
    assert!(out.display.is_empty(), "nothing left the set yet");
    assert!(rx.peer_presence(&alice).is_some());

    // Past it: the set changes, and the event that announces it is empty.
    let out = rx.handle_command(ToileCommand::Presence {
        payload: PresencePayload::default(),
        now: Instant::<PageLoad>::new(1_000.0 + PRESENCE_TTL.get() + 1.0),
    });
    assert!(
        live_set(out.display).is_empty(),
        "a peer past its TTL is an absent entry"
    );
    assert!(rx.peer_presence(&alice).is_none());
}

#[test]
fn a_departure_message_drops_the_peer_at_once() {
    // PRESENCE-014: the relay says a peer stopped watching, so the live set
    // loses them now rather than at the end of the TTL. The timeout stays the
    // fallback for a message that never arrives.
    let mut sender = ToileState::new();
    let frame = presence_frame(
        &mut sender,
        sample_at(3.0, 3.0),
        Instant::<PageLoad>::new(0.0),
    );

    let mut rx = ToileState::new();
    let alice = Id::<User>::mint();
    assert_eq!(live_set(rx.apply_ephemeral(alice, &frame)).len(), 1);

    let events = rx.peer_left(alice);
    assert!(
        live_set(events).is_empty(),
        "the departure hands back the set that remains"
    );
    assert!(rx.peer_presence(&alice).is_none());

    // A peer nobody was painting is not a change: no event, no repaint.
    assert!(
        rx.peer_left(Id::<User>::mint()).is_empty(),
        "a departure for an unknown peer says nothing"
    );
}

/// `TOILE-287`: a local clock that steps backwards ages no peer out of the
/// live set.
#[test]
fn a_clock_that_steps_backwards_ages_nobody() {
    // The local clock is monotonic: an NTP correction or a suspended tab must
    // not empty the board of every peer at once.
    let mut sender = ToileState::new();
    let frame = presence_frame(
        &mut sender,
        sample_at(1.0, 1.0),
        Instant::<PageLoad>::new(0.0),
    );

    let mut rx = ToileState::new();
    rx.handle_command(ToileCommand::Presence {
        payload: PresencePayload::default(),
        now: Instant::<PageLoad>::new(100_000.0),
    });
    let alice = Id::<User>::mint();
    rx.apply_ephemeral(alice, &frame);

    rx.handle_command(ToileCommand::Presence {
        payload: PresencePayload::default(),
        now: Instant::<PageLoad>::new(0.0),
    });
    assert!(
        rx.peer_presence(&alice).is_some(),
        "a clock stepping back keeps the peer"
    );
}

#[test]
fn a_sample_replaces_the_peers_presence_whole() {
    // TOILE-178: a field a sender leaves out is a field the receiver clears. A
    // merge of the two samples would keep the stale selection.
    let mut sender = ToileState::new();
    let a = create_sticky(&mut sender, Point::ZERO, "note");
    let with_selection = PresencePayload {
        cursor: Some(Point::new(1.0, 1.0)),
        selection: vec![a],
        laser: Some(Point::new(2.0, 2.0)),
        ..PresencePayload::default()
    };
    let first = presence_frame(&mut sender, with_selection, Instant::<PageLoad>::new(0.0));
    let second = presence_frame(
        &mut sender,
        sample_at(9.0, 9.0),
        Instant::<PageLoad>::new(0.0),
    );

    let mut rx = ToileState::new();
    let alice = Id::<User>::mint();
    rx.apply_ephemeral(alice, &first);
    rx.apply_ephemeral(alice, &second);

    let now = rx.peer_presence(&alice).expect("Alice is live");
    assert_eq!(now.cursor, Some(Point::new(9.0, 9.0)));
    assert!(now.selection.is_empty(), "the selection was not kept");
    assert!(now.laser.is_none(), "the laser was not kept");
}

#[test]
fn apply_ephemeral_keys_presence_by_user_id_without_touching_history() {
    // #2 / DoD: an inbound presence sample yields a PeerPresence keyed by the
    // resolved Id<User> and mutates neither the doc nor its history.
    let mut sender = ToileState::new();
    let payload = PresencePayload {
        name: None,
        cursor: Some(Point::new(7.0, 8.0)),
        selection: Vec::new(),
        live_stroke: Some(vec![StrokePoint::full_pressure(
            Px::<StoredBoard>::new(1.0),
            Px::<StoredBoard>::new(2.0),
        )]),
        laser: None,
        present_slide: None,
    };
    let frame = presence_frame(&mut sender, payload.clone(), Instant::<PageLoad>::new(0.0));

    let mut rx = ToileState::new();
    let before = rx.export_snapshot();
    let count_before = rx.element_count();

    let alice = Id::<User>::mint();
    let peers = live_set(rx.apply_ephemeral(alice, &frame));
    assert_eq!(peers.len(), 1);
    assert_eq!(peers[0].user_id, alice);
    assert_eq!(peers[0].presence, payload);
    assert_eq!(rx.peer_presence(&alice), Some(&payload));

    // Non-mutating: neither the CRDT snapshot nor the element set moves.
    assert_eq!(rx.export_snapshot(), before);
    assert_eq!(rx.element_count(), count_before);

    // The board tracks a second peer independently, keyed by its own Id<User>,
    // and the set carries both.
    let bob = Id::<User>::mint();
    let bob_frame = presence_frame(
        &mut sender,
        PresencePayload::default(),
        Instant::<PageLoad>::new(0.0),
    );
    let peers = live_set(rx.apply_ephemeral(bob, &bob_frame));
    assert_eq!(peers.len(), 2, "the event carries the whole live set");
    assert!(rx.peer_presence(&alice).is_some());
    assert_eq!(rx.peer_presence(&bob), Some(&PresencePayload::default()));
}

#[test]
fn apply_ephemeral_drops_a_malformed_sample() {
    let mut rx = ToileState::new();
    let events = rx.apply_ephemeral(Id::<User>::mint(), &vec![0xFF, 0x00, 0x13, 0x37].into());
    assert!(
        events.is_empty(),
        "a malformed presence sample yields no event"
    );
}

// -----------------------------------------------------------------------------
// The export cursor (`toile-engine section 1.4`)
// -----------------------------------------------------------------------------

/// `TOILE-217`: an import takes the cursor past the operations it brought in.
/// The next local edit therefore does not send a peer its own work back.
#[test]
fn an_import_is_not_broadcast_back() {
    let mut author = ToileState::new();
    create_rect(&mut author, Point::ZERO, Size::new(10.0, 10.0));
    let snapshot = author.export_snapshot();

    let mut reader = ToileState::new();
    reader.apply_remote_snapshot(&snapshot);
    let out = reader.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Rect),
        at: Point::new(50.0, 0.0),
        size: Size::new(10.0, 10.0),
        content: InitContent::None,
        fill: None,
        correlate: None,
    });
    let delta = out.update.expect("a create must produce a delta");

    // A peer holding nothing sees nothing in this delta: the author's element
    // is not in it. Its own create is, but it depends on the reader's genesis
    // operations, which this peer does not hold, so Loro keeps it pending.
    let mut naive = ToileState::new();
    naive.apply_remote(&delta);
    assert_eq!(
        naive.element_count(),
        Count::<Elements>::ZERO,
        "the delta must carry no operation the reader merely imported"
    );

    // The author, who holds everything the delta depends on, gets the new one.
    let mut third = ToileState::new();
    third.apply_remote_snapshot(&snapshot);
    third.apply_remote(&delta);
    assert_eq!(third.element_count(), Count::<Elements>::new(2));
}

/// The board opens by committing its own scaffolding, and the first import
/// lands before any flush. Those genesis operations are ours, and no flush has
/// sent them out. The cursor must therefore keep our own counter across an
/// import. Otherwise the next local delta depends on operations no peer holds,
/// and a peer that cannot resolve a dependency never shows the edit.
#[test]
fn an_import_does_not_swallow_our_own_unbroadcast_genesis() {
    let mut author = ToileState::new();
    create_rect(&mut author, Point::ZERO, Size::new(10.0, 10.0));
    let snapshot = author.export_snapshot();

    // A brand-new board: it commits its own scaffolding and never sends it.
    let mut reader = ToileState::new();
    reader.apply_remote_snapshot(&snapshot);
    let out = reader.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Rect),
        at: Point::new(50.0, 0.0),
        size: Size::new(10.0, 10.0),
        content: InitContent::None,
        fill: None,
        correlate: None,
    });
    let delta = out.update.expect("a create must produce a delta");

    // The author receives it. Without the genesis operations the create depends
    // on, Loro would hold it pending and the element would never appear.
    author.apply_remote(&delta);
    assert_eq!(
        author.element_count(),
        Count::<Elements>::new(2),
        "the delta must carry everything it depends on"
    );
}

/// `TOILE-245`: a local restore leaves the cursor alone. What this client wrote
/// before it closed may have reached no peer, and a reopen mints a fresh peer
/// id. Absorbing the restored history would therefore drop an offline session
/// for good.
#[test]
fn a_restore_still_offers_what_this_client_wrote_offline() {
    // A session that wrote something and closed without ever flushing to a peer.
    let mut offline = ToileState::new();
    create_rect(&mut offline, Point::ZERO, Size::new(10.0, 10.0));
    let disk = offline.export_snapshot();

    // The reopen: a fresh board, a fresh peer id, restoring from disk.
    let mut reopened = ToileState::new();
    reopened
        .import_snapshot(&disk)
        .expect("a board this build wrote reads back at the current schema");
    assert_eq!(reopened.element_count(), Count::<Elements>::new(1));

    let out = reopened.handle_command(ToileCommand::MoveElements {
        ids: vec![
            reopened
                .debug_viewport()
                .nodes
                .iter()
                .find_map(|n| match n {
                    crate::logic::command::DisplayNode::Element(e) => Some(e.id.clone()),
                    crate::logic::command::DisplayNode::Connector(_) => None,
                })
                .expect("the restored element"),
        ],
        delta: Vec2::new(5.0, 0.0),
    });
    let delta = out.update.expect("a move must produce a delta");

    // A peer that has seen nothing gets the whole restored session out of that
    // first flush, the element included -- not just the move.
    let mut peer = ToileState::new();
    peer.apply_remote(&delta);
    assert_eq!(
        peer.element_count(),
        Count::<Elements>::new(1),
        "the restored history must still be offered to a peer"
    );
}

// -----------------------------------------------------------------------------
// Groups
// -----------------------------------------------------------------------------

#[test]
fn group_unions_bounds_and_sits_below_members() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(90.0, 90.0), Size::new(10.0, 10.0));
    let out = st.handle_command(ToileCommand::GroupElements {
        ids: vec![a.clone(), b.clone()],
    });
    let g = created_id(&out);
    // Derived bounds span both members.
    assert_eq!(st.bounds_of(&g), Some(Rect::new(0.0, 0.0, 100.0, 100.0)));
    // The group node sits below both members in paint order.
    assert_eq!(
        st.layer_order(),
        &[NodeId::Element(g), NodeId::Element(a), NodeId::Element(b),]
    );
}

/// Holds `TOILE-155` and `TOILE-150`: a resize aimed at a group writes nothing.
/// A rotation leaves its box derived, even with a member a peer deleted.
#[test]
fn a_group_takes_no_box_from_a_resize_or_a_rotation() {
    let mut a = ToileState::new();
    let mut b = ToileState::new();
    a.set_user_id(Id::<User>::mint());
    b.set_user_id(Id::<User>::mint());
    let x = create_rect(&mut a, Point::ZERO, Size::new(10.0, 10.0));
    let y = create_rect(&mut a, Point::new(90.0, 90.0), Size::new(10.0, 10.0));
    b.apply_remote_snapshot(&a.export_snapshot());
    // A binds both while B deletes one: the merged group names a dead member.
    let out = a.handle_command(ToileCommand::GroupElements {
        ids: vec![x.clone(), y],
    });
    let g = created_id(&out);
    let deleted = b.handle_command(ToileCommand::DeleteElements { ids: vec![x] });
    a.apply_remote(&deleted.update.expect("the delete is a change"));
    b.apply_remote(&out.update.expect("the binding is a change"));

    let resized = a.handle_command(ToileCommand::ResizeElement {
        id: g.clone(),
        new: Rect::new(0.0, 0.0, 60.0, 50.0),
    });
    assert!(resized.update.is_none(), "a group resize wrote a change");
    let rotated = a.handle_command(ToileCommand::RotateElement {
        id: g.clone(),
        radians: ambre_core::Radians::new(0.5),
    });
    b.apply_remote(&rotated.update.expect("the rotation is a change"));
    let mut rebuilt = ToileState::new();
    rebuilt.apply_remote_snapshot(&a.export_snapshot());
    assert_eq!(a.bounds_of(&g), None, "a group took a leaf box");
    assert_eq!(a.debug_caches(), b.debug_caches());
    assert_eq!(a.debug_caches(), rebuilt.debug_caches());
}

#[test]
fn derive_populates_the_group_edge_on_members() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(90.0, 90.0), Size::new(10.0, 10.0));
    let g = created_id(&st.handle_command(ToileCommand::GroupElements {
        ids: vec![a.clone(), b.clone()],
    }));
    let vp = st.debug_viewport();
    let group_of = |id: &Id<Element>| {
        vp.nodes.iter().find_map(|n| match n {
            DisplayNode::Element(e) if &e.id == id => Some(e.group.clone()),
            _ => None,
        })
    };
    // Both members carry the enclosing group edge; the group node itself is
    // top-level (no parent group).
    assert_eq!(group_of(&a), Some(Some(g.clone())));
    assert_eq!(group_of(&b), Some(Some(g.clone())));
    assert_eq!(group_of(&g), Some(None));
}

/// `TOILE-266`: two peers bind one element into two groups at once. Each
/// peer learns the two parents in its own order, and both name the same one.
#[test]
fn an_element_bound_into_two_groups_names_one_on_both_peers() {
    let mut a = ToileState::with_peer(ambre_core::PeerId::new(1));
    let x = create_rect(&mut a, Point::ZERO, Size::new(10.0, 10.0));
    let y = create_rect(&mut a, Point::new(20.0, 0.0), Size::new(10.0, 10.0));
    let z = create_rect(&mut a, Point::new(40.0, 0.0), Size::new(10.0, 10.0));
    let mut b = ToileState::with_peer(ambre_core::PeerId::new(2));
    b.import_snapshot(&a.export_snapshot())
        .expect("a snapshot this build wrote reads back at the current schema");

    a.handle_command(ToileCommand::GroupElements {
        ids: vec![x.clone(), y],
    });
    b.handle_command(ToileCommand::GroupElements {
        ids: vec![x.clone(), z],
    });
    let (sa, sb) = (a.export_snapshot(), b.export_snapshot());
    a.apply_remote_snapshot(&sb);
    b.apply_remote_snapshot(&sa);

    let group_of = |st: &ToileState| {
        st.debug_viewport().nodes.iter().find_map(|n| match n {
            DisplayNode::Element(e) if e.id == x => Some(e.group.clone()),
            _ => None,
        })
    };
    let on_a = group_of(&a);
    assert!(matches!(on_a, Some(Some(_))), "x sits in a group: {on_a:?}");
    assert_eq!(on_a, group_of(&b));
}

#[test]
fn moving_a_group_translates_its_members() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(20.0, 0.0), Size::new(10.0, 10.0));
    let g = created_id(&st.handle_command(ToileCommand::GroupElements {
        ids: vec![a.clone(), b.clone()],
    }));
    st.handle_command(ToileCommand::MoveElements {
        ids: vec![g.clone()],
        delta: Vec2::new(5.0, 5.0),
    });
    assert_eq!(st.bounds_of(&a), Some(Rect::new(5.0, 5.0, 15.0, 15.0)));
    assert_eq!(st.bounds_of(&b), Some(Rect::new(25.0, 5.0, 35.0, 15.0)));
    assert_eq!(st.bounds_of(&g), Some(Rect::new(5.0, 5.0, 35.0, 15.0)));
}

#[test]
fn ungroup_keeps_children_and_order() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(20.0, 0.0), Size::new(10.0, 10.0));
    let g = created_id(&st.handle_command(ToileCommand::GroupElements {
        ids: vec![a.clone(), b.clone()],
    }));
    st.handle_command(ToileCommand::UngroupElements {
        groups: vec![g.clone()],
    });
    // The group node is gone; both children survive in their prior order.
    assert!(st.bounds_of(&g).is_none());
    assert_eq!(st.layer_order(), &[NodeId::Element(a), NodeId::Element(b)]);
}

/// `TOILE-094`: ungrouping a multi-selection is one gesture, so one undo
/// restores every group it unbound.
#[test]
fn ungrouping_three_groups_is_one_undo_item() {
    let mut st = ToileState::new();
    let mut groups = Vec::new();
    for i in 0..3 {
        let x = f64::from(i) * 100.0;
        let a = create_rect(&mut st, Point::new(x, 0.0), Size::new(10.0, 10.0));
        let b = create_rect(&mut st, Point::new(x + 20.0, 0.0), Size::new(10.0, 10.0));
        groups.push(created_id(
            &st.handle_command(ToileCommand::GroupElements { ids: vec![a, b] }),
        ));
    }
    st.handle_command(ToileCommand::UngroupElements {
        groups: groups.clone(),
    });
    assert!(groups.iter().all(|g| st.bounds_of(g).is_none()));
    st.handle_command(ToileCommand::Undo);
    for g in &groups {
        assert_eq!(
            st.membership_of(g).len(),
            2,
            "one undo restores every group"
        );
    }
}

/// `TOILE-UI-175`: a restyle over a whole selection is one gesture, so one
/// undo restores the style of every element it named.
#[test]
fn a_restyle_over_a_selection_is_one_undo_item() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(20.0, 0.0), Size::new(10.0, 10.0));
    let before = (st.style_of(&a), st.style_of(&b));
    // Built on the birth style of a rectangle: a restyle keeps the corner,
    // which no surface shows.
    let style = ElementStyle {
        fill: Some(Rgba::from_bits(0x1122_33ff)),
        ..ElementStyle::for_kind(ElementKind::Shape(ShapeKind::Rect))
    };
    st.handle_command(ToileCommand::RestyleElements {
        ids: vec![a.clone(), b.clone()],
        edits: LookEdit::all_of(&style),
    });
    assert_eq!((st.style_of(&a), st.style_of(&b)), (style.clone(), style));
    st.handle_command(ToileCommand::Undo);
    assert_eq!(
        (st.style_of(&a), st.style_of(&b)),
        before,
        "one undo restores both"
    );
}

/// `TOILE-264`: a list holding a group unbinds it and answers nothing for the
/// ids that are not groups; a list holding none answers one error.
#[test]
fn a_mixed_ungroup_answers_nothing_for_its_non_groups() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(20.0, 0.0), Size::new(10.0, 10.0));
    let c = create_rect(&mut st, Point::new(40.0, 0.0), Size::new(10.0, 10.0));
    let d = create_rect(&mut st, Point::new(60.0, 0.0), Size::new(10.0, 10.0));
    let g = created_id(&st.handle_command(ToileCommand::GroupElements { ids: vec![a, b] }));
    let out = st.handle_command(ToileCommand::UngroupElements {
        groups: vec![c.clone(), g.clone(), d.clone()],
    });
    assert!(st.bounds_of(&g).is_none(), "the group unbinds");
    assert!(
        !out.display
            .iter()
            .any(|e| matches!(e, ToileEvent::Error(_))),
        "no error for the non-groups beside it"
    );
    let out = st.handle_command(ToileCommand::UngroupElements { groups: vec![c, d] });
    assert!(matches!(
        out.display.as_slice(),
        [ToileEvent::Error(ToileError::NotAGroup(_))]
    ));
}

/// `TOILE-094`: a group and its own enclosing group ungrouped in one gesture
/// leave both members on the board, whichever the selection lists first.
#[test]
fn ungrouping_a_group_with_its_parent_unbinds_both() {
    for inner_first in [false, true] {
        let mut st = ToileState::new();
        let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
        let b = create_rect(&mut st, Point::new(20.0, 0.0), Size::new(10.0, 10.0));
        let c = create_rect(&mut st, Point::new(40.0, 0.0), Size::new(10.0, 10.0));
        let inner = created_id(&st.handle_command(ToileCommand::GroupElements {
            ids: vec![a.clone(), b.clone()],
        }));
        let outer = created_id(&st.handle_command(ToileCommand::GroupElements {
            ids: vec![inner.clone(), c.clone()],
        }));
        let groups = if inner_first {
            vec![inner.clone(), outer.clone()]
        } else {
            vec![outer.clone(), inner.clone()]
        };
        st.handle_command(ToileCommand::UngroupElements { groups });
        assert!(st.bounds_of(&inner).is_none() && st.bounds_of(&outer).is_none());
        assert_eq!(
            st.layer_order(),
            &[NodeId::Element(a), NodeId::Element(b), NodeId::Element(c)]
        );
    }
}

#[test]
fn deleting_a_group_cascades_to_members() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(20.0, 0.0), Size::new(10.0, 10.0));
    let g = created_id(&st.handle_command(ToileCommand::GroupElements {
        ids: vec![a.clone(), b.clone()],
    }));
    st.handle_command(ToileCommand::DeleteElements { ids: vec![g] });
    assert_eq!(st.element_count(), Count::<Elements>::ZERO);
    assert!(st.layer_order().is_empty());
}

// -----------------------------------------------------------------------------
// Frames: membership + z-order invariant
// -----------------------------------------------------------------------------

fn create_frame(st: &mut ToileState, at: Point, size: Size) -> Id<Element> {
    created_id(&st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Frame,
        at,
        size,
        content: InitContent::None,
        fill: None,
        correlate: None,
    }))
}

/// A frame created like [`create_frame`], read back as the frame it is.
fn create_slide(st: &mut ToileState, at: Point, size: Size) -> Id<Frame> {
    let id = create_frame(st, at, size);
    st.frame(&id).expect("a frame")
}

// -----------------------------------------------------------------------------
// Links on an element (toile-links)
// -----------------------------------------------------------------------------

/// Read an element's link back out of the derived viewport.
fn link_of(st: &ToileState, id: &Id<Element>) -> Option<LinkTarget> {
    st.debug_viewport().nodes.iter().find_map(|n| match n {
        DisplayNode::Element(e) if &e.id == id => Some(e.link.clone()),
        _ => None,
    })?
}

/// A command sets a link, the painted element carries it back, and absence
/// clears it rather than an empty value (`TOILE-062`, `TOILE-230`).
#[test]
fn a_link_is_set_and_cleared() {
    let mut st = ToileState::new();
    let id = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    assert_eq!(link_of(&st, &id), None, "an element is born unlinked");

    let target = LinkTarget::Url("https://example.org/".into());
    let out = st.handle_command(ToileCommand::SetLink {
        id: id.clone(),
        link: Some(target.clone()),
    });
    assert!(out.update.is_some(), "a link broadcasts a delta");
    assert_eq!(link_of(&st, &id), Some(target));

    st.handle_command(ToileCommand::SetLink {
        id: id.clone(),
        link: None,
    });
    assert_eq!(link_of(&st, &id), None, "clearing removes the register");
}

/// `TOILE-066`: setting a link and clearing it are one undo item each. One
/// undo restores the link, a second takes it away, and the element stays.
#[test]
fn each_link_write_is_one_undo_item() {
    let mut st = ToileState::new();
    let id = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let target = LinkTarget::Url("https://example.org/".into());
    st.handle_command(ToileCommand::SetLink {
        id: id.clone(),
        link: Some(target.clone()),
    });
    st.handle_command(ToileCommand::SetLink {
        id: id.clone(),
        link: None,
    });

    st.handle_command(ToileCommand::Undo);
    assert_eq!(
        link_of(&st, &id),
        Some(target),
        "one undo restores the link"
    );
    st.handle_command(ToileCommand::Undo);
    assert_eq!(link_of(&st, &id), None, "a second undo takes it away");
    assert_eq!(
        st.element_count(),
        Count::<Elements>::new(1),
        "the element is not undone"
    );
    st.handle_command(ToileCommand::Redo);
    assert!(link_of(&st, &id).is_some(), "a redo sets it again");
}

/// `TOILE-115`: the one board command a jump sends commits nothing, so the
/// undo after it reverts the edit made before it.
#[test]
fn a_jump_is_not_an_undo_item() {
    let mut st = ToileState::new();
    let frame = create_frame(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    let out = st.handle_command(ToileCommand::RequestSelectionStats {
        ids: vec![frame],
        kind: StatsRequestKind::Fit,
    });
    assert!(out.update.is_none(), "the jump writes nothing");
    st.handle_command(ToileCommand::Undo);
    assert_eq!(
        st.element_count(),
        Count::<Elements>::ZERO,
        "the undo takes back the frame"
    );
}

/// `TOILE-111`: setting a link writes the link register alone -- the style, the
/// geometry and the lock are what they were.
#[test]
fn setting_a_link_touches_nothing_else() {
    let mut st = ToileState::new();
    let id = create_rect(&mut st, Point::new(4.0, 8.0), Size::new(30.0, 20.0));
    let before = st
        .debug_viewport()
        .nodes
        .iter()
        .find_map(|n| match n {
            DisplayNode::Element(e) if e.id == id => Some(e.clone()),
            _ => None,
        })
        .expect("the element is painted");

    st.handle_command(ToileCommand::SetLink {
        id: id.clone(),
        link: Some(LinkTarget::Frame(Id::<Element>::from_text("f".into()))),
    });

    let after = st
        .debug_viewport()
        .nodes
        .iter()
        .find_map(|n| match n {
            DisplayNode::Element(e) if e.id == id => Some(e.clone()),
            _ => None,
        })
        .expect("the element is still painted");
    assert_eq!(after.bounds, before.bounds, "geometry moved");
    assert_eq!(after.style.fill, before.style.fill, "fill changed");
    assert_eq!(after.style.stroke, before.style.stroke, "stroke changed");
    assert_eq!(after.locked, before.locked, "lock changed");
    assert_eq!(st.bounds_of(&id), st.bounds_of(&id));
    assert!(
        after.link.is_some(),
        "the link is the one thing that changed"
    );
}

/// `TOILE-109`: a link outlives its target. Deleting the frame a link points at
/// leaves the register alone. The frame may come back through a late change or
/// an undo, and a read must never destroy data.
#[test]
fn deleting_the_target_frame_leaves_the_link() {
    let mut st = ToileState::new();
    let frame = create_frame(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    let id = create_rect(&mut st, Point::new(400.0, 0.0), Size::new(10.0, 10.0));
    let target = LinkTarget::Frame(frame.clone());
    st.handle_command(ToileCommand::SetLink {
        id: id.clone(),
        link: Some(target.clone()),
    });

    st.handle_command(ToileCommand::DeleteElements { ids: vec![frame] });
    assert_eq!(
        link_of(&st, &id),
        Some(target),
        "the link must survive its target"
    );
}

/// `TOILE-288`: the board refuses a link whole when it does not hold the
/// target element.
#[test]
fn linking_a_missing_element_is_refused() {
    let mut st = ToileState::new();
    let out = st.handle_command(ToileCommand::SetLink {
        id: Id::<Element>::from_text("nope".into()),
        link: Some(LinkTarget::Url("https://example.org/".into())),
    });
    assert!(out.update.is_none(), "a refused link writes nothing");
    assert!(
        out.display
            .iter()
            .any(|e| matches!(e, ToileEvent::Error(ToileError::NoSuchElement(_)))),
    );
}

#[test]
fn set_frame_children_adds_and_removes_membership() {
    let mut st = ToileState::new();
    let f = create_frame(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    let a = create_rect(&mut st, Point::new(310.0, 10.0), Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(330.0, 10.0), Size::new(10.0, 10.0));

    st.handle_command(ToileCommand::SetFrameChildren {
        frame: f.clone(),
        add: vec![a.clone(), b.clone()],
        remove: vec![],
    });
    assert_eq!(st.membership_of(&f), vec![a.clone(), b.clone()]);

    st.handle_command(ToileCommand::SetFrameChildren {
        frame: f.clone(),
        add: vec![],
        remove: vec![a.clone()],
    });
    assert_eq!(st.membership_of(&f), vec![b]);
}

/// `TOILE-UI-149`: the removal takes an element out of the frame whose list
/// holds it, not out of the frame whose box contains it. Here the box sits in
/// `near`, and the member list is `far`'s.
#[test]
fn remove_from_frames_targets_the_real_parent() {
    let mut st = ToileState::new();
    let near = create_frame(&mut st, Point::ZERO, Size::new(100.0, 100.0));
    let far = create_frame(&mut st, Point::new(300.0, 0.0), Size::new(100.0, 100.0));
    let a = create_rect(&mut st, Point::new(10.0, 10.0), Size::new(10.0, 10.0));
    st.handle_command(ToileCommand::SetFrameChildren {
        frame: far.clone(),
        add: vec![a.clone()],
        remove: vec![],
    });

    let out = st.handle_command(ToileCommand::RemoveFromFrames {
        ids: vec![a.clone()],
    });
    assert!(out.update.is_some(), "the removal broadcasts a delta");
    assert!(
        st.membership_of(&far).is_empty(),
        "a stays in its own frame"
    );
    assert!(st.membership_of(&near).is_empty());

    // An element no frame holds writes nothing.
    let out = st.handle_command(ToileCommand::RemoveFromFrames { ids: vec![a] });
    assert!(out.update.is_none(), "nothing held, nothing written");
}

/// The ids a `SelectionData` reply names as framed.
fn framed_of(st: &mut ToileState, ids: Vec<Id<Element>>) -> Vec<Id<Element>> {
    let out = st.handle_command(ToileCommand::RequestSelectionData { ids });
    match out.display.as_slice() {
        [ToileEvent::SelectionData { framed, .. }] => framed.clone(),
        other => panic!("expected SelectionData, got {other:?}"),
    }
}

/// `TOILE-UI-384`: the selection's data names an element its frame holds,
/// though the element sits outside every frame's box. A write and a peer's
/// delta both announce a change, so the view asks again and sees it leave.
#[test]
fn selection_data_names_a_member_outside_its_frame() {
    let mut st = ToileState::new();
    let f = create_frame(&mut st, Point::ZERO, Size::new(100.0, 100.0));
    let a = create_rect(&mut st, Point::new(500.0, 500.0), Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(600.0, 500.0), Size::new(10.0, 10.0));
    st.handle_command(ToileCommand::SetFrameChildren {
        frame: f.clone(),
        add: vec![a.clone()],
        remove: vec![],
    });
    assert_eq!(
        framed_of(&mut st, vec![a.clone(), b.clone()]),
        vec![a.clone()]
    );

    let mut peer = ToileState::new();
    let remote = peer.apply_remote_snapshot(&st.export_snapshot());
    assert!(
        remote.iter().any(|e| matches!(e, ToileEvent::BoardChanged)),
        "a peer's delta announces no change"
    );

    let out = st.handle_command(ToileCommand::RemoveFromFrames {
        ids: vec![a.clone()],
    });
    assert!(
        out.display
            .iter()
            .any(|e| matches!(e, ToileEvent::BoardChanged)),
        "a write announces no change"
    );
    assert!(framed_of(&mut st, vec![a, b]).is_empty());

    let moved = st.handle_command(ToileCommand::SetViewport(
        crate::logic::index::Viewport::default(),
    ));
    assert!(
        !moved
            .display
            .iter()
            .any(|e| matches!(e, ToileEvent::BoardChanged)),
        "a camera move announced a change"
    );
}

/// `TOILE-009`: a member a frame takes from its group leaves that group's box.
/// The detach once kept the old union until the next rebuild.
#[test]
fn a_member_framed_out_of_its_group_shrinks_the_group() {
    let mut st = ToileState::new();
    let f = create_frame(&mut st, Point::ZERO, Size::new(5.0, 5.0));
    let a = create_rect(&mut st, Point::new(0.0, 0.0), Size::new(5.0, 5.0));
    let b = create_rect(&mut st, Point::new(100.0, 0.0), Size::new(5.0, 5.0));
    let g = created_id(&st.handle_command(ToileCommand::GroupElements {
        ids: vec![a.clone(), b.clone()],
    }));
    st.handle_command(ToileCommand::SetFrameChildren {
        frame: f,
        add: vec![b],
        remove: vec![],
    });
    assert_eq!(st.bounds_of(&g), st.bounds_of(&a));
}

/// `TOILE-056`: reading which group or frame an element belongs to walks no
/// board. The selection's data names each member's group and frame, and a
/// camera move derives the visible set, without resolving the element map once.
#[test]
fn a_parent_read_walks_no_board() {
    let mut st = ToileState::new();
    for i in 0..20 {
        create_rect(
            &mut st,
            Point::new(f64::from(i) * 30.0, 0.0),
            Size::new(10.0, 10.0),
        );
    }
    let a = create_rect(&mut st, Point::new(500.0, 500.0), Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(600.0, 500.0), Size::new(10.0, 10.0));
    let g = created_id(&st.handle_command(ToileCommand::GroupElements {
        ids: vec![a.clone(), b.clone()],
    }));
    let f = create_frame(&mut st, Point::new(-500.0, -500.0), Size::new(100.0, 100.0));
    let c = create_rect(&mut st, Point::new(700.0, 500.0), Size::new(10.0, 10.0));
    st.handle_command(ToileCommand::SetFrameChildren {
        frame: f,
        add: vec![c.clone()],
        remove: vec![],
    });

    let before = st.board_walks();
    let out = st.handle_command(ToileCommand::RequestSelectionData {
        ids: vec![a, b, c.clone()],
    });
    st.handle_command(ToileCommand::SetViewport(wide_viewport()));
    assert_eq!(st.board_walks(), before, "a parent read walked the board");
    match out.display.as_slice() {
        [
            ToileEvent::SelectionData {
                elements, framed, ..
            },
        ] => {
            let groups: Vec<_> = elements.iter().map(|e| e.group.clone()).collect();
            assert_eq!(groups, vec![Some(g.clone()), Some(g), None]);
            assert_eq!(framed, &vec![c]);
        }
        other => panic!("expected SelectionData, got {other:?}"),
    }
}

#[test]
fn frame_children_paint_after_their_frame() {
    let mut st = ToileState::new();
    // Create the children first so they sit *below* the later-created frame.
    let a = create_rect(&mut st, Point::new(10.0, 10.0), Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(30.0, 10.0), Size::new(10.0, 10.0));
    let f = create_frame(&mut st, Point::ZERO, Size::new(200.0, 200.0));

    st.handle_command(ToileCommand::SetFrameChildren {
        frame: f.clone(),
        add: vec![a.clone(), b.clone()],
        remove: vec![],
    });

    let order = st.layer_order();
    let idx = |id: &Id<Element>| {
        order
            .iter()
            .position(|n| n == &NodeId::Element(id.clone()))
            .unwrap()
    };
    assert!(idx(&f) < idx(&a), "frame must paint before child a");
    assert!(idx(&f) < idx(&b), "frame must paint before child b");
}

#[test]
fn set_frame_children_detaches_from_a_group() {
    let mut st = ToileState::new();
    let f = create_frame(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    let a = create_rect(&mut st, Point::new(310.0, 10.0), Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(330.0, 10.0), Size::new(10.0, 10.0));
    let g = created_id(&st.handle_command(ToileCommand::GroupElements {
        ids: vec![a.clone(), b.clone()],
    }));

    st.handle_command(ToileCommand::SetFrameChildren {
        frame: f.clone(),
        add: vec![a.clone()],
        remove: vec![],
    });
    assert_eq!(st.membership_of(&f), vec![a.clone()]);
    // `a` left the group; only `b` remains bound to it.
    assert_eq!(st.membership_of(&g), vec![b]);
}

#[test]
fn set_frame_children_is_one_undo_item() {
    let mut st = ToileState::new();
    let f = create_frame(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    let a = create_rect(&mut st, Point::new(310.0, 10.0), Size::new(10.0, 10.0));
    st.handle_command(ToileCommand::SetFrameChildren {
        frame: f.clone(),
        add: vec![a.clone()],
        remove: vec![],
    });
    assert_eq!(st.membership_of(&f), vec![a]);
    st.handle_command(ToileCommand::Undo);
    assert!(
        st.membership_of(&f).is_empty(),
        "one undo reverts the whole membership change"
    );
}

/// `TOILE-048`: a child drawn before its frame is clamped above it, and one
/// undo reverts the membership and the clamp together.
#[test]
fn a_clamped_membership_change_is_one_undo_item() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::new(10.0, 10.0), Size::new(10.0, 10.0));
    let f = create_frame(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    let before = st.layer_order().to_vec();
    st.handle_command(ToileCommand::SetFrameChildren {
        frame: f.clone(),
        add: vec![a.clone()],
        remove: vec![],
    });
    assert_eq!(
        st.layer_order(),
        &[NodeId::Element(f.clone()), NodeId::Element(a.clone())],
        "the clamp lifts the child above its frame"
    );
    st.handle_command(ToileCommand::Undo);
    assert!(st.membership_of(&f).is_empty());
    assert_eq!(
        st.layer_order(),
        before.as_slice(),
        "the clamp is undone too"
    );
}

// -----------------------------------------------------------------------------
// Smart Animate snapshot derivation (`toile-presentation`)
// -----------------------------------------------------------------------------

/// `TOILE-FEAT-110`: a slide's snapshot holds the frame's declared members with
/// their box, rotation, opacity and fill.
#[test]
fn frame_snapshot_captures_declared_children_props() {
    use crate::logic::animate::smart_animate;

    let mut st = ToileState::new();
    let f = create_frame(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    let a = create_rect(&mut st, Point::new(10.0, 20.0), Size::new(30.0, 40.0));
    let b = create_rect(&mut st, Point::new(60.0, 10.0), Size::new(10.0, 10.0));

    // Give `a` a distinctive style + rotation so the snapshot picks them up.
    let style = ElementStyle {
        fill: Some(Rgba::from_bits(0x1234_56FF)),
        opacity: ambre_core::Bounded::<ambre_core::Opacity>::new(0.5).unwrap(),
        ..ElementStyle::default()
    };
    st.handle_command(ToileCommand::RestyleElements {
        ids: vec![a.clone()],
        edits: LookEdit::all_of(&style),
    });
    st.handle_command(ToileCommand::RotateElement {
        id: a.clone(),
        radians: ambre_core::Radians::new(1.0),
    });

    st.handle_command(ToileCommand::SetFrameChildren {
        frame: f.clone(),
        add: vec![a.clone(), b.clone()],
        remove: vec![],
    });

    let snap = st.frame_snapshot(&f);
    // Membership is the declared `children`, in order.
    assert_eq!(
        snap.elements
            .iter()
            .map(|e| e.id.clone())
            .collect::<Vec<_>>(),
        vec![a.clone(), b.clone()]
    );
    let sa = snap.by_id(&a).expect("a captured");
    assert_eq!(
        snap.by_id(&Id::<Element>::from_text("absent".to_owned())),
        None
    );
    assert_eq!(sa.bounds, Rect::new(10.0, 20.0, 40.0, 60.0));
    assert_eq!(sa.rotation, ambre_core::Radians::new(1.0));
    assert_eq!(sa.opacity.get(), 0.5);
    assert_eq!(sa.fill, Some(Rgba::from_bits(0x1234_56FF)));

    // A frame with no children yields an empty snapshot; a transition between an
    // empty and the populated frame fades every child in (endpoint sanity).
    let empty = st.frame_snapshot(&b); // b is a plain rect, no children
    assert!(empty.elements.is_empty());
    let anim = smart_animate(
        &empty,
        &snap,
        ambre_core::Bounded::<crate::logic::animate::Phase>::MAX,
    );
    assert_eq!(anim.len(), 2);
    assert!(
        anim.iter()
            .any(|e| e.id == a && (e.opacity.get() - 0.5).abs() < 1e-6)
    );
}

// -----------------------------------------------------------------------------
// Clipboard: copy / paste / duplicate
// -----------------------------------------------------------------------------

fn clip_of(out: &crate::logic::command::ToileOutcome) -> crate::logic::command::ClipboardPayload {
    out.display
        .iter()
        .find_map(|e| match e {
            ToileEvent::Clipboard(_, p) => Some(p.clone()),
            _ => None,
        })
        .expect("expected a Clipboard event")
}

fn created_ids(out: &crate::logic::command::ToileOutcome) -> Vec<Id<Element>> {
    out.display
        .iter()
        .filter_map(|e| match e {
            ToileEvent::ElementCreated { id, .. } => Some(id.clone()),
            _ => None,
        })
        .collect()
}

fn connector_count(st: &ToileState) -> usize {
    st.layer_order()
        .iter()
        .filter(|n| matches!(n, NodeId::Connector(_)))
        .count()
}

#[test]
fn copy_does_not_mutate_and_paste_remints_offset() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::new(10.0, 10.0), Size::new(20.0, 20.0));

    // Copy reads the selection without touching the doc.
    let copy = st.handle_command(ToileCommand::CopyElements {
        ids: vec![a.clone()],
        ticket: None,
    });
    assert!(copy.update.is_none(), "copy must not produce a CRDT delta");
    assert_eq!(st.element_count(), Count::<Elements>::new(1));
    let payload = clip_of(&copy);
    assert_eq!(payload.origin, Rect::new(10.0, 10.0, 30.0, 30.0));

    // Paste so `origin` (top-left 10,10) lands at (110, 210): +100, +200.
    let paste = st.handle_command(ToileCommand::PasteElements {
        payload,
        at: Point::new(110.0, 210.0),
    });
    assert!(paste.update.is_some(), "paste must broadcast a CRDT delta");
    assert_eq!(st.element_count(), Count::<Elements>::new(2));
    let pasted = created_ids(&paste);
    assert_eq!(pasted.len(), 1);
    assert_ne!(pasted[0], a, "pasted element must get a fresh id");
    assert_eq!(
        st.bounds_of(&pasted[0]),
        Some(Rect::new(110.0, 210.0, 130.0, 230.0))
    );
}

/// `TOILE-137` and `TOILE-138`: a pasted frame is a frame. It carries its
/// speaker notes as the shared text they are born as, never as a scalar
/// field. It takes an element like any other frame.
#[test]
fn a_pasted_frame_carries_its_notes_and_takes_an_element() {
    let mut st = ToileState::new();
    let frame = create_frame(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    st.handle_command(ToileCommand::EditNotes {
        frame: st.frame(&frame).expect("a frame"),
        base: String::new(),
        delta: TextDelta {
            at: Pos::<Char>::ZERO,
            delete: Len::<Char>::ZERO,
            insert: "open on the budget".into(),
        },
    });

    // Copied alone: no member travels with it.
    let copy = st.handle_command(ToileCommand::CopyElements {
        ids: vec![frame.clone()],
        ticket: None,
    });
    let paste = st.handle_command(ToileCommand::PasteElements {
        payload: clip_of(&copy),
        at: Point::new(500.0, 500.0),
    });
    let pasted = created_ids(&paste);
    assert_eq!(pasted.len(), 1);
    let copy_frame = st.frame(&pasted[0]).expect("the copy is a frame");
    assert_eq!(
        st.notes(&copy_frame).unwrap_or_default(),
        "open on the budget",
        "the copy lost its notes"
    );

    // A peer's first edit of the copy's notes converges rather than minting a
    // rival container, which is what a scalar field would have produced.
    let mut peer = ToileState::new();
    peer.apply_remote_snapshot(&st.export_snapshot());
    let da = st
        .handle_command(ToileCommand::EditNotes {
            frame: copy_frame.clone(),
            base: "open on the budget".into(),
            delta: TextDelta {
                at: Pos::<Char>::ZERO,
                delete: Len::<Char>::ZERO,
                insert: "A: ".into(),
            },
        })
        .update
        .expect("a delta");
    let db = peer
        .handle_command(ToileCommand::EditNotes {
            frame: copy_frame.clone(),
            base: "open on the budget".into(),
            delta: TextDelta {
                at: Pos::<Char>::new(18),
                delete: Len::<Char>::ZERO,
                insert: " (B)".into(),
            },
        })
        .update
        .expect("a delta");
    peer.apply_remote(&da);
    st.apply_remote(&db);
    let merged = st.notes(&copy_frame).unwrap_or_default();
    assert_eq!(
        merged,
        peer.notes(&copy_frame).unwrap_or_default(),
        "the notes diverged"
    );
    assert!(
        merged.contains("A: ") && merged.contains("(B)"),
        "a rival container dropped one side: {merged:?}"
    );

    // And the copy takes an element, as any frame can.
    let rect = create_rect(&mut st, Point::new(2510.0, 510.0), Size::new(10.0, 10.0));
    let out = st.handle_command(ToileCommand::SetFrameChildren {
        frame: pasted[0].clone(),
        add: vec![rect.clone()],
        remove: Vec::new(),
    });
    assert!(
        out.update.is_some(),
        "the add was refused: {:?}",
        out.display
    );
}

/// `TOILE-165`: an arrow goes dangling when a peer deletes its endpoint
/// concurrently. The deleting peer never saw the arrow, so nothing cleaned it
/// up, and it stops being painted on every board. The announcement is what a
/// surface has to say the document still holds it.
#[test]
fn an_arrow_stranded_by_a_peer_is_announced() {
    let mut a = ToileState::new();
    let x = create_rect(&mut a, Point::ZERO, Size::new(10.0, 10.0));
    let y = create_rect(&mut a, Point::new(100.0, 0.0), Size::new(10.0, 10.0));
    let mut b = ToileState::new();
    b.apply_remote_snapshot(&a.export_snapshot());

    // Concurrent: B joins the two, A deletes one of them.
    let db = b
        .handle_command(ToileCommand::CreateConnector {
            from: x.clone(),
            from_anch: Anchor::Right,
            to: y.clone(),
            to_anch: Anchor::Left,
            path_type: PathType::Straight,
            arrows: EndCaps {
                start: crate::message::Cap::Plain,
                end: crate::message::Cap::Arrow,
            },
        })
        .update
        .expect("the arrow broadcasts a delta");
    let da = a
        .handle_command(ToileCommand::DeleteElements { ids: vec![y] })
        .update
        .expect("the delete broadcasts a delta");

    let events = b.apply_remote(&da);
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, ToileEvent::DanglingConnector(_)))
            .count(),
        1,
        "the stranded arrow was not announced: {events:?}"
    );

    // The peer that deleted sees it too, once the arrow reaches it.
    assert_eq!(
        a.apply_remote(&db)
            .iter()
            .filter(|e| matches!(e, ToileEvent::DanglingConnector(_)))
            .count(),
        1
    );

    // A later delta that strands nothing announces nothing, so the notice does
    // not repeat for as long as the arrow stays dangling.
    let da = a
        .handle_command(ToileCommand::MoveElements {
            ids: vec![x],
            delta: Vec2::new(5.0, 5.0),
        })
        .update
        .expect("a delta");
    assert!(
        !b.apply_remote(&da)
            .iter()
            .any(|e| matches!(e, ToileEvent::DanglingConnector(_)))
    );
}

#[test]
fn paste_keeps_fully_copied_connector_drops_half_copied() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(100.0, 0.0), Size::new(10.0, 10.0));
    st.handle_command(ToileCommand::CreateConnector {
        from: a.clone(),
        from_anch: Anchor::Right,
        to: b.clone(),
        to_anch: Anchor::Left,
        path_type: PathType::Straight,
        arrows: EndCaps {
            start: crate::message::Cap::Plain,
            end: crate::message::Cap::Arrow,
        },
    });
    assert_eq!(connector_count(&st), 1);

    // Copying only one endpoint's element drops the connector (it would dangle).
    let half = clip_of(&st.handle_command(ToileCommand::CopyElements {
        ids: vec![a.clone()],
        ticket: None,
    }));
    assert!(half.connectors.is_empty());
    st.handle_command(ToileCommand::PasteElements {
        payload: half,
        at: Point::new(0.0, 200.0),
    });
    assert_eq!(connector_count(&st), 1, "no new connector from a half copy");

    // Copying both endpoints carries the connector, re-minted onto fresh ids.
    let both = clip_of(&st.handle_command(ToileCommand::CopyElements {
        ids: vec![a, b],
        ticket: None,
    }));
    assert_eq!(both.connectors.len(), 1);
    st.handle_command(ToileCommand::PasteElements {
        payload: both,
        at: Point::new(0.0, 400.0),
    });
    assert_eq!(
        connector_count(&st),
        2,
        "the copied connector is reproduced"
    );
}

/// The elements a copy and a paste of `ids` create, in paint order.
fn copy_paste(st: &mut ToileState, ids: Vec<Id<Element>>) -> Vec<Id<Element>> {
    let payload = clip_of(&st.handle_command(ToileCommand::CopyElements { ids, ticket: None }));
    created_ids(&st.handle_command(ToileCommand::PasteElements {
        payload,
        at: Point::new(1000.0, 1000.0),
    }))
}

/// `TOILE-132`: a copied frame carries its members, and one selected beside
/// its frame is copied once.
#[test]
fn a_copied_frame_carries_its_members_once() {
    let mut st = ToileState::new();
    let frame = create_frame(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    let inside = create_rect(&mut st, Point::new(10.0, 10.0), Size::new(20.0, 20.0));
    st.handle_command(ToileCommand::SetFrameChildren {
        frame: frame.clone(),
        add: vec![inside.clone()],
        remove: Vec::new(),
    });
    for ids in [vec![frame.clone()], vec![frame.clone(), inside.clone()]] {
        let copy = copy_paste(&mut st, ids);
        let [new_frame, new_inside] = &copy[..] else {
            panic!("the frame and its member: {copy:?}");
        };
        assert_eq!(
            st.membership_of(new_frame),
            std::slice::from_ref(new_inside)
        );
    }
    assert_eq!(st.membership_of(&frame), [inside]);
}

/// `TOILE-071`: a pasted group binds its own copies, and the source group
/// keeps its own members.
#[test]
fn a_pasted_group_binds_its_own_copies() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(20.0, 0.0), Size::new(10.0, 10.0));
    let g = created_id(&st.handle_command(ToileCommand::GroupElements {
        ids: vec![a.clone(), b.clone()],
    }));
    let pasted = copy_paste(&mut st, vec![g.clone()]);
    assert_eq!(pasted.len(), 3);
    let groups: Vec<&Id<Element>> = pasted
        .iter()
        .filter(|id| !st.membership_of(id).is_empty())
        .collect();
    let [group] = groups[..] else {
        panic!("one pasted group: {groups:?}");
    };
    let mut members = st.membership_of(group);
    members.sort();
    let mut copies: Vec<Id<Element>> = pasted.iter().filter(|id| *id != group).cloned().collect();
    copies.sort();
    assert_eq!(members, copies, "bound to the copies");
    assert_eq!(st.membership_of(&g), [a, b], "the source keeps its members");
}

/// `TOILE-136`: a pasted arrow joins the copies of its two ends, never the
/// elements that were copied.
#[test]
fn a_pasted_arrow_joins_the_copies() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(100.0, 0.0), Size::new(10.0, 10.0));
    st.handle_command(ToileCommand::CreateConnector {
        from: a.clone(),
        from_anch: Anchor::Right,
        to: b.clone(),
        to_anch: Anchor::Left,
        path_type: PathType::Straight,
        arrows: EndCaps {
            start: crate::message::Cap::Plain,
            end: crate::message::Cap::Arrow,
        },
    });
    let before = st.connector_ids();
    let pasted = copy_paste(&mut st, vec![a, b]);
    let fresh: Vec<Id<Connector>> = st
        .connector_ids()
        .into_iter()
        .filter(|c| !before.contains(c))
        .collect();
    let [arrow] = &fresh[..] else {
        panic!("one pasted arrow: {fresh:?}");
    };
    let joined = st.connector_of(arrow).expect("the arrow is stored");
    assert_eq!(
        [joined.from, joined.to],
        [pasted[0].clone(), pasted[1].clone()]
    );
}

/// `TOILE-140`: a paste of an empty payload writes nothing and reaches
/// nobody.
#[test]
fn an_empty_paste_writes_nothing() {
    let mut st = ToileState::new();
    create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let payload = clip_of(&st.handle_command(ToileCommand::CopyElements {
        ids: Vec::new(),
        ticket: None,
    }));
    assert!(payload.elements.is_empty());
    let history = st.history();
    let out = st.handle_command(ToileCommand::PasteElements {
        payload,
        at: Point::new(50.0, 50.0),
    });
    assert!(out.update.is_none(), "no delta leaves");
    assert!(created_ids(&out).is_empty());
    assert_eq!(st.history(), history, "and nothing is written");
    assert_eq!(st.element_count(), Count::<Elements>::new(1));
}

#[test]
fn duplicate_a_group_is_one_undo_item() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(20.0, 0.0), Size::new(10.0, 10.0));
    let g = created_id(&st.handle_command(ToileCommand::GroupElements { ids: vec![a, b] }));
    assert_eq!(st.element_count(), Count::<Elements>::new(3));

    // Duplicating the group re-mints the group and both members (subtree copy).
    st.handle_command(ToileCommand::DuplicateElements {
        ids: vec![g],
        delta: Vec2::new(200.0, 0.0),
    });
    assert_eq!(st.element_count(), Count::<Elements>::new(6));

    // The whole duplicate collapses under a single undo.
    st.handle_command(ToileCommand::Undo);
    assert_eq!(st.element_count(), Count::<Elements>::new(3));
}

#[test]
fn clipboard_payload_postcard_roundtrips() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(90.0, 90.0), Size::new(10.0, 10.0));
    st.handle_command(ToileCommand::GroupElements {
        ids: vec![a.clone(), b.clone()],
    });
    let payload = clip_of(&st.handle_command(ToileCommand::CopyElements {
        ids: vec![a, b],
        ticket: None,
    }));

    let bytes = postcard::to_allocvec(&payload).expect("serialize");
    let back: crate::logic::command::ClipboardPayload =
        postcard::from_bytes(&bytes).expect("deserialize");
    assert_eq!(back, payload, "clipboard payload must round-trip");
}

#[test]
fn paste_reproduces_selection_on_a_separate_board() {
    // Cross-board portability (DoD): copy from one board, paste into a fresh
    // one, and the paste reproduces the selection.
    let mut src = ToileState::new();
    let a = create_rect(&mut src, Point::new(5.0, 5.0), Size::new(10.0, 10.0));
    let b = create_rect(&mut src, Point::new(25.0, 5.0), Size::new(10.0, 10.0));
    let payload = clip_of(&src.handle_command(ToileCommand::CopyElements {
        ids: vec![a, b],
        ticket: None,
    }));

    let mut dst = ToileState::new();
    assert_eq!(dst.element_count(), Count::<Elements>::ZERO);
    let out = dst.handle_command(ToileCommand::PasteElements {
        payload,
        at: Point::new(5.0, 5.0), // origin top-left is (5,5): zero offset
    });
    assert_eq!(dst.element_count(), Count::<Elements>::new(2));
    assert_eq!(created_ids(&out).len(), 2);
}

// -----------------------------------------------------------------------------
// Undo / redo
// -----------------------------------------------------------------------------

#[test]
fn undo_reverts_create_and_redo_restores() {
    let mut st = ToileState::new();
    let id = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    assert_eq!(st.element_count(), Count::<Elements>::new(1));

    st.handle_command(ToileCommand::Undo);
    assert_eq!(st.element_count(), Count::<Elements>::ZERO);
    assert!(st.bounds_of(&id).is_none());

    st.handle_command(ToileCommand::Redo);
    assert_eq!(st.element_count(), Count::<Elements>::new(1));
    assert_eq!(st.bounds_of(&id), Some(Rect::new(0.0, 0.0, 10.0, 10.0)));
}

/// `UNDO-002`: an undo and a redo each leave as an ordinary delta, and a
/// second peer that applies them reads the board the author reads.
#[test]
fn a_history_step_reaches_the_other_peer_as_a_delta() {
    let mut a = ToileState::new();
    let mut b = ToileState::new();
    let id = create_rect(&mut a, Point::ZERO, Size::new(10.0, 10.0));
    b.apply_remote_snapshot(&a.export_snapshot());
    assert_eq!(b.element_count(), Count::<Elements>::new(1));

    let undo = a.handle_command(ToileCommand::Undo);
    b.apply_remote(&undo.update.expect("an undo writes"));
    assert_eq!(b.element_count(), Count::<Elements>::ZERO);
    assert!(b.bounds_of(&id).is_none());

    let redo = a.handle_command(ToileCommand::Redo);
    b.apply_remote(&redo.update.expect("a redo writes"));
    assert_eq!(b.element_count(), Count::<Elements>::new(1));
    assert_eq!(b.bounds_of(&id), Some(Rect::new(0.0, 0.0, 10.0, 10.0)));
}

/// `UNDO-003` and `UNDO-008`: an undo with nothing to revert writes nothing
/// and emits no delta. This holds on a fresh board and on a board undone to
/// its start.
#[test]
fn an_undo_with_nothing_to_revert_writes_nothing() {
    let mut st = ToileState::new();
    for round in 0..2 {
        let before = st.crdt().oplog_vv();
        let out = st.handle_command(ToileCommand::Undo);
        assert!(
            out.update.is_none(),
            "round {round}: the undo emitted a delta"
        );
        assert_eq!(
            st.crdt().oplog_vv(),
            before,
            "round {round}: the undo wrote"
        );
        create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
        st.handle_command(ToileCommand::Undo);
    }
}

/// `UNDO-007`: an undo reverts this peer's own work and leaves a remote
/// peer's move in place.
#[test]
fn an_undo_leaves_a_remote_move_alone() {
    let mut a = ToileState::new();
    let mut b = ToileState::new();
    let shared = create_rect(&mut a, Point::ZERO, Size::new(10.0, 10.0));
    b.apply_remote_snapshot(&a.export_snapshot());
    let own = create_rect(&mut b, Point::new(50.0, 0.0), Size::new(10.0, 10.0));
    let moved = a.handle_command(ToileCommand::MoveElements {
        ids: vec![shared.clone()],
        delta: Vec2::new(5.0, 7.0),
    });
    b.apply_remote(&moved.update.expect("a move writes"));
    b.handle_command(ToileCommand::Undo);
    assert!(
        b.bounds_of(&own).is_none(),
        "the undo takes back B's own sticky"
    );
    assert_eq!(b.bounds_of(&shared), Some(Rect::new(5.0, 7.0, 15.0, 17.0)));
    let out = b.handle_command(ToileCommand::Undo);
    assert!(
        out.update.is_none(),
        "B has nothing more of its own to revert"
    );
    assert_eq!(b.bounds_of(&shared), Some(Rect::new(5.0, 7.0, 15.0, 17.0)));
}

/// `UNDO-012`: B moves a sticky, A deletes it, and B's undo of the move
/// brings back no sticky. The element map is gone, so the undo writes into
/// nothing.
#[test]
fn an_undo_leaves_an_element_a_peer_deleted_deleted() {
    let mut a = ToileState::new();
    let mut b = ToileState::new();
    let shared = create_rect(&mut a, Point::ZERO, Size::new(10.0, 10.0));
    b.apply_remote_snapshot(&a.export_snapshot());
    let moved = b.handle_command(ToileCommand::MoveElements {
        ids: vec![shared.clone()],
        delta: Vec2::new(5.0, 7.0),
    });
    a.apply_remote(&moved.update.expect("a move writes"));
    let deleted = a.handle_command(ToileCommand::DeleteElements {
        ids: vec![shared.clone()],
    });
    b.apply_remote(&deleted.update.expect("a delete writes"));
    assert!(b.bounds_of(&shared).is_none());
    b.handle_command(ToileCommand::Undo);
    assert!(
        b.bounds_of(&shared).is_none(),
        "the undo raised the sticky a peer deleted"
    );
}

#[test]
fn undo_reverts_group_as_one_item() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(20.0, 0.0), Size::new(10.0, 10.0));
    st.handle_command(ToileCommand::GroupElements {
        ids: vec![a.clone(), b.clone()],
    });
    assert_eq!(st.element_count(), Count::<Elements>::new(3));
    // A single undo drops the whole group, leaving the two members intact.
    st.handle_command(ToileCommand::Undo);
    assert_eq!(st.element_count(), Count::<Elements>::new(2));
    assert_eq!(st.layer_order(), &[NodeId::Element(a), NodeId::Element(b)]);
}

// -----------------------------------------------------------------------------
// Transforms, connectors, viewport
// -----------------------------------------------------------------------------

fn connect(st: &mut ToileState, from: Id<Element>, to: Id<Element>) -> Id<Connector> {
    st.handle_command(ToileCommand::CreateConnector {
        from,
        from_anch: Anchor::Right,
        to,
        to_anch: Anchor::Left,
        path_type: PathType::Straight,
        arrows: EndCaps {
            start: crate::message::Cap::Plain,
            end: crate::message::Cap::Arrow,
        },
    });
    st.connector_ids()
        .pop()
        .expect("a connector must have been created")
}

fn connector_node_count(st: &ToileState) -> usize {
    st.debug_viewport()
        .nodes
        .iter()
        .filter(|n| matches!(n, DisplayNode::Connector(_)))
        .count()
}

#[test]
fn rotate_expands_the_aabb() {
    let mut st = ToileState::new();
    // A 100x50 rect rotated 90 deg about its center (50,25) spans 50x100, so its
    // rotation-expanded AABB is (25,-25)..(75,75) -- the invariant.
    let id = create_rect(&mut st, Point::ZERO, Size::new(100.0, 50.0));
    st.handle_command(ToileCommand::RotateElement {
        id: id.clone(),
        radians: ambre_core::Radians::new(std::f64::consts::FRAC_PI_2),
    });
    let b = st.bounds_of(&id).expect("bounds");
    assert!((b.x0 - 25.0).abs() < 1e-6, "x0 = {}", b.x0);
    assert!((b.y0 + 25.0).abs() < 1e-6, "y0 = {}", b.y0);
    assert!((b.x1 - 75.0).abs() < 1e-6, "x1 = {}", b.x1);
    assert!((b.y1 - 75.0).abs() < 1e-6, "y1 = {}", b.y1);
}

#[test]
fn resize_updates_bounds() {
    let mut st = ToileState::new();
    let id = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    st.handle_command(ToileCommand::ResizeElement {
        id: id.clone(),
        new: Rect::new(5.0, 5.0, 45.0, 25.0),
    });
    assert_eq!(st.bounds_of(&id), Some(Rect::new(5.0, 5.0, 45.0, 25.0)));
}

/// `TOILE-285`: re-aiming an arrow at an element the board holds announces no
/// dangling arrow.
#[test]
fn retarget_rebinds_endpoint_without_dangling() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(100.0, 0.0), Size::new(10.0, 10.0));
    let c = create_rect(&mut st, Point::new(200.0, 0.0), Size::new(10.0, 10.0));
    let conn = connect(&mut st, a, b);
    let out = st.handle_command(ToileCommand::RetargetConnector {
        id: conn,
        endpoint: End::To,
        to: c,
        anch: Anchor::Left,
    });
    assert!(
        !out.display
            .iter()
            .any(|e| matches!(e, ToileEvent::DanglingConnector(_))),
        "retarget to a live element must not dangle"
    );
    // Still routes (both endpoints present), so it paints.
    assert_eq!(connector_node_count(&st), 1);
}

#[test]
fn retarget_to_missing_element_reports_dangling() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(100.0, 0.0), Size::new(10.0, 10.0));
    let conn = connect(&mut st, a, b);
    let out = st.handle_command(ToileCommand::RetargetConnector {
        id: conn.clone(),
        endpoint: End::To,
        to: Id::<Element>::from_text("ffff_0000".to_owned()), // never minted
        anch: Anchor::Left,
    });
    assert!(
        out.display
            .iter()
            .any(|e| matches!(e, ToileEvent::DanglingConnector(c) if *c == conn)),
        "retarget to a missing element must surface DanglingConnector"
    );
    // A dangling connector routes to None, and the paint set drops it.
    assert_eq!(connector_node_count(&st), 0);
}

#[test]
fn deleting_an_endpoint_makes_the_connector_dangle() {
    // an endpoint deletion leaves the connector unroutable. Derivation skips it
    // (route -> None) and never corrupts state.
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(100.0, 0.0), Size::new(10.0, 10.0));
    let c = create_rect(&mut st, Point::new(200.0, 0.0), Size::new(10.0, 10.0));
    // c is not an endpoint, so deleting a does not GC this connector locally.
    let _conn = connect(&mut st, b.clone(), c);
    assert_eq!(connector_node_count(&st), 1);
    // Delete an unrelated element first to keep the connector alive, then delete
    // one of its endpoints and confirm it drops from the paint set.
    st.handle_command(ToileCommand::DeleteElements { ids: vec![a] });
    assert_eq!(connector_node_count(&st), 1);
    st.handle_command(ToileCommand::DeleteElements { ids: vec![b] });
    assert_eq!(connector_node_count(&st), 0);
}

#[test]
fn viewport_culls_offscreen_nodes() {
    // derivation only emits the visible set. Default viewport spans
    // roughly (-640,-400)..(640,400), so derivation culls a node at (5000,5000).
    let mut st = ToileState::new();
    let near = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let _far = create_rect(&mut st, Point::new(5000.0, 5000.0), Size::new(10.0, 10.0));
    let painted: Vec<Id<Element>> = st
        .debug_viewport()
        .nodes
        .iter()
        .filter_map(|n| match n {
            DisplayNode::Element(e) => Some(e.id.clone()),
            DisplayNode::Connector(_) => None,
        })
        .collect();
    assert_eq!(painted, vec![near], "only the on-screen node is painted");
}

/// The arrows a derivation answers, by id.
fn painted_arrows(st: &ToileState) -> Vec<Id<Connector>> {
    st.debug_viewport()
        .nodes
        .iter()
        .filter_map(|n| match n {
            DisplayNode::Connector(c) => Some(c.id.clone()),
            DisplayNode::Element(_) => None,
        })
        .collect()
}

/// The two points the only painted arrow of the board joins.
fn painted_ends(st: &ToileState) -> (Point, Point) {
    use kurbo::ParamCurve as _;
    let view = st.debug_viewport();
    let path = view
        .nodes
        .iter()
        .find_map(|n| match n {
            DisplayNode::Connector(c) => Some(&c.path),
            DisplayNode::Element(_) => None,
        })
        .expect("an arrow is painted");
    let sides: Vec<_> = path.segments().collect();
    (sides[0].start(), sides[sides.len() - 1].end())
}

/// `TOILE-370`: an arrow ends on the outline of a slanted shape at its birth,
/// after a resize and after a turn. An undo, a redo, a turn back and a move
/// of the shape keep it there.
#[test]
fn an_arrow_ends_on_the_outline_after_every_edit() {
    let mut st = ToileState::new();
    let shape = |st: &mut ToileState, x: f64, kind| {
        created_id(&st.handle_command(ToileCommand::CreateElement {
            kind: ElementKind::Shape(kind),
            at: Point::new(x, 0.0),
            size: Size::new(100.0, 100.0),
            content: InitContent::None,
            fill: None,
            correlate: None,
        }))
    };
    let from = shape(&mut st, 0.0, ShapeKind::Flow(FlowShape::Parallelogram));
    let to = shape(&mut st, 300.0, ShapeKind::Triangle);
    connect(&mut st, from.clone(), to.clone());
    let near = |st: &ToileState, start: (f64, f64), end: (f64, f64), when: &str| {
        let (a, b) = painted_ends(st);
        assert!(a.distance(start.into()) < 1e-6, "{when}: starts at {a:?}");
        assert!(b.distance(end.into()) < 1e-6, "{when}: ends at {b:?}");
    };
    near(&st, (91.0, 50.0), (325.0, 50.0), "birth");
    st.handle_command(ToileCommand::ResizeElement {
        id: to.clone(),
        new: Rect::new(300.0, 0.0, 500.0, 100.0),
    });
    near(&st, (91.0, 50.0), (350.0, 50.0), "resize");
    // On its side, its base faces left, 50 from its centre.
    st.handle_command(ToileCommand::RotateElement {
        id: to.clone(),
        radians: ambre_core::Radians::new(std::f64::consts::FRAC_PI_2),
    });
    near(&st, (91.0, 50.0), (350.0, 50.0), "turn");
    st.handle_command(ToileCommand::RotateElement {
        id: from.clone(),
        radians: ambre_core::Radians::new(std::f64::consts::FRAC_PI_2),
    });
    near(&st, (100.0, 50.0), (350.0, 50.0), "turn of the start");
    st.handle_command(ToileCommand::Undo);
    near(&st, (91.0, 50.0), (350.0, 50.0), "undo");
    st.handle_command(ToileCommand::Redo);
    near(&st, (100.0, 50.0), (350.0, 50.0), "redo");
    st.handle_command(ToileCommand::RotateElement {
        id: from.clone(),
        radians: ambre_core::Radians::ZERO,
    });
    st.handle_command(ToileCommand::MoveElements {
        ids: vec![from],
        delta: Vec2::new(0.0, 40.0),
    });
    near(&st, (91.0, 90.0), (350.0, 50.0), "turn back and move");
    assert_eq!(st.debug_caches(), rebuilt_caches(&st));
}

/// `CHROME-248`: a write of one place field changes it alone. A
/// size of zero or less, a value that is no number, a locked element and a
/// group each write nothing.
#[test]
fn a_place_write_changes_its_field_alone() {
    let v = Px::<ambre_core::Board>::new;
    let mut st = ToileState::new();
    let id = create_rect(&mut st, Point::new(10.0, 20.0), Size::new(100.0, 50.0));
    let place = |st: &mut ToileState, id: &Id<Element>, field| {
        let out = st.handle_command(ToileCommand::PlaceElement {
            id: id.clone(),
            field,
        });
        (out.update.is_some(), st.bounds_of(id).expect("a box"))
    };
    for (field, x0, y0, x1, y1) in [
        (PlaceField::X(v(-5.0)), -5.0, 20.0, 95.0, 70.0),
        (PlaceField::Y(v(0.0)), -5.0, 0.0, 95.0, 50.0),
        (PlaceField::Width(v(40.0)), -5.0, 0.0, 35.0, 50.0),
        (PlaceField::Height(v(5.0)), -5.0, 0.0, 35.0, 5.0),
    ] {
        let want = (true, Rect::new(x0, y0, x1, y1));
        assert_eq!(place(&mut st, &id, field), want, "{field:?}");
    }
    let held = st.bounds_of(&id).expect("a box");
    for field in [
        PlaceField::Width(v(0.0)),
        PlaceField::Height(v(-3.0)),
        PlaceField::X(v(f64::NAN)),
        PlaceField::Width(v(f64::INFINITY)),
        PlaceField::Rotation(ambre_core::Radians::new(f64::NAN)),
    ] {
        assert_eq!(place(&mut st, &id, field), (false, held), "{field:?}");
    }
    let turn = PlaceField::Rotation(ambre_core::Radians::new(std::f64::consts::PI));
    assert!(place(&mut st, &id, turn).0);
    let other = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    st.handle_command(ToileCommand::LockElements {
        ids: vec![other.clone()],
        lock: crate::message::LockState::Locked,
    });
    assert!(!place(&mut st, &other, PlaceField::X(v(3.0))).0);
    let third = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let grouped = st.handle_command(ToileCommand::GroupElements {
        ids: vec![id, third],
    });
    assert!(!place(&mut st, &created_id(&grouped), PlaceField::X(v(3.0))).0);
}

/// `CHROME-688`: two peers who set the width and the height of one element at
/// the same time both keep their write.
#[test]
fn concurrent_writes_of_two_place_fields_both_stand() {
    let mut a = ToileState::with_peer(ambre_core::PeerId::new(1));
    let id = create_rect(&mut a, Point::ZERO, Size::new(100.0, 80.0));
    let mut b = ToileState::with_peer(ambre_core::PeerId::new(2));
    b.apply_remote_snapshot(&a.export_snapshot());
    for (st, field) in [
        (&mut a, PlaceField::Width(Px::new(170.0))),
        (&mut b, PlaceField::Height(Px::new(130.0))),
    ] {
        st.handle_command(ToileCommand::PlaceElement {
            id: id.clone(),
            field,
        });
    }
    let (sa, sb) = (a.export_snapshot(), b.export_snapshot());
    a.apply_remote_snapshot(&sb);
    b.apply_remote_snapshot(&sa);
    let want = Some(Rect::new(0.0, 0.0, 170.0, 130.0));
    assert_eq!((a.bounds_of(&id), b.bounds_of(&id)), (want, want));
}

/// `TOILE-045`, `TOILE-207`: an arrow is culled like an element. One far
/// away is not in the answer. One whose ends are both off screen but whose
/// outline crosses the frame is, and so is a curve whose bulge alone reaches
/// it. Moving an end off screen drops the arrow at the next camera.
#[test]
fn an_arrow_off_screen_is_culled() {
    let mut st = ToileState::new();
    let far_a = create_rect(&mut st, Point::new(5000.0, 5000.0), Size::new(10.0, 10.0));
    let far_b = create_rect(&mut st, Point::new(5100.0, 5000.0), Size::new(10.0, 10.0));
    let far = connect(&mut st, far_a, far_b);
    // Both ends left and right of the default frame; the line crosses it.
    let west = create_rect(&mut st, Point::new(-3000.0, 0.0), Size::new(10.0, 10.0));
    let east = create_rect(&mut st, Point::new(3000.0, 0.0), Size::new(10.0, 10.0));
    let across = connect(&mut st, west.clone(), east);
    // Both ends above the frame and wide of it, facing down: only the bulge
    // reaches into it.
    let low_a = create_rect(&mut st, Point::new(-1500.0, -700.0), Size::new(10.0, 10.0));
    let low_b = create_rect(&mut st, Point::new(1500.0, -700.0), Size::new(10.0, 10.0));
    st.handle_command(ToileCommand::CreateConnector {
        from: low_a,
        from_anch: Anchor::Bottom,
        to: low_b,
        to_anch: Anchor::Bottom,
        path_type: PathType::Curved,
        arrows: EndCaps {
            start: crate::message::Cap::Plain,
            end: crate::message::Cap::Plain,
        },
    });
    let bulge = st.connector_ids().pop().expect("the curve exists");

    let mut seen = painted_arrows(&st);
    seen.sort();
    let mut want = vec![across.clone(), bulge];
    want.sort();
    assert_eq!(
        seen, want,
        "only the arrows that meet the frame are answered"
    );
    assert!(!seen.contains(&far));

    st.handle_command(ToileCommand::MoveElements {
        ids: vec![west.clone()],
        delta: Vec2::new(0.0, 9000.0),
    });
    assert!(
        !painted_arrows(&st).contains(&across),
        "the arrow left with its end"
    );
}

// -----------------------------------------------------------------------------
// Presentation: slide sequence CRDT + playback (`toile-presentation`)
// -----------------------------------------------------------------------------

/// The playback as `(mode, slide)`, with the slide as a bare rank.
fn played(st: &ToileState) -> (PresentMode, u32) {
    let (mode, playback) = st.playback();
    (mode, playback.active.get())
}

fn slide_changed(out: &crate::logic::command::ToileOutcome) -> Option<u32> {
    out.display.iter().find_map(|e| match e {
        ToileEvent::SlideChanged(c) => Some(c.position.index().get()),
        _ => None,
    })
}

#[test]
fn set_slide_order_produces_delta_and_is_undoable() {
    let mut st = ToileState::new();
    let a = create_slide(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    let b = create_slide(&mut st, Point::new(300.0, 0.0), Size::new(200.0, 200.0));

    let out = st.handle_command(ToileCommand::SetSlideOrder {
        order: vec![b.clone(), a.clone()],
    });
    assert!(
        out.update.is_some(),
        "the slide sequence is CRDT and must broadcast a delta"
    );
    assert_eq!(st.slide_order(), vec![b.clone(), a.clone()]);

    // The whole reorder collapses under a single undo.
    st.handle_command(ToileCommand::Undo);
    assert!(
        st.slide_order().is_empty(),
        "one undo reverts the whole slide order"
    );
}

#[test]
fn slide_order_dedups_repeated_frames() {
    let mut st = ToileState::new();
    let a = create_slide(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    let b = create_slide(&mut st, Point::new(300.0, 0.0), Size::new(200.0, 200.0));
    st.handle_command(ToileCommand::SetSlideOrder {
        order: vec![a.clone(), b.clone(), a.clone()],
    });
    // The handler drops the repeat and keeps the first occurrence.
    assert_eq!(st.slide_order(), vec![a, b]);
}

#[test]
fn set_slide_order_unchanged_writes_nothing() {
    let mut st = ToileState::new();
    let a = create_slide(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    let b = create_slide(&mut st, Point::new(300.0, 0.0), Size::new(200.0, 200.0));
    st.handle_command(ToileCommand::SetSlideOrder {
        order: vec![a.clone(), b.clone()],
    });
    let out = st.handle_command(ToileCommand::SetSlideOrder {
        order: vec![a.clone(), b.clone()],
    });
    assert!(
        out.update.is_none(),
        "writing the order already held must produce neither a commit nor a delta"
    );
    assert_eq!(st.slide_order(), vec![a, b]);
}

#[test]
fn shorter_deck_clamps_the_active_slide() {
    let mut st = ToileState::new();
    let a = create_slide(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    let b = create_slide(&mut st, Point::new(300.0, 0.0), Size::new(200.0, 200.0));
    let c = create_slide(&mut st, Point::new(600.0, 0.0), Size::new(200.0, 200.0));
    st.handle_command(ToileCommand::SetSlideOrder {
        order: vec![a.clone(), b, c],
    });
    st.handle_command(ToileCommand::GotoSlide(Pos::<Slide>::new(2)));
    assert_eq!(st.playback().1.active.get(), 2);

    st.handle_command(ToileCommand::SetSlideOrder {
        order: vec![a.clone()],
    });
    assert_eq!(
        st.playback().1.active.get(),
        0,
        "a deck shorter than the viewer's cursor clamps it to the new last slide"
    );
}

#[test]
fn deleting_a_frame_drops_its_slide() {
    let mut st = ToileState::new();
    let a = create_slide(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    let b = create_slide(&mut st, Point::new(300.0, 0.0), Size::new(200.0, 200.0));
    let c = create_slide(&mut st, Point::new(600.0, 0.0), Size::new(200.0, 200.0));
    st.handle_command(ToileCommand::SetSlideOrder {
        order: vec![a.clone(), b.clone(), c.clone()],
    });
    st.handle_command(ToileCommand::GotoSlide(Pos::<Slide>::new(2)));

    st.handle_command(ToileCommand::DeleteElements {
        ids: vec![b.clone().into()],
    });
    assert_eq!(
        st.slide_order(),
        vec![a.clone(), c.clone()],
        "the deck must hold only slides whose frame still exists"
    );
    assert_eq!(
        st.playback().1.active.get(),
        1,
        "the shortened deck clamps the viewer's cursor like any other write"
    );

    // The frame and the slide left in one write, so one undo brings both back.
    st.handle_command(ToileCommand::Undo);
    assert_eq!(st.slide_order(), vec![a, b, c]);
}

#[test]
fn deleting_an_element_seeds_no_deck() {
    let mut st = ToileState::new();
    let r = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    st.handle_command(ToileCommand::DeleteElements { ids: vec![r] });
    assert!(
        st.slide_order().is_empty(),
        "deleting an element on a board with no deck must not seed a presentation"
    );
}

#[test]
fn playback_bounds() {
    let mut st = ToileState::new();
    let a = create_slide(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    let b = create_slide(&mut st, Point::new(300.0, 0.0), Size::new(200.0, 200.0));
    let c = create_slide(&mut st, Point::new(600.0, 0.0), Size::new(200.0, 200.0));
    st.handle_command(ToileCommand::SetSlideOrder {
        order: vec![a, b, c],
    });

    // Next saturates at the last slide.
    assert_eq!(
        slide_changed(&st.handle_command(ToileCommand::NextSlide)),
        Some(1)
    );
    assert_eq!(
        slide_changed(&st.handle_command(ToileCommand::NextSlide)),
        Some(2)
    );
    assert_eq!(
        slide_changed(&st.handle_command(ToileCommand::NextSlide)),
        Some(2),
        "Next past the last slide stays put"
    );
    // Prev saturates at the first slide.
    st.handle_command(ToileCommand::PrevSlide);
    st.handle_command(ToileCommand::PrevSlide);
    assert_eq!(
        slide_changed(&st.handle_command(ToileCommand::PrevSlide)),
        Some(0),
        "Prev before the first slide stays put"
    );
    // Goto clamps to the deck length.
    assert_eq!(
        slide_changed(&st.handle_command(ToileCommand::GotoSlide(Pos::<Slide>::new(99)))),
        Some(2)
    );
}

fn slide_change(out: &crate::logic::command::ToileOutcome) -> crate::logic::command::SlideChange {
    out.display
        .iter()
        .find_map(|e| match e {
            ToileEvent::SlideChanged(c) => Some((**c).clone()),
            _ => None,
        })
        .expect("a playback command emits a SlideChanged")
}

/// `TOILE-FEAT-081`: a slide change carries both slides' snapshots and the
/// camera target.
#[test]
fn slide_change_carries_snapshots_and_fit_rect() {
    // The camera pass needs both frame snapshots + the target rect in one shot,
    // since the UI holds no board state (toile-presentation).
    let mut st = ToileState::new();
    let a = create_slide(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    let b = create_slide(&mut st, Point::new(300.0, 0.0), Size::new(200.0, 200.0));
    st.handle_command(ToileCommand::SetSlideOrder {
        order: vec![a.clone(), b.clone()],
    });

    let change = slide_change(&st.handle_command(ToileCommand::NextSlide));
    assert_eq!(change.position.index().get(), 1);
    // `from` is slide 0, `to` is slide 1, each the engine's own frame snapshot.
    let (a, b) = (Id::<Element>::from(a), Id::<Element>::from(b));
    assert_eq!(change.from, st.frame_snapshot(&a));
    assert_eq!(change.to, st.frame_snapshot(&b));
    // The fit target is the new active frame's world rect.
    assert_eq!(change.to_rect, st.element_rect(&b));
    assert_eq!(
        change.to_rect,
        Some(kurbo::Rect::new(300.0, 0.0, 500.0, 200.0))
    );
}

/// `TOILE-FEAT-081`: a slide change carries the deck length, the target frame
/// and its notes.
#[test]
fn slide_change_carries_count_frame_and_notes() {
    // The presenter overlay panel (toile-presentation) reads the deck length,
    // the active frame id and its speaker notes straight off the enriched
    // SlideChanged. The chrome holds no board state of its own.
    let mut st = ToileState::new();
    let a = create_slide(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    let b = create_slide(&mut st, Point::new(300.0, 0.0), Size::new(200.0, 200.0));
    st.handle_command(ToileCommand::SetSlideOrder {
        order: vec![a.clone(), b.clone()],
    });
    st.handle_command(ToileCommand::EditNotes {
        frame: b.clone(),
        base: String::new(),
        delta: insert_notes(0, "Talk track for slide two"),
    });

    let change = slide_change(&st.handle_command(ToileCommand::NextSlide));
    assert_eq!(
        change.position.count().get(),
        2,
        "the whole deck length drives the k / n counter"
    );
    assert_eq!(change.frame, Some(b.clone()), "the active slide's frame id");
    assert_eq!(
        change.notes, "Talk track for slide two",
        "the active slide's speaker notes seed the editor"
    );

    // Stepping back to a note-less slide reports empty notes, not the stale ones.
    let change = slide_change(&st.handle_command(ToileCommand::PrevSlide));
    assert_eq!(change.frame, Some(a));
    assert!(
        change.notes.is_empty(),
        "a note-less slide carries empty notes"
    );
}

/// `TOILE-FEAT-111`: entering presentation mode starts from an empty source
/// snapshot, so the first slide fades in.
#[test]
fn enter_present_starts_from_empty_snapshot() {
    // Entering present mode has no source frame: `from` is empty so slide 0 fades
    // in rather than tweening from a stale frame.
    let mut st = ToileState::new();
    let a = create_slide(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    st.handle_command(ToileCommand::SetSlideOrder {
        order: vec![a.clone()],
    });

    let change = slide_change(&st.handle_command(ToileCommand::EnterPresent));
    assert_eq!(change.position.index().get(), 0);
    assert!(change.from.elements.is_empty(), "no source frame on entry");
    let a = Id::<Element>::from(a);
    assert_eq!(change.to, st.frame_snapshot(&a));
    assert_eq!(change.to_rect, st.element_rect(&a));
}

#[test]
fn present_mode_toggle_is_local() {
    let mut st = ToileState::new();
    let a = create_slide(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    st.handle_command(ToileCommand::SetSlideOrder { order: vec![a] });
    st.handle_command(ToileCommand::NextSlide); // cursor is not at 0

    let out = st.handle_command(ToileCommand::EnterPresent);
    assert!(
        out.update.is_none(),
        "present mode is local, never a CRDT delta"
    );
    assert!(
        out.display
            .iter()
            .any(|e| matches!(e, ToileEvent::PresentModeChanged(PresentMode::Presenting))),
        "EnterPresent announces present mode"
    );
    assert_eq!(
        slide_changed(&out),
        Some(0),
        "EnterPresent resets to slide 0"
    );
    assert_eq!(played(&st), (PresentMode::Presenting, 0));

    let out = st.handle_command(ToileCommand::ExitPresent);
    assert!(out.update.is_none());
    assert!(
        out.display
            .iter()
            .any(|e| matches!(e, ToileEvent::PresentModeChanged(PresentMode::Editing)))
    );
    assert!(
        !st.playback().0.is_presenting(),
        "ExitPresent leaves present mode"
    );
}

/// `TOILE-FEAT-094`: leaving the presentation stops this viewer's broadcast.
/// The role is dropped, the panel hears it, and the peers get a frame that
/// names no slide.
#[test]
fn leaving_the_presentation_stops_the_broadcast() {
    let mut st = ToileState::new();
    deck_of_three(&mut st);
    st.handle_command(ToileCommand::EnterPresent);
    st.handle_command(ToileCommand::SetPresentBroadcast(Broadcast::Broadcasting));
    assert!(st.broadcast().is_on());

    let out = st.handle_command(ToileCommand::ExitPresent);
    assert!(
        !st.broadcast().is_on(),
        "the role outlived the presentation"
    );
    assert!(
        out.display
            .iter()
            .any(|e| matches!(e, ToileEvent::PresentBroadcastChanged(Broadcast::Private)))
    );
    let frame = out.ephemeral.expect("the peers hear it");
    let mut rx = ToileState::new();
    let presenter = Id::<User>::mint();
    rx.apply_ephemeral(presenter, &frame);
    assert_eq!(
        rx.peer_presence(&presenter)
            .and_then(|p| p.present_slide.map(Pos::<Slide>::get)),
        None
    );
}

/// `TOILE-FEAT-098`: each of the four paths that move the deck says so. A
/// local write, a history step, a remote delta and a deleted frame each emit
/// `DeckChanged`, which is what the open panel re-reads on.
#[test]
fn every_path_that_moves_the_deck_says_so() {
    let said = |events: &[ToileEvent]| events.iter().any(|e| matches!(e, ToileEvent::DeckChanged));
    let mut st = ToileState::new();
    let a = create_slide(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    let b = create_slide(&mut st, Point::new(300.0, 0.0), Size::new(200.0, 200.0));
    let mut peer = ToileState::new();
    peer.apply_remote_snapshot(&st.export_snapshot());

    let write = st.handle_command(ToileCommand::SetSlideOrder {
        order: vec![a.clone(), b.clone()],
    });
    assert!(said(&write.display), "a local write");
    let delta = write.update.expect("a deck write is a delta");
    assert!(said(&peer.apply_remote(&delta)), "a remote delta");

    assert!(
        said(&st.handle_command(ToileCommand::Undo).display),
        "a history step"
    );
    st.handle_command(ToileCommand::Redo);
    let deleted = st.handle_command(ToileCommand::DeleteElements {
        ids: vec![b.into()],
    });
    assert!(said(&deleted.display), "a deleted frame");
    assert_eq!(st.slide_order(), [a]);
}

#[test]
fn playback_is_not_synced() {
    // Two peers sharing a deck: A drives its own playback; B never sees it, since
    // playback carries no CRDT delta.
    let mut a = ToileState::new();
    let mut b = ToileState::new();
    let f0 = create_slide(&mut a, Point::ZERO, Size::new(200.0, 200.0));
    let f1 = create_slide(&mut a, Point::new(300.0, 0.0), Size::new(200.0, 200.0));
    a.handle_command(ToileCommand::SetSlideOrder {
        order: vec![f0, f1],
    });
    // Bring B fully up to date (frames + sequence) so it shares the deck.
    b.apply_remote_snapshot(&a.export_snapshot());
    assert_eq!(a.slide_order(), b.slide_order(), "the sequence is shared");

    // A enters present mode and steps forward; neither produces a delta to relay.
    assert!(
        a.handle_command(ToileCommand::EnterPresent)
            .update
            .is_none()
    );
    assert!(a.handle_command(ToileCommand::NextSlide).update.is_none());
    assert_eq!(played(&a), (PresentMode::Presenting, 1));
    assert_eq!(
        played(&b),
        (PresentMode::Editing, 0),
        "B's playback is untouched by A's presentation"
    );
}

// -----------------------------------------------------------------------------
// Follow presenter: ephemeral slide broadcast (`toile-presentation`)
// -----------------------------------------------------------------------------

/// Decode a broadcast slide index out of an outcome's ephemeral, if any.
fn broadcast_slide(out: &crate::logic::command::ToileOutcome) -> Option<u32> {
    let bytes = out.ephemeral.as_ref()?;
    let p: PresencePayload =
        postcard::from_bytes(bytes.as_bytes()).expect("decodable presence sample");
    p.present_slide.map(Pos::<Slide>::get)
}

/// A three-frame deck shared by the follow-presenter tests.
fn deck_of_three(st: &mut ToileState) {
    let a = create_slide(st, Point::ZERO, Size::new(200.0, 200.0));
    let b = create_slide(st, Point::new(300.0, 0.0), Size::new(200.0, 200.0));
    let c = create_slide(st, Point::new(600.0, 0.0), Size::new(200.0, 200.0));
    st.handle_command(ToileCommand::SetSlideOrder {
        order: vec![a, b, c],
    });
}

/// `TOILE-029`: two peers building a deck at the same moment write into one
/// list. The order lives in a root container, whose identity is its name, so
/// neither peer creates it and neither side's slides are dropped.
#[test]
fn concurrent_first_decks_converge_on_one_list() {
    let mut a = ToileState::new();
    let mut b = ToileState::new();
    let f1 = create_slide(&mut a, Point::ZERO, Size::new(200.0, 200.0));
    let f2 = create_slide(&mut a, Point::new(300.0, 0.0), Size::new(200.0, 200.0));
    // B takes the board, frames and all, before either peer has a deck.
    b.apply_remote_snapshot(&a.export_snapshot());
    assert!(a.slide_order().is_empty() && b.slide_order().is_empty());

    // Each peer builds a deck, neither having seen the other's.
    let da = a
        .handle_command(ToileCommand::SetSlideOrder {
            order: vec![f1.clone()],
        })
        .update
        .expect("A's deck broadcasts a delta");
    let db = b
        .handle_command(ToileCommand::SetSlideOrder {
            order: vec![f2.clone()],
        })
        .update
        .expect("B's deck broadcasts a delta");
    b.apply_remote(&da);
    a.apply_remote(&db);

    let merged = a.slide_order();
    assert_eq!(merged, b.slide_order(), "the two decks diverged");
    assert!(
        merged.contains(&f1) && merged.contains(&f2),
        "a rival list dropped one peer's slides, got {merged:?}"
    );
}

#[test]
fn broadcast_sample_carries_active_slide() {
    // While broadcasting, a navigation additionally emits an ephemeral
    // carrying the new active index -- and never a CRDT delta.
    let mut st = ToileState::new();
    deck_of_three(&mut st);
    st.handle_command(ToileCommand::SetPresentBroadcast(Broadcast::Broadcasting));

    let out = st.handle_command(ToileCommand::NextSlide);
    assert_eq!(slide_changed(&out), Some(1), "the local view still glides");
    assert_eq!(
        broadcast_slide(&out),
        Some(1),
        "the ephemeral carries the new active index"
    );
    assert!(out.update.is_none(), "playback is never a CRDT delta");
}

#[test]
fn no_broadcast_sample_when_not_broadcasting() {
    // With broadcasting off, navigation stays purely local: no ephemeral.
    let mut st = ToileState::new();
    deck_of_three(&mut st);
    let out = st.handle_command(ToileCommand::NextSlide);
    assert_eq!(slide_changed(&out), Some(1));
    assert!(
        out.ephemeral.is_none(),
        "no broadcast frame while broadcasting is off"
    );
}

/// `TOILE-FEAT-028`: a transition lasts what the deck configures, not a
/// constant of the render thread. The length rides the slide event, because
/// the UI thread holds no board data.
#[test]
fn a_transition_lasts_what_the_deck_configures() {
    let mut st = ToileState::new();
    deck_of_three(&mut st);
    let out = st.handle_command(ToileCommand::NextSlide);
    assert_eq!(
        slide_change(&out).transition,
        std::time::Duration::from_millis(300),
        "a board nobody configured carries the default"
    );

    st.set_transition_ms_for_test(900.0);
    let out = st.handle_command(ToileCommand::PrevSlide);
    assert_eq!(
        slide_change(&out).transition,
        std::time::Duration::from_millis(900)
    );

    // A register holding something else, or a length nothing could play, reads
    // as the default rather than freezing or skipping every slide change.
    st.set_transition_ms_for_test(-1.0);
    let out = st.handle_command(ToileCommand::NextSlide);
    assert_eq!(
        slide_change(&out).transition,
        std::time::Duration::from_millis(300)
    );
}

/// `TOILE-UI-316`: a peer writing into the note on screen reaches this
/// viewer's panel. The editor is seeded by the slide event alone, so without
/// the event the writing stays invisible until the slide changes.
#[test]
fn a_peers_note_edit_reaches_the_slide_on_screen() {
    let mut a = ToileState::new();
    let frame = create_slide(&mut a, Point::ZERO, Size::new(200.0, 200.0));
    a.handle_command(ToileCommand::SetSlideOrder {
        order: vec![frame.clone()],
    });
    let mut b = ToileState::new();
    b.apply_remote_snapshot(&a.export_snapshot());
    b.handle_command(ToileCommand::EnterPresent);

    let delta = a
        .handle_command(ToileCommand::EditNotes {
            frame: frame.clone(),
            base: String::new(),
            delta: TextDelta {
                at: Pos::<Char>::ZERO,
                delete: Len::<Char>::ZERO,
                insert: "open on the budget".into(),
            },
        })
        .update
        .expect("the note broadcasts a delta");

    let events = b.apply_remote(&delta);
    let reported = events.iter().find_map(|e| match e {
        ToileEvent::NotesChanged { frame, notes } => Some((frame.clone(), notes.clone())),
        _ => None,
    });
    assert_eq!(
        reported,
        Some((frame, "open on the budget".to_owned())),
        "the note on screen moved and the panel was not told"
    );

    // A remote change that leaves the note alone says nothing.
    let other = create_rect(&mut a, Point::new(900.0, 0.0), Size::new(10.0, 10.0));
    let _ = other;
    let delta = a.export_snapshot();
    assert!(
        !b.apply_remote_snapshot(&delta)
            .iter()
            .any(|e| matches!(e, ToileEvent::NotesChanged { .. }))
    );
}

/// `TOILE-UI-491`: watching a frame answers with its notes, and a peer's
/// write to them reaches the panel outside the show. Watching an element that
/// is no frame answers nothing.
#[test]
fn a_watched_frame_answers_its_notes_and_a_peers_write() {
    let mut a = ToileState::new();
    let frame = create_slide(&mut a, Point::ZERO, Size::new(200.0, 200.0));
    a.handle_command(ToileCommand::EditNotes {
        frame: frame.clone(),
        base: String::new(),
        delta: TextDelta {
            at: Pos::<Char>::ZERO,
            delete: Len::<Char>::ZERO,
            insert: "say why".into(),
        },
    });
    let mut b = ToileState::new();
    b.apply_remote_snapshot(&a.export_snapshot());
    let element = Id::<Element>::from(frame.clone());
    let told = |events: &[ToileEvent]| {
        events.iter().find_map(|e| match e {
            ToileEvent::NotesChanged { frame, notes } => Some((frame.clone(), notes.clone())),
            _ => None,
        })
    };
    let out = b.handle_command(ToileCommand::WatchNotes(Some(element)));
    assert!(out.update.is_none(), "watching writes nothing");
    assert_eq!(
        told(&out.display),
        Some((frame.clone(), "say why".to_owned()))
    );

    let delta = a
        .handle_command(ToileCommand::EditNotes {
            frame: frame.clone(),
            base: "say why".into(),
            delta: TextDelta {
                at: Pos::<Char>::new(7),
                delete: Len::<Char>::ZERO,
                insert: " twice".into(),
            },
        })
        .update
        .expect("the note broadcasts a delta");
    assert_eq!(
        told(&b.apply_remote(&delta)),
        Some((frame, "say why twice".to_owned())),
        "the watched note moved and the panel was not told"
    );

    let rect = create_rect(&mut b, Point::new(900.0, 0.0), Size::new(10.0, 10.0));
    let out = b.handle_command(ToileCommand::WatchNotes(Some(rect)));
    assert_eq!(told(&out.display), None, "a rectangle carries no notes");
}

/// `TOILE-UI-315`: a viewer that stops broadcasting says so on the wire. The
/// peers read the whole live set. A sample naming no slide is what drops this
/// viewer from the presenters the panel offers to follow.
#[test]
fn stopping_a_broadcast_sends_a_sample_naming_no_slide() {
    let mut st = ToileState::new();
    deck_of_three(&mut st);
    st.handle_command(ToileCommand::SetPresentBroadcast(Broadcast::Broadcasting));

    let frame = st
        .handle_command(ToileCommand::SetPresentBroadcast(Broadcast::Private))
        .ephemeral
        .expect("stopping broadcasts one last frame");
    let mut rx = ToileState::new();
    let presenter = Id::<User>::mint();
    rx.apply_ephemeral(presenter, &frame);
    assert_eq!(
        rx.peer_presence(&presenter)
            .and_then(|p| p.present_slide.map(Pos::<Slide>::get)),
        None,
        "the peer is still offered as a presenter"
    );

    // A viewer that was not broadcasting says nothing.
    assert!(
        st.handle_command(ToileCommand::SetPresentBroadcast(Broadcast::Private))
            .ephemeral
            .is_none()
    );
}

#[test]
fn follower_adopts_presenter_slide() {
    // A follower adopts the presenter's broadcast slide (gliding via SlideChanged)
    // without touching the CRDT or its history.
    let mut presenter = ToileState::new();
    deck_of_three(&mut presenter);
    presenter.handle_command(ToileCommand::SetPresentBroadcast(Broadcast::Broadcasting));
    let frame = presenter
        .handle_command(ToileCommand::GotoSlide(Pos::<Slide>::new(2)))
        .ephemeral
        .expect("broadcast frame");

    let mut rx = ToileState::new();
    rx.apply_remote_snapshot(&presenter.export_snapshot());
    let alice = Id::<User>::mint();
    rx.handle_command(ToileCommand::FollowPresenter(Some(alice)));

    let before = rx.export_snapshot();
    let events = rx.apply_ephemeral(alice, &frame);
    assert_eq!(
        rx.playback().1.active.get(),
        2,
        "the follower adopted slide 2"
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, ToileEvent::SlideChanged(c) if c.position.index().get() == 2)),
        "adoption emits a SlideChanged so the camera glides"
    );
    assert_eq!(
        rx.export_snapshot(),
        before,
        "adoption never mutates history"
    );
}

#[test]
fn non_follower_ignores_broadcast() {
    // Not following anyone: a broadcast sample updates presence but never moves us.
    let mut presenter = ToileState::new();
    deck_of_three(&mut presenter);
    presenter.handle_command(ToileCommand::SetPresentBroadcast(Broadcast::Broadcasting));
    let frame = presenter
        .handle_command(ToileCommand::GotoSlide(Pos::<Slide>::new(2)))
        .ephemeral
        .expect("broadcast frame");

    let mut rx = ToileState::new();
    rx.apply_remote_snapshot(&presenter.export_snapshot());
    let events = rx.apply_ephemeral(Id::<User>::mint(), &frame);
    assert_eq!(
        rx.playback().1.active.get(),
        0,
        "a non-follower does not move"
    );
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, ToileEvent::SlideChanged(_))),
        "no glide when not following"
    );
}

#[test]
fn following_other_peer_ignores_broadcast() {
    // Following B, the board ignores a frame from A (identity is the canonical
    // Id<User>).
    let mut presenter = ToileState::new();
    deck_of_three(&mut presenter);
    presenter.handle_command(ToileCommand::SetPresentBroadcast(Broadcast::Broadcasting));
    let frame = presenter
        .handle_command(ToileCommand::GotoSlide(Pos::<Slide>::new(2)))
        .ephemeral
        .expect("broadcast frame");

    let mut rx = ToileState::new();
    rx.apply_remote_snapshot(&presenter.export_snapshot());
    let bob = Id::<User>::mint();
    rx.handle_command(ToileCommand::FollowPresenter(Some(bob)));
    let alice = Id::<User>::mint();
    rx.apply_ephemeral(alice, &frame);
    assert_eq!(
        rx.playback().1.active.get(),
        0,
        "a frame from a non-followed peer never moves us"
    );
}

#[test]
fn adopted_slide_is_clamped_to_deck() {
    // A broadcast index past the deck end clamps to the last slide.
    let mut rx = ToileState::new();
    deck_of_three(&mut rx); // three slides -> last index 2
    let alice = Id::<User>::mint();
    rx.handle_command(ToileCommand::FollowPresenter(Some(alice)));
    let frame = postcard::to_allocvec(&PresencePayload {
        present_slide: Some(Pos::<Slide>::new(99)),
        ..Default::default()
    })
    .unwrap();
    rx.apply_ephemeral(alice, &frame.into());
    assert_eq!(
        rx.playback().1.active.get(),
        2,
        "an out-of-range index clamps to len - 1"
    );
}

#[test]
fn manual_nav_breaks_follow() {
    // A manual navigation takes control: it clears the follow and says so.
    let mut st = ToileState::new();
    deck_of_three(&mut st);
    let alice = Id::<User>::mint();
    st.handle_command(ToileCommand::FollowPresenter(Some(alice)));
    assert_eq!(st.following(), Some(alice));

    let out = st.handle_command(ToileCommand::NextSlide);
    assert!(st.following().is_none(), "manual nav takes control");
    assert!(
        out.display
            .iter()
            .any(|e| matches!(e, ToileEvent::FollowingChanged(None))),
        "clearing the follow is announced to the UI"
    );
    assert_eq!(slide_changed(&out), Some(1), "the navigation still happens");
}

#[test]
fn follow_snaps_to_last_known_slide() {
    // Following a peer whose broadcast slide is already known snaps at once.
    let mut rx = ToileState::new();
    deck_of_three(&mut rx);
    let alice = Id::<User>::mint();
    // Store a broadcast frame from alice before following her.
    let frame = postcard::to_allocvec(&PresencePayload {
        present_slide: Some(Pos::<Slide>::new(2)),
        ..Default::default()
    })
    .unwrap();
    rx.apply_ephemeral(alice, &frame.into());
    assert_eq!(
        rx.playback().1.active.get(),
        0,
        "no adoption before following"
    );

    let out = rx.handle_command(ToileCommand::FollowPresenter(Some(alice)));
    assert_eq!(
        rx.playback().1.active.get(),
        2,
        "following snaps to the last known slide"
    );
    assert_eq!(
        slide_changed(&out),
        Some(2),
        "the snap glides via SlideChanged"
    );
}

#[test]
fn present_broadcast_toggle_is_local() {
    // Toggling broadcast is a local role: a CRDT delta is never produced.
    let mut st = ToileState::new();
    deck_of_three(&mut st);
    let out = st.handle_command(ToileCommand::SetPresentBroadcast(Broadcast::Broadcasting));
    assert!(out.update.is_none(), "the broadcast toggle is never CRDT");
    assert!(
        out.display.iter().any(|e| matches!(
            e,
            ToileEvent::PresentBroadcastChanged(Broadcast::Broadcasting)
        )),
        "the toggle is announced to the UI"
    );
    assert!(st.broadcast().is_on());
}

#[test]
fn follow_state_is_not_synced() {
    // Follow / broadcast toggles never produce a CRDT delta, and one peer's
    // toggles never touch another peer's playback (mirrors playback_is_not_synced).
    let mut a = ToileState::new();
    let mut b = ToileState::new();
    deck_of_three(&mut a);
    b.apply_remote_snapshot(&a.export_snapshot());

    let alice = Id::<User>::mint();
    assert!(
        a.handle_command(ToileCommand::FollowPresenter(Some(alice)))
            .update
            .is_none()
    );
    assert!(
        a.handle_command(ToileCommand::SetPresentBroadcast(Broadcast::Broadcasting))
            .update
            .is_none()
    );
    assert_eq!(
        played(&b),
        (PresentMode::Editing, 0),
        "B's playback is untouched by A's follow / broadcast toggles"
    );
}

// -----------------------------------------------------------------------------
// Speaker notes (toile-presentation)
// -----------------------------------------------------------------------------

/// A single-splice insertion at `at` (no deletion), the common editor edit.
fn insert_notes(at: usize, s: &str) -> TextDelta {
    TextDelta {
        at: Pos::<Char>::from_usize(at),
        delete: Len::<Char>::ZERO,
        insert: s.to_owned(),
    }
}

#[test]
fn edit_notes_produces_delta_and_is_undoable() {
    let mut st = ToileState::new();
    let f = create_slide(&mut st, Point::ZERO, Size::new(200.0, 200.0));

    let out = st.handle_command(ToileCommand::EditNotes {
        frame: f.clone(),
        base: String::new(),
        delta: insert_notes(0, "Intro slide"),
    });
    assert!(
        out.update.is_some(),
        "speaker notes are CRDT and must broadcast a delta"
    );
    assert_eq!(st.notes(&f).unwrap_or_default(), "Intro slide");

    // A second splice appends " -- talk track" after the existing text.
    st.handle_command(ToileCommand::EditNotes {
        frame: f.clone(),
        base: "Intro slide".into(),
        delta: insert_notes(11, " -- talk track"),
    });
    assert_eq!(
        st.notes(&f).unwrap_or_default(),
        "Intro slide -- talk track"
    );

    // Each EditNotes is one undo item: undo drops the last splice only.
    st.handle_command(ToileCommand::Undo);
    assert_eq!(
        st.notes(&f).unwrap_or_default(),
        "Intro slide",
        "one undo reverts one splice"
    );
    st.handle_command(ToileCommand::Redo);
    assert_eq!(
        st.notes(&f).unwrap_or_default(),
        "Intro slide -- talk track",
        "redo re-applies it"
    );
}

/// `TOILE-FEAT-088`: the panel measured its keystroke against a note a peer
/// has since moved. The keystroke lands where it was typed, and the panel is
/// told the merged note, since it shows only its own.
#[test]
fn a_splice_measured_against_a_moved_note_lands_where_it_was_typed() {
    let mut a = ToileState::new();
    let f = create_slide(&mut a, Point::ZERO, Size::new(200.0, 200.0));
    a.handle_command(ToileCommand::EditNotes {
        frame: f.clone(),
        base: String::new(),
        delta: insert_notes(0, "Hello world"),
    });
    let mut b = ToileState::new();
    b.apply_remote_snapshot(&a.export_snapshot());
    let peer = b
        .handle_command(ToileCommand::EditNotes {
            frame: f.clone(),
            base: "Hello world".into(),
            delta: insert_notes(0, "Dear "),
        })
        .update
        .expect("a delta");
    a.apply_remote(&peer);

    // A's panel still holds "Hello world" and appends "!" to it.
    let out = a.handle_command(ToileCommand::EditNotes {
        frame: f.clone(),
        base: "Hello world".into(),
        delta: insert_notes(11, "!"),
    });
    assert_eq!(
        a.notes(&f).unwrap_or_default(),
        "Dear Hello world!",
        "not \"Dear Hello !world\""
    );
    assert!(
        out.display.iter().any(|e| matches!(
            e,
            ToileEvent::NotesChanged { frame, notes }
                if *frame == f && notes == "Dear Hello world!"
        )),
        "the panel is told the merged note"
    );
    b.apply_remote(&out.update.expect("a delta"));
    assert_eq!(b.notes(&f).unwrap_or_default(), "Dear Hello world!");

    // A splice measured against the note as stored says nothing more.
    let out = a.handle_command(ToileCommand::EditNotes {
        frame: f.clone(),
        base: "Dear Hello world!".into(),
        delta: insert_notes(17, "!"),
    });
    assert_eq!(a.notes(&f).unwrap_or_default(), "Dear Hello world!!");
    assert!(
        !out.display
            .iter()
            .any(|e| matches!(e, ToileEvent::NotesChanged { .. })),
        "the panel already shows it"
    );
    a.handle_command(ToileCommand::Undo);
    a.handle_command(ToileCommand::Undo);
    assert_eq!(
        a.notes(&f).unwrap_or_default(),
        "Dear Hello world",
        "each keystroke is one undo"
    );
}

#[test]
fn edit_notes_clamps_out_of_range_splice() {
    let mut st = ToileState::new();
    let f = create_slide(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    st.handle_command(ToileCommand::EditNotes {
        frame: f.clone(),
        base: String::new(),
        delta: insert_notes(0, "abc"),
    });
    // The handler clamps an `at` past the end to the length, so the insert lands
    // at the tail instead of earning a refusal.
    st.handle_command(ToileCommand::EditNotes {
        frame: f.clone(),
        base: "abc".into(),
        delta: insert_notes(999, "Z"),
    });
    assert_eq!(st.notes(&f).unwrap_or_default(), "abcZ");
    // The handler clamps an oversized deletion span to what remains.
    st.handle_command(ToileCommand::EditNotes {
        frame: f.clone(),
        base: "abcZ".into(),
        delta: TextDelta {
            at: Pos::<Char>::ZERO,
            delete: Len::<Char>::new(999),
            insert: String::new(),
        },
    });
    assert_eq!(st.notes(&f).unwrap_or_default(), "");
}

#[test]
fn edit_notes_rejects_non_frame() {
    let mut st = ToileState::new();
    let sticky = create_sticky(&mut st, Point::ZERO, "body");

    // A sticky carries no `children` field, so it is not a frame: rejected no-op.
    let out = st.handle_command(ToileCommand::EditNotes {
        frame: Id::<Frame>::from_text(sticky.as_str().to_owned()),
        base: String::new(),
        delta: insert_notes(0, "nope"),
    });
    assert!(out.update.is_none(), "a rejected EditNotes emits no delta");
    assert!(
        out.display
            .iter()
            .any(|e| matches!(e, ToileEvent::Error(ToileError::ContentKindMismatch))),
        "notes on a non-frame report a ContentKindMismatch"
    );
    assert_eq!(
        st.notes(&Id::<Frame>::from_text(sticky.as_str().to_owned())),
        None,
        "no notes were written to the sticky"
    );

    // A missing element reports NoSuchElement.
    let out = st.handle_command(ToileCommand::EditNotes {
        frame: Id::<Frame>::from_text("ghost".to_owned()),
        base: String::new(),
        delta: insert_notes(0, "nope"),
    });
    assert!(out.update.is_none());
    assert!(
        out.display
            .iter()
            .any(|e| matches!(e, ToileEvent::Error(ToileError::NoSuchElement(_)))),
    );
}

#[test]
fn concurrent_notes_edits_converge() {
    // Two peers share a frame (and thus its seeded notes LoroText,), then
    // edit the notes concurrently at different positions. The char-CRDT must
    // converge: both peers reach the same notes string after a sync round.
    let mut a = ToileState::new();
    let mut b = ToileState::new();
    let f = create_slide(&mut a, Point::ZERO, Size::new(200.0, 200.0));
    // Bring B up to date so both share the same frame + notes container.
    b.apply_remote_snapshot(&a.export_snapshot());
    assert_eq!(a.notes(&f).unwrap_or_default(), "");
    assert_eq!(b.notes(&f).unwrap_or_default(), "");

    // Concurrent, non-overlapping edits, each unaware of the other.
    let da = a
        .handle_command(ToileCommand::EditNotes {
            frame: f.clone(),
            base: String::new(),
            delta: insert_notes(0, "AAA"),
        })
        .update
        .expect("A's notes edit broadcasts a delta");
    let db = b
        .handle_command(ToileCommand::EditNotes {
            frame: f.clone(),
            base: String::new(),
            delta: insert_notes(0, "BBB"),
        })
        .update
        .expect("B's notes edit broadcasts a delta");

    // Relay each peer's delta to the other.
    b.apply_remote(&da);
    a.apply_remote(&db);

    // Char-CRDT convergence: identical final notes on both peers, and both edits
    // survived (no LWW loss of a rival container).
    assert_eq!(
        a.notes(&f).unwrap_or_default(),
        b.notes(&f).unwrap_or_default(),
        "concurrent notes edits diverged"
    );
    let merged = a.notes(&f).unwrap_or_default();
    assert!(
        merged.contains("AAA") && merged.contains("BBB"),
        "both concurrent insertions must survive, got {merged:?}"
    );
}

/// `TOILE-298`: two peers each add the first child to one empty frame at
/// once. The member list is born with the frame, so both adds land in it.
/// Each child is listed once on both peers and paints above the frame. Each
/// peer's caches equal a rebuild. Both peer orders run, since the tie-break
/// follows the peer id.
#[test]
fn concurrent_first_children_of_one_frame_converge() {
    for (pa, pb) in [(PEER_A, PEER_B), (PEER_B, PEER_A)] {
        let mut a = ToileState::with_peer(ambre_core::PeerId::new(pa));
        // The children exist before the frame, so each add has to clamp them.
        let x = create_rect(&mut a, Point::new(10.0, 10.0), Size::new(10.0, 10.0));
        let y = create_rect(&mut a, Point::new(30.0, 10.0), Size::new(10.0, 10.0));
        let f = create_frame(&mut a, Point::ZERO, Size::new(200.0, 200.0));
        let mut b = ToileState::with_peer(ambre_core::PeerId::new(pb));
        b.apply_remote_snapshot(&a.export_snapshot());
        assert!(a.membership_of(&f).is_empty() && b.membership_of(&f).is_empty());

        let da = a
            .handle_command(ToileCommand::SetFrameChildren {
                frame: f.clone(),
                add: vec![x.clone()],
                remove: vec![],
            })
            .update
            .expect("A's add broadcasts a delta");
        let db = b
            .handle_command(ToileCommand::SetFrameChildren {
                frame: f.clone(),
                add: vec![y.clone()],
                remove: vec![],
            })
            .update
            .expect("B's add broadcasts a delta");
        b.apply_remote(&da);
        a.apply_remote(&db);

        assert_eq!(a.membership_of(&f), b.membership_of(&f), "lists diverged");
        let mut members = a.membership_of(&f);
        members.sort();
        let mut both = vec![x.clone(), y.clone()];
        both.sort();
        assert_eq!(members, both, "each first child listed exactly once");
        assert_eq!(a.layer_order(), b.layer_order(), "paint orders diverged");
        for (name, st) in [("a", &a), ("b", &b)] {
            let order = st.layer_order();
            let idx = |id: &Id<Element>| {
                order
                    .iter()
                    .position(|n| n == &NodeId::Element(id.clone()))
                    .expect("a live element is in the paint order")
            };
            assert!(idx(&f) < idx(&x), "{name}: x paints after its frame");
            assert!(idx(&f) < idx(&y), "{name}: y paints after its frame");
            assert_eq!(st.debug_caches(), rebuilt_caches(st), "{name}");
        }
    }
}

// -----------------------------------------------------------------------------
// Auto-layout spec register (toile-auto-layout)
// -----------------------------------------------------------------------------

fn a_layout(direction: Direction, gap: f64) -> AutoLayout {
    AutoLayout {
        direction,
        gap: Px::<Board>::new(gap),
        padding: crate::message::Padding::uniform(Px::<Board>::new(4.0)),
        align: Align::Start,
        sizing: Sizing::Hug,
        cross: CrossAlign::Start,
    }
}

#[test]
fn set_auto_layout_add_change_clear() {
    let mut st = ToileState::new();
    let f = create_slide(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    assert_eq!(st.auto_layout(&f), None, "a fresh frame has no layout spec");

    // Add a spec.
    let out = st.lay_out(&f, Some(a_layout(Direction::Horizontal, 8.0)));
    assert!(
        out.update.is_some(),
        "an auto-layout spec is CRDT and must broadcast"
    );
    assert_eq!(
        st.auto_layout(&f),
        Some(a_layout(Direction::Horizontal, 8.0))
    );

    // Change it (LWW register).
    st.lay_out(&f, Some(a_layout(Direction::Vertical, 12.0)));
    assert_eq!(
        st.auto_layout(&f),
        Some(a_layout(Direction::Vertical, 12.0))
    );

    // One write is one undo item: undo reverts to the prior spec.
    st.handle_command(ToileCommand::Undo);
    assert_eq!(
        st.auto_layout(&f),
        Some(a_layout(Direction::Horizontal, 8.0))
    );

    // Clear it.
    st.lay_out(&f, None);
    assert_eq!(st.auto_layout(&f), None, "clearing removes the spec");

    // A no-op clear (already absent) broadcasts nothing.
    let out = st.lay_out(&f, None);
    assert!(out.update.is_none(), "a no-op clear broadcasts nothing");
}

#[test]
fn set_auto_layout_rejects_non_frame() {
    let mut st = ToileState::new();
    let sticky = create_sticky(&mut st, Point::ZERO, "note");
    let out = st.lay_out(
        &Id::<Frame>::from_text(sticky.as_str().to_owned()),
        Some(a_layout(Direction::Horizontal, 8.0)),
    );
    assert!(out.update.is_none(), "a rejected rule emits no delta");
    assert!(
        out.display
            .iter()
            .any(|e| matches!(e, ToileEvent::Error(ToileError::ContentKindMismatch))),
        "auto-layout on a non-frame reports a ContentKindMismatch"
    );
    assert_eq!(
        st.auto_layout(&Id::<Frame>::from_text(sticky.as_str().to_owned())),
        None
    );

    // A missing element is likewise a rejected no-op.
    let out = st.lay_out(
        &Id::<Frame>::from_text("ghost".to_owned()),
        Some(a_layout(Direction::Horizontal, 8.0)),
    );
    assert!(out.update.is_none());
}

/// Two boards that share one frame, under the rule `held`.
fn boards_of_a_ruled_frame(held: AutoLayout) -> (ToileState, ToileState, Id<Frame>) {
    let mut a = ToileState::new();
    let mut b = ToileState::new();
    let f = create_slide(&mut a, Point::ZERO, Size::new(200.0, 200.0));
    set_rule(&mut a, &f, Some(held));
    b.apply_remote_snapshot(&a.export_snapshot());
    (a, b, f)
}

/// Gives `frame` a rule, or none.
fn set_rule(st: &mut ToileState, frame: &Id<Frame>, layout: Option<AutoLayout>) {
    st.lay_out(frame, layout);
}

/// Brings each peer the writes of the other, and answers the one rule they read.
fn exchange(a: &mut ToileState, b: &mut ToileState, frame: &Id<Frame>) -> Option<AutoLayout> {
    let (sa, sb) = (a.export_snapshot(), b.export_snapshot());
    a.apply_remote_snapshot(&sb);
    b.apply_remote_snapshot(&sa);
    assert_eq!(a.auto_layout(frame), b.auto_layout(frame));
    a.auto_layout(frame)
}

/// `TOILE-FEAT-009`: two peers that change two fields of one rule at once keep
/// both.
#[test]
fn concurrent_auto_layout_edits_converge() {
    let held = a_layout(Direction::Horizontal, 8.0);
    let (mut a, mut b, f) = boards_of_a_ruled_frame(held);
    let turned = AutoLayout {
        direction: Direction::Wrap,
        ..held
    };
    let spaced = AutoLayout {
        gap: Px::<Board>::new(16.0),
        cross: CrossAlign::End,
        ..held
    };
    set_rule(&mut a, &f, Some(turned));
    set_rule(&mut b, &f, Some(spaced));
    let both = AutoLayout {
        direction: Direction::Wrap,
        ..spaced
    };
    assert_eq!(exchange(&mut a, &mut b, &f), Some(both));
}

/// `TOILE-FEAT-128`, `TOILE-FEAT-130`: Alice clears the rule while Bob changes
/// the gap. The rule stays cleared, and the next rule brings no old field back.
#[test]
fn a_cleared_rule_stays_cleared_under_an_edit_of_its_gap() {
    let held = a_layout(Direction::Horizontal, 8.0);
    let (mut a, mut b, f) = boards_of_a_ruled_frame(held);
    set_rule(&mut a, &f, None);
    set_rule(&mut b, &f, Some(a_layout(Direction::Horizontal, 40.0)));
    assert_eq!(exchange(&mut a, &mut b, &f), None);

    let fresh = AutoLayout {
        direction: Direction::Vertical,
        gap: Px::<Board>::ZERO,
        padding: crate::message::Padding::ZERO,
        align: Align::Start,
        sizing: Sizing::Fixed,
        cross: CrossAlign::Start,
    };
    set_rule(&mut a, &f, Some(fresh));
    assert_eq!(exchange(&mut a, &mut b, &f), Some(fresh));
}

/// `TOILE-FEAT-129`: Alice clears the rule while Bob turns it. When Bob's
/// write wins, the rule stands with the gap and the padding it had.
#[test]
fn a_turned_rule_that_beats_a_clear_keeps_its_fields() {
    let held = a_layout(Direction::Horizontal, 8.0);
    let turned = a_layout(Direction::Vertical, 8.0);
    let mut read = Vec::new();
    // The peer that wrote more before has the later clock, and its write wins.
    for bob_wins in [false, true] {
        let (mut a, mut b, f) = boards_of_a_ruled_frame(held);
        let later = if bob_wins { &mut b } else { &mut a };
        create_rect(later, Point::ZERO, Size::new(10.0, 10.0));
        set_rule(&mut a, &f, None);
        set_rule(&mut b, &f, Some(turned));
        read.push(exchange(&mut a, &mut b, &f));
    }
    assert_eq!(read, [None, Some(turned)]);
}

/// `TOILE-FEAT-131`: a copied frame keeps its rule, and an unruled one gets
/// none.
#[test]
fn a_copied_frame_keeps_its_layout_rule() {
    let rule = a_layout(Direction::Wrap, 12.0);
    let mut st = ToileState::new();
    let f = create_frame(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    for held in [None, Some(rule)] {
        let frame = st.frame(&f).expect("a frame");
        set_rule(&mut st, &frame, held);
        let copy = created_id(&st.handle_command(ToileCommand::DuplicateElements {
            ids: vec![f.clone()],
            delta: Vec2::new(300.0, 0.0),
        }));
        let copy = st.frame(&copy).expect("a copied frame");
        assert_eq!(st.auto_layout(&copy), held);
    }
}

// -----------------------------------------------------------------------------
// Reactions / votes (toile-reactions)
// -----------------------------------------------------------------------------

/// Let each of two boards resolve the other's PeerID to its user, as the
/// Logic thread does for each signed delta it accepts (`AUTHOR-039`). A
/// comment and a reaction count only under the user their writer resolves to.
fn introduce(a: &mut ToileState, b: &mut ToileState) {
    let nonce = ambre_core::FixedBytes::<ambre_core::SessionNonce>::from_array([0; 16]);
    a.admit_signer(
        ambre_core::PeerId::new(b.crdt().peer_id()),
        b.user_id(),
        nonce,
    );
    b.admit_signer(
        ambre_core::PeerId::new(a.crdt().peer_id()),
        a.user_id(),
        nonce,
    );
}

fn emoji(s: &str) -> ReactionKind {
    ReactionKind::Emoji(ambre_bus::Emoji::from(s))
}

fn vote(w: i32) -> ReactionKind {
    ReactionKind::Vote(crate::message::VoteWeight::new(w))
}

/// One press of the local user on `kind`, over one element.
fn react(target: Id<Element>, kind: ReactionKind) -> ToileCommand {
    ToileCommand::ToggleReaction {
        targets: vec![target],
        kind,
    }
}

/// Seed a state with a canonical `Id<User>` (as the dispatcher does on
/// `SessionReady`) and a target element to react on. Returns the target id.
fn state_with_user(user: Id<User>) -> (ToileState, Id<Element>) {
    let mut st = ToileState::new();
    st.set_user_id(user);
    let target = create_sticky(&mut st, Point::ZERO, "target");
    (st, target)
}

#[test]
fn react_add_change_remove_updates_counts() {
    let (mut st, t) = state_with_user(Id::<User>::mint());

    // Add an emoji reaction.
    st.handle_command(react(t.clone(), emoji("thumbsup")));
    let counts = st.reaction_counts(&t);
    assert_eq!(
        counts.emoji,
        vec![(
            ambre_bus::Emoji::from("thumbsup"),
            ambre_core::Count::<crate::message::Reactions>::new(1)
        )]
    );
    assert_eq!(counts.vote_count.get(), 0);

    // Another emoji replaces the first on the user's own key, and never
    // accumulates.
    st.handle_command(react(t.clone(), emoji("heart")));
    let one = ambre_core::Count::<crate::message::Reactions>::new(1);
    let hearted = vec![(ambre_bus::Emoji::from("heart"), one)];
    assert_eq!(st.reaction_counts(&t).emoji, hearted);

    // A vote stands beside the emoji, and each comes off alone.
    st.handle_command(react(t.clone(), vote(1)));
    let counts = st.reaction_counts(&t);
    assert_eq!(counts.emoji, hearted, "the vote left the emoji");
    assert_eq!((counts.vote_total.get(), counts.vote_count.get()), (1, 1));
    st.handle_command(react(t.clone(), vote(1)));
    let counts = st.reaction_counts(&t);
    assert_eq!(counts.emoji, hearted, "the vote alone came off");
    assert_eq!(counts.vote_count.get(), 0);
    st.handle_command(react(t.clone(), emoji("heart")));
    assert_eq!(st.reaction_counts(&t), Default::default());
}

/// `TOILE-FEAT-133`: over several elements, one press places the emoji on
/// each that lacks it. Once all hold it, a press takes it back from all.
#[test]
fn a_press_over_several_elements_places_first_and_takes_back_next() {
    let (mut st, one) = state_with_user(Id::<User>::mint());
    let two = create_sticky(&mut st, Point::new(300.0, 0.0), "other");
    st.handle_command(react(one.clone(), emoji("heart")));
    let both = ToileCommand::ToggleReaction {
        targets: vec![one.clone(), two.clone()],
        kind: emoji("heart"),
    };
    let held = |st: &ToileState| [&one, &two].map(|t| st.reaction_counts(t).emoji.len());

    let out = st.handle_command(both.clone());
    assert_eq!(held(&st), [1, 1]);
    assert!(
        matches!(out.display.as_slice(), [ToileEvent::ReactionsUpdated(t), ..] if *t == two),
        "the first held it already: {:?}",
        out.display
    );
    st.handle_command(both);
    assert_eq!(held(&st), [0, 0]);
}

/// `TOILE-FEAT-100`: one member votes on one device and reacts on another at
/// the same moment. Both stand on both devices, and so do the vote and the
/// emoji of a second member. Each takes back their own vote alone.
#[test]
fn a_vote_and_an_emoji_cast_at_once_both_stand() {
    let (me, other) = (Id::<User>::mint(), Id::<User>::mint());
    let (mut a, t) = state_with_user(me);
    let mut peers = [me, other].map(|user| {
        let mut peer = ToileState::new();
        peer.set_user_id(user);
        peer.apply_remote_snapshot(&a.export_snapshot());
        introduce(&mut peer, &mut a);
        peer
    });
    let [b, c] = &mut peers;
    introduce(b, c);
    let mut boards = [&mut a, b, c];
    let share = |boards: &mut [&mut ToileState; 3], presses: [Option<ReactionKind>; 3]| {
        let sent: Vec<_> = boards
            .iter_mut()
            .zip(presses)
            .filter_map(|(board, kind)| board.handle_command(react(t.clone(), kind?)).update)
            .collect();
        for board in boards.iter_mut() {
            for update in &sent {
                board.apply_remote(update);
            }
        }
        let [a, b, c] = boards;
        let counts = a.reaction_counts(&t);
        assert_eq!(counts, b.reaction_counts(&t), "two devices diverged");
        let of_all = shared_counts(a, &t);
        assert_eq!(of_all, shared_counts(c, &t), "two members diverged");
        (counts.emoji.len(), counts.vote_count.get())
    };
    assert_eq!(
        share(
            &mut boards,
            [Some(vote(1)), Some(emoji("up")), Some(vote(1))]
        ),
        (1, 2)
    );
    // The other device of the first member takes back the vote of the first.
    assert_eq!(share(&mut boards, [None, Some(vote(1)), None]), (1, 1));
}

#[test]
fn derive_viewport_carries_counts_and_skips_deleted_target() {
    let (mut st, t) = state_with_user(Id::<User>::mint());
    st.handle_command(react(t.clone(), emoji("thumbsup")));

    // The derived viewport attaches the per-target count, keyed by target.
    let dv = st.debug_viewport();
    let counts = dv
        .reactions
        .get(&t)
        .expect("counts present for reacted target");
    assert_eq!(
        counts.emoji,
        vec![(
            ambre_bus::Emoji::from("thumbsup"),
            ambre_core::Count::<crate::message::Reactions>::new(1)
        )]
    );

    // Deleting the target drops it from the derived map. Its orphan reaction
    // entries survive in the CRDT, and derivation skips them.
    st.handle_command(ToileCommand::DeleteElements {
        ids: vec![t.clone()],
    });
    let dv = st.debug_viewport();
    assert!(
        !dv.reactions.contains_key(&t),
        "a deleted target must not appear in the derived reaction map"
    );
}

// -----------------------------------------------------------------------------
// doc_embed: the spatial reference to a nested document
// -----------------------------------------------------------------------------

/// Pull the single `DocEmbed` geometry out of the derived viewport.
fn only_doc_embed(st: &ToileState) -> Option<DisplayGeom> {
    st.debug_viewport().nodes.into_iter().find_map(|n| match n {
        DisplayNode::Element(e) if matches!(e.geom, DisplayGeom::DocEmbed { .. }) => Some(e.geom),
        _ => None,
    })
}

#[test]
fn doc_embed_reference_survives_the_crdt_round_trip() {
    // The embed's whole purpose is to name another document. That reference goes
    // into the CRDT as a string and comes back out through `derive`. This test
    // asserts the pair survives verbatim. A `document_id` that does not
    // round-trip points the child session at the wrong document, or nowhere.
    let mut st = ToileState::new();
    let child = Id::<Document>::mint();

    st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::DocEmbed,
        at: Point::new(10.0, 10.0),
        size: Size::new(400.0, 300.0),
        content: InitContent::DocEmbed {
            document_id: child,
            doc_type: ambre_core::DocType::Trame,
        },
        fill: None,
        correlate: None,
    });

    let geom = only_doc_embed(&st).expect("the embed must derive as DocEmbed");
    let DisplayGeom::DocEmbed {
        document_id,
        doc_type,
        focused,
    } = geom
    else {
        panic!("filtered above")
    };
    assert_eq!(document_id, child, "the child reference did not round-trip");
    assert_eq!(doc_type, ambre_core::DocType::Trame);
    // Focus is view-local state, never CRDT: derive always says false.
    assert_eq!(
        focused,
        crate::message::InputFocus::Board,
        "focus must not be derived from the document"
    );
}

#[test]
fn doc_embed_with_an_unreadable_reference_falls_back_to_a_frame() {
    // A document written by a newer/broken peer must still paint something. The
    // element degrades to a plain frame rather than vanishing from the board.
    let mut st = ToileState::new();
    st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::DocEmbed,
        at: Point::ZERO,
        size: Size::new(100.0, 100.0),
        fill: None,
        content: InitContent::DocEmbed {
            document_id: Id::<Document>::mint(),
            doc_type: ambre_core::DocType::Toile,
        },
        correlate: None,
    });
    let id = st
        .debug_viewport()
        .nodes
        .into_iter()
        .find_map(|n| match n {
            DisplayNode::Element(e) => Some(e.id),
            _ => None,
        })
        .expect("element present");

    // Corrupt the stored reference behind the engine's back.
    st.debug_set_element_field(&id, crate::logic::state::ElementKey::DocId, "not-a-uuid");

    assert!(
        only_doc_embed(&st).is_none(),
        "an unparsable reference must not derive as a live embed"
    );
    let geom = st.debug_viewport().nodes.into_iter().find_map(|n| match n {
        DisplayNode::Element(e) => Some(e.geom),
        _ => None,
    });
    assert!(
        matches!(geom, Some(DisplayGeom::Frame(_))),
        "expected a Frame placeholder, got {geom:?}"
    );
}

/// `TOILE-267`: a hostile peer writes an unsafe address into an embed. The
/// reader's board derives no address from it, so no frame ever loads it. The
/// shell builds its frames from `visible_web_embeds` alone.
#[test]
fn a_peers_unsafe_web_address_never_reaches_a_frame() {
    let hostile = [
        "javascript:alert(document.domain)",
        "JaVaScRiPt:alert(1)",
        "java\nscript:alert(1)",
        "data:text/html,<script>alert(1)</script>",
        "blob:https://example.com/0f0e",
        "http://example.com",
        "about:blank",
        "",
    ];
    for value in hostile {
        let mut peer = ToileState::new();
        let out = peer.handle_command(ToileCommand::CreateElement {
            kind: ElementKind::Embed,
            at: Point::ZERO,
            size: Size::new(100.0, 100.0),
            fill: None,
            content: InitContent::Embed(
                ambre_core::Validated::<crate::message::WebAddress>::parse("example.com")
                    .expect("a safe address"),
            ),
            correlate: None,
        });
        let id = created_id(&out);
        // The peer writes the field as raw text, past every check its own
        // commands would run.
        peer.debug_set_element_field(&id, crate::logic::state::ElementKey::Url, value);

        let mut reader = ToileState::new();
        reader.apply_remote_snapshot(&peer.export_snapshot());
        introduce(&mut reader, &mut peer);
        let cam = crate::ui::viewport::ViewportTransform::new(ambre_draw::Size::new(1000.0, 800.0));
        let frames = crate::ui::embed::visible_web_embeds(&reader.debug_viewport(), &cam, None);
        assert!(
            frames.is_empty(),
            "{value:?} reached a frame as {:?}",
            frames.iter().map(|f| &f.url).collect::<Vec<_>>()
        );
    }
}

/// `TOILE-308`, audit `P49`. A peer writes the link register of an element
/// past the check of the local entry, with an address that is not `https`.
/// The reader's board paints the element with no link, so no click hands
/// that address to the shell. A safe address still reads back.
#[test]
fn a_peers_unsafe_link_address_reads_as_no_link() {
    let hostile = [
        "javascript:alert(document.domain)",
        "java\nscript:alert(1)",
        "file:///etc/passwd",
        "ms-officecmd:open",
        "data:text/html,<script>alert(1)</script>",
        "http://example.com",
        "",
    ];
    for value in hostile {
        let mut peer = ToileState::new();
        let id = create_rect(&mut peer, Point::ZERO, Size::new(10.0, 10.0));
        // The peer writes the register itself, past the address gate.
        peer.handle_command(ToileCommand::SetLink {
            id: id.clone(),
            link: Some(LinkTarget::Url(value.into())),
        });
        let mut reader = ToileState::new();
        reader.apply_remote_snapshot(&peer.export_snapshot());
        introduce(&mut reader, &mut peer);
        assert_eq!(link_of(&reader, &id), None, "{value:?} reads as a link");
    }
    let mut peer = ToileState::new();
    let id = create_rect(&mut peer, Point::ZERO, Size::new(10.0, 10.0));
    let safe = LinkTarget::Url("https://example.org/".into());
    peer.handle_command(ToileCommand::SetLink {
        id: id.clone(),
        link: Some(safe.clone()),
    });
    let mut reader = ToileState::new();
    reader.apply_remote_snapshot(&peer.export_snapshot());
    introduce(&mut reader, &mut peer);
    assert_eq!(link_of(&reader, &id), Some(safe));
}

/// A hostile peer writes a path traversal as the address of a picture. The
/// reader's board derives no address from it, so it never reaches the media
/// URL of the relay, and the picture paints its placeholder.
#[test]
fn a_peers_traversal_in_a_picture_address_derives_no_address() {
    let mut peer = ToileState::new();
    let hash =
        ambre_core::Validated::<ambre_core::ContentHash>::parse("ab".repeat(32)).expect("a hash");
    let out = peer.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Image,
        at: Point::ZERO,
        size: Size::new(100.0, 100.0),
        fill: None,
        content: InitContent::Image(crate::logic::command::MediaRef::Stored(hash)),
        correlate: None,
    });
    let id = created_id(&out);
    peer.debug_set_element_field(&id, crate::logic::state::ElementKey::Hash, "../documents/X");

    let mut reader = ToileState::new();
    reader.apply_remote_snapshot(&peer.export_snapshot());
    introduce(&mut reader, &mut peer);
    let geom = reader
        .debug_viewport()
        .nodes
        .into_iter()
        .find_map(|n| match n {
            DisplayNode::Element(e) => Some(e.geom),
            _ => None,
        });
    assert!(
        matches!(geom, Some(DisplayGeom::Image(None))),
        "expected a picture with no address, got {geom:?}"
    );
}

/// `TOILE-085` and `TOILE-226`: a pasted embed is a second reference to the
/// same document. The copy and the paste ask the service plane for nothing,
/// so no second document comes into being.
#[test]
fn a_copied_embed_is_a_second_reference_to_the_same_document() {
    let mut st = ToileState::new();
    let child = Id::<Document>::mint();
    let out = st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::DocEmbed,
        at: Point::ZERO,
        size: Size::new(400.0, 300.0),
        fill: None,
        content: InitContent::DocEmbed {
            document_id: child,
            doc_type: ambre_core::DocType::Prose,
        },
        correlate: None,
    });
    let source = created_ids(&out).pop().expect("the embed");

    let copy = st.handle_command(ToileCommand::CopyElements {
        ids: vec![source.clone()],
        ticket: None,
    });
    assert!(copy.update.is_none() && copy.requests.is_empty());
    let paste = st.handle_command(ToileCommand::PasteElements {
        payload: clip_of(&copy),
        // Inside the default camera, so the derived frame carries both.
        at: Point::new(420.0, 0.0),
    });
    assert!(paste.requests.is_empty(), "the paste asks for no document");
    let pasted = created_ids(&paste);
    assert_eq!(pasted.len(), 1);
    assert_ne!(pasted[0], source, "a new element");

    let references: Vec<_> = st
        .debug_viewport()
        .nodes
        .into_iter()
        .filter_map(|n| match n {
            DisplayNode::Element(e) => match e.geom {
                DisplayGeom::DocEmbed {
                    document_id,
                    doc_type,
                    ..
                } => Some((e.id, document_id, doc_type)),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(references.len(), 2, "two embeds: {references:?}");
    for (_, document_id, doc_type) in &references {
        assert_eq!(*document_id, child, "both name the one document");
        assert_eq!(*doc_type, ambre_core::DocType::Prose);
    }
}

#[test]
fn react_broadcasts_delta_and_leaves_no_undo_item() {
    let (mut st, t) = state_with_user(Id::<User>::mint());

    let out = st.handle_command(react(t.clone(), emoji("heart")));
    assert!(
        out.update.is_some(),
        "a reaction is CRDT and must broadcast a delta"
    );
    assert!(
        out.display
            .iter()
            .any(|e| matches!(e, ToileEvent::ReactionsUpdated(id) if id == &t)),
        "a reaction emits ReactionsUpdated for its target"
    );

    // A reaction leaves no undo item (`TOILE-FEAT-023`). The undo takes back
    // the item before it, the sticky. The redo brings the sticky back with
    // the reaction still on it.
    let placed = st.reaction_counts(&t);
    st.handle_command(ToileCommand::Undo);
    assert!(st.bounds_of(&t).is_none(), "the undo skipped the reaction");
    st.handle_command(ToileCommand::Redo);
    assert_eq!(st.reaction_counts(&t), placed, "the reaction stands");
    let out = st.handle_command(react(t.clone(), emoji("heart")));
    assert!(
        out.update.is_some(),
        "the user withdraws it by a second press"
    );
    assert_eq!(st.reaction_counts(&t), Default::default());
}

#[test]
fn react_before_session_ready_is_a_noop() {
    // Without a canonical Id<User> there is no per-user key to write under.
    let mut st = ToileState::new();
    let t = create_sticky(&mut st, Point::ZERO, "target");
    assert!(st.user_id().is_none());

    let out = st.handle_command(react(t.clone(), emoji("thumbsup")));
    assert!(out.update.is_none(), "no identity means nothing is written");
    assert_eq!(st.reaction_counts(&t), Default::default());
}

#[test]
fn counting_skips_a_deleted_target() {
    let (mut st, t) = state_with_user(Id::<User>::mint());
    st.handle_command(react(t.clone(), emoji("thumbsup")));
    assert_eq!(st.reaction_counts(&t).emoji.len(), 1);

    // Deleting the target skips its reaction sub-map at derivation: the
    // orphan bytes are never destroyed, only not rendered.
    st.handle_command(ToileCommand::DeleteElements {
        ids: vec![t.clone()],
    });
    assert_eq!(
        st.reaction_counts(&t),
        Default::default(),
        "a deleted target's reactions are skipped at derivation"
    );
}

#[test]
fn concurrent_reactions_distinct_users_converge() {
    // Two different users react on the same target concurrently. Per-user keys
    // mean both entries survive; the count counts both, with no double-count.
    let alice = Id::<User>::mint();
    let bob = Id::<User>::mint();
    let mut a = ToileState::new();
    a.set_user_id(alice);
    let t = create_sticky(&mut a, Point::ZERO, "target");

    let mut b = ToileState::new();
    b.set_user_id(bob);
    b.apply_remote_snapshot(&a.export_snapshot());
    introduce(&mut b, &mut a);

    let da = a
        .handle_command(react(t.clone(), emoji("thumbsup")))
        .update
        .expect("A's reaction broadcasts a delta");
    let db = b
        .handle_command(react(t.clone(), emoji("thumbsup")))
        .update
        .expect("B's reaction broadcasts a delta");

    b.apply_remote(&da);
    a.apply_remote(&db);

    let ta = a.reaction_counts(&t);
    assert_eq!(ta, b.reaction_counts(&t), "concurrent reactions diverged");
    assert_eq!(
        ta.emoji,
        vec![(
            ambre_bus::Emoji::from("thumbsup"),
            ambre_core::Count::<crate::message::Reactions>::new(2)
        )],
        "two distinct users must both count, no double-count"
    );
}

#[test]
fn same_user_two_devices_is_one_entry() {
    // The same account reacting from two devices (two sessions / PeerIDs) must
    // collapse to a single entry, keyed by the canonical Id<User>. A double-count
    // is the failure this guards.
    let me = Id::<User>::mint();
    let mut a = ToileState::new();
    a.set_user_id(me);
    let t = create_sticky(&mut a, Point::ZERO, "target");

    let mut b = ToileState::new();
    b.set_user_id(me);
    b.apply_remote_snapshot(&a.export_snapshot());
    introduce(&mut b, &mut a);

    let da = a
        .handle_command(react(t.clone(), vote(1)))
        .update
        .expect("device A's reaction broadcasts a delta");
    let db = b
        .handle_command(react(t.clone(), vote(1)))
        .update
        .expect("device B's reaction broadcasts a delta");

    b.apply_remote(&da);
    a.apply_remote(&db);

    let ta = a.reaction_counts(&t);
    assert_eq!(
        ta,
        b.reaction_counts(&t),
        "same-user two-device counts diverged"
    );
    assert_eq!(
        ta.vote_count.get(),
        1,
        "two devices of one user is a single entry, not two votes"
    );
}

/// The counts of `id` that every member reads alike: without whose vote it is.
fn shared_counts(st: &ToileState, id: &Id<Element>) -> crate::message::ReactionCounts {
    crate::message::ReactionCounts {
        own_vote: Default::default(),
        ..st.reaction_counts(id)
    }
}

/// What every member paints alike: without whose vote each count holds.
#[cfg(not(target_arch = "wasm32"))]
fn shared_viewport(st: &ToileState) -> crate::message::DisplayViewport {
    let mut shown = st.debug_viewport();
    for counts in shown.reactions.values_mut() {
        counts.own_vote = Default::default();
    }
    shown
}

/// A board whose one target carries one reaction per entry. A distinct user
/// places each one on a peer of its own, and the board merges it back in order.
fn reacted_by(reactions: &[ReactionKind]) -> (ToileState, Id<Element>) {
    let (mut board, t) = state_with_user(Id::<User>::mint());
    for reaction in reactions {
        let mut peer = ToileState::new();
        peer.set_user_id(Id::<User>::mint());
        peer.apply_remote_snapshot(&board.export_snapshot());
        introduce(&mut peer, &mut board);
        let delta = peer
            .handle_command(react(t.clone(), reaction.clone()))
            .update
            .expect("each reaction writes a delta");
        board.apply_remote(&delta);
    }
    (board, t)
}

/// `TOILE-FEAT-057`: the derived frame carries the counts of what the camera
/// sees. A reacted target scrolled out of view is left out of the frame. The
/// board still holds and counts its reaction: it is skipped, not deleted.
#[test]
fn a_reacted_target_out_of_view_is_left_out_of_the_frame() {
    let (mut st, near) = state_with_user(Id::<User>::mint());
    let far = create_sticky(&mut st, Point::new(1.0e6, 1.0e6), "far");
    for t in [&near, &far] {
        st.handle_command(react(t.clone(), emoji("heart")));
    }
    st.handle_command(ToileCommand::SetViewport(crate::logic::index::Viewport {
        center: Point::ZERO,
        zoom: ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(1.0),
        size: Size::new(800.0, 600.0),
    }));

    let frame = st.debug_viewport();
    assert!(frame.reactions.contains_key(&near), "the target in view");
    assert!(
        !frame.reactions.contains_key(&far),
        "the target out of view costs nothing"
    );
    assert_eq!(
        st.reaction_counts(&far).emoji,
        vec![(
            ambre_bus::Emoji::from("heart"),
            ambre_core::Count::<crate::message::Reactions>::new(1)
        )],
        "the board still holds the reaction out of view"
    );
}

/// The rule the owner replaced. Two emoji on one target read in one order, whatever
/// order the reactions arrived in, on every read and on every peer.
#[test]
fn the_chips_of_a_target_keep_one_order() {
    let (one, t) = reacted_by(&[emoji("zebra"), emoji("apple"), emoji("zebra")]);
    let (other, u) = reacted_by(&[emoji("apple"), emoji("zebra"), emoji("zebra")]);
    let expected = vec![
        (
            ambre_bus::Emoji::from("apple"),
            ambre_core::Count::<crate::message::Reactions>::new(1),
        ),
        (
            ambre_bus::Emoji::from("zebra"),
            ambre_core::Count::<crate::message::Reactions>::new(2),
        ),
    ];

    assert_eq!(one.reaction_counts(&t).emoji, expected);
    assert_eq!(
        one.reaction_counts(&t),
        one.reaction_counts(&t),
        "two reads"
    );
    assert_eq!(
        other.reaction_counts(&u).emoji,
        expected,
        "another arrival order"
    );
    let frame = one.debug_viewport();
    assert_eq!(
        frame.reactions.get(&t).map(|counts| counts.emoji.clone()),
        Some(expected),
        "the frame reads the same order"
    );
}

/// `TOILE-FEAT-059`: votes of opposite signs fold into one signed total and
/// one voter count, in the single-target read and in the frame alike.
#[test]
fn votes_fold_into_one_signed_total_and_one_count() {
    let (st, t) = reacted_by(&[vote(3), vote(-1), vote(-1), emoji("heart")]);
    let counts = st.reaction_counts(&t);
    assert_eq!((counts.vote_total.get(), counts.vote_count.get()), (1, 3));
    assert_eq!(
        counts.emoji,
        vec![(
            ambre_bus::Emoji::from("heart"),
            ambre_core::Count::<crate::message::Reactions>::new(1)
        )],
        "a vote is no chip"
    );
    assert_eq!(st.debug_viewport().reactions.get(&t), Some(&counts));

    let (st, t) = reacted_by(&[vote(1), vote(-1)]);
    let counts = st.reaction_counts(&t);
    assert_eq!(
        (counts.vote_total.get(), counts.vote_count.get()),
        (0, 2),
        "a zero total still counts its voters"
    );
}

/// `TOILE-FEAT-020`: a press on nothing writes nothing: no delta and no event.
#[test]
fn a_reaction_on_no_element_does_nothing() {
    let (mut st, _) = state_with_user(Id::<User>::mint());
    let out = st.handle_command(ToileCommand::ToggleReaction {
        targets: Vec::new(),
        kind: emoji("heart"),
    });
    assert!(out.update.is_none(), "no delta");
    assert!(out.display.is_empty(), "no event: {:?}", out.display);
}

// -----------------------------------------------------------------------------
// Comment threads (toile-comments)
// -----------------------------------------------------------------------------

/// The thread the last command opened. Only `CreateComment` emits
/// `CommentThreadOpened`, so the event names a freshly minted thread.
fn opened_thread(out: &crate::logic::command::ToileOutcome) -> Id<Thread> {
    out.display
        .iter()
        .find_map(|e| match e {
            ToileEvent::CommentThreadOpened(t) => Some(t.clone()),
            _ => None,
        })
        .expect("expected a CommentThreadOpened event")
}

/// Open a thread on `anchor` and return its minted id.
fn comment_on(
    st: &mut ToileState,
    anchor: CommentAnchor,
    body: &str,
    ts: Instant<Authored>,
) -> Id<Thread> {
    let out = st.handle_command(ToileCommand::CreateComment {
        anchor,
        body: body.to_owned(),
        ts,
    });
    assert!(out.update.is_some(), "a comment must produce a CRDT delta");
    opened_thread(&out)
}

/// The bodies of a thread's messages, in list order.
fn bodies(st: &ToileState, thread: &Id<Thread>) -> Vec<String> {
    st.comment_thread(thread)
        .map(|t| t.messages.into_iter().map(|m| m.body).collect())
        .unwrap_or_default()
}

#[test]
fn a_thread_anchors_to_an_element_or_to_a_world_point() {
    // TOILE-024: both anchor shapes survive the CRDT round trip, and neither is
    // a viewport coordinate.
    let mut st = ToileState::new();
    st.set_user_id(Id::<User>::mint());
    let e = create_sticky(&mut st, Point::ZERO, "note");

    let on_element = comment_on(
        &mut st,
        CommentAnchor::Element(e.clone()),
        "on the note",
        Instant::<Authored>::new(0),
    );
    let on_board = comment_on(
        &mut st,
        CommentAnchor::Point(kurbo::Point::new(40.0, -12.5)),
        "on the board",
        Instant::<Authored>::new(0),
    );

    assert_eq!(
        st.comment_thread(&on_element).map(|t| t.anchor),
        Some(CommentAnchor::Element(e)),
    );
    assert_eq!(
        st.comment_thread(&on_board).map(|t| t.anchor),
        Some(CommentAnchor::Point(kurbo::Point::new(40.0, -12.5))),
    );
}

#[test]
fn a_message_author_is_the_user_id_of_the_session() {
    // TOILE-FEAT-014: the message carries the person, not the session. A board
    // with no authenticated session writes nothing at all.
    let me = Id::<User>::mint();
    let mut st = ToileState::new();
    let out = st.handle_command(ToileCommand::CreateComment {
        anchor: CommentAnchor::Point(kurbo::Point::new(0.0, 0.0)),
        body: "too early".to_owned(),
        ts: Instant::<Authored>::new(0),
    });
    assert!(
        out.update.is_none(),
        "a comment before SessionReady writes nothing"
    );
    assert!(st.comment_thread_ids().is_empty());

    st.set_user_id(me);
    let t = comment_on(
        &mut st,
        CommentAnchor::Point(kurbo::Point::new(0.0, 0.0)),
        "hello",
        Instant::<Authored>::new(7),
    );
    let thread = st.comment_thread(&t).expect("the thread reads back");
    assert_eq!(thread.messages.len(), 1);
    assert_eq!(thread.messages[0].author, me);
    assert_eq!(thread.messages[0].ts, Instant::<Authored>::new(7));
    assert_eq!(thread.resolved, ambre_core::ThreadState::Open);
}

#[test]
fn two_peers_commenting_on_one_spot_mint_distinct_threads() {
    // TOILE-FEAT-011: a minted id per thread makes the collision
    // unrepresentable. Keyed by the anchor element, one of the two would lose.
    let mut a = ToileState::new();
    a.set_user_id(Id::<User>::mint());
    let e = create_sticky(&mut a, Point::ZERO, "note");

    let mut b = ToileState::new();
    b.set_user_id(Id::<User>::mint());
    b.apply_remote_snapshot(&a.export_snapshot());
    introduce(&mut b, &mut a);

    let out_a = a.handle_command(ToileCommand::CreateComment {
        anchor: CommentAnchor::Element(e.clone()),
        body: "from A".to_owned(),
        ts: Instant::<Authored>::new(0),
    });
    let out_b = b.handle_command(ToileCommand::CreateComment {
        anchor: CommentAnchor::Element(e),
        body: "from B".to_owned(),
        ts: Instant::<Authored>::new(0),
    });
    let (ta, tb) = (opened_thread(&out_a), opened_thread(&out_b));
    assert_ne!(ta, tb, "two peers must mint two thread ids");

    b.apply_remote(&out_a.update.expect("A's comment broadcasts a delta"));
    a.apply_remote(&out_b.update.expect("B's comment broadcasts a delta"));

    assert_eq!(a.comment_thread_ids(), b.comment_thread_ids());
    assert_eq!(
        a.comment_thread_ids().len(),
        2,
        "neither thread overwrote the other"
    );
    assert_eq!(bodies(&a, &ta), vec!["from A".to_owned()]);
    assert_eq!(bodies(&a, &tb), vec!["from B".to_owned()]);
}

#[test]
fn concurrent_replies_converge_in_list_order_not_clock_order() {
    // TOILE-FEAT-012: the order both readers see is the list order. The clocks
    // here disagree with it on purpose: A's reply carries the later timestamp.
    let mut a = ToileState::new();
    a.set_user_id(Id::<User>::mint());
    let t = comment_on(
        &mut a,
        CommentAnchor::Point(kurbo::Point::new(0.0, 0.0)),
        "first",
        Instant::<Authored>::new(50),
    );

    let mut b = ToileState::new();
    b.set_user_id(Id::<User>::mint());
    b.apply_remote_snapshot(&a.export_snapshot());
    introduce(&mut b, &mut a);

    let da = a
        .handle_command(ToileCommand::ReplyComment {
            thread: t.clone(),
            body: "from A".to_owned(),
            ts: Instant::<Authored>::new(900),
        })
        .update
        .expect("A's reply broadcasts a delta");
    let db = b
        .handle_command(ToileCommand::ReplyComment {
            thread: t.clone(),
            body: "from B".to_owned(),
            ts: Instant::<Authored>::new(1),
        })
        .update
        .expect("B's reply broadcasts a delta");

    b.apply_remote(&da);
    a.apply_remote(&db);

    let seen = bodies(&a, &t);
    assert_eq!(seen, bodies(&b, &t), "concurrent replies diverged");
    assert_eq!(seen.len(), 3, "both replies survived");
    assert_eq!(seen[0], "first", "the seed message stays first");
}

#[test]
fn concurrent_edits_of_one_message_converge_character_wise() {
    // TOILE-FEAT-013: one author on two devices edits their own message. A
    // whole-string register would drop one edit in silence.
    let me = Id::<User>::mint();
    let mut a = ToileState::new();
    a.set_user_id(me);
    let t = comment_on(
        &mut a,
        CommentAnchor::Point(kurbo::Point::new(0.0, 0.0)),
        "typo",
        Instant::<Authored>::new(0),
    );

    let mut b = ToileState::new();
    b.set_user_id(me);
    b.apply_remote_snapshot(&a.export_snapshot());
    introduce(&mut b, &mut a);

    let da = a
        .handle_command(ToileCommand::EditComment {
            thread: t.clone(),
            message: Pos::<ThreadMessage>::ZERO,
            delta: insert_notes(0, "AAA"),
            ts: Instant::<Authored>::new(5),
        })
        .update
        .expect("device A's edit broadcasts a delta");
    let db = b
        .handle_command(ToileCommand::EditComment {
            thread: t.clone(),
            message: Pos::<ThreadMessage>::ZERO,
            delta: insert_notes(0, "BBB"),
            ts: Instant::<Authored>::new(6),
        })
        .update
        .expect("device B's edit broadcasts a delta");

    b.apply_remote(&da);
    a.apply_remote(&db);

    let merged = bodies(&a, &t);
    assert_eq!(merged, bodies(&b, &t), "concurrent body edits diverged");
    let marks = corrections(&a, &t);
    assert_eq!(marks, corrections(&b, &t), "the marks diverged");
    assert!(marks.iter().all(Option::is_some), "a correction is marked");
    let body = merged.first().cloned().unwrap_or_default();
    assert!(
        body.contains("AAA") && body.contains("BBB") && body.contains("typo"),
        "both edits and the original text must survive, got {body:?}"
    );
}

/// The time each message of `thread` was corrected at.
fn corrections(st: &ToileState, thread: &Id<Thread>) -> Vec<Option<Instant<Authored>>> {
    st.comment_thread(thread)
        .map(|t| t.messages.into_iter().map(|m| m.edited).collect())
        .unwrap_or_default()
}

/// The thread as the document holds it. Whose message is whose depends on the
/// user who reads, so two peers compare without it.
fn stored_thread(st: &ToileState, thread: &Id<Thread>) -> Option<crate::message::CommentThread> {
    let mut read = st.comment_thread(thread)?;
    for message in &mut read.messages {
        message.by = crate::message::WrittenBy::Another;
    }
    Some(read)
}

/// `TOILE-UI-565`: each user reads their own messages as theirs, and the
/// messages of another user as another's.
#[test]
fn a_reader_knows_their_own_messages() {
    use crate::message::WrittenBy::{Another, Me};
    let (mut a, mut b) = (ToileState::new(), ToileState::new());
    a.set_user_id(Id::<User>::mint());
    b.set_user_id(Id::<User>::mint());
    let at = Instant::<Authored>::new(1);
    let t = comment_on(&mut a, CommentAnchor::Point(Point::ZERO), "first", at);
    b.apply_remote_snapshot(&a.export_snapshot());
    introduce(&mut b, &mut a);
    let reply = b.handle_command(ToileCommand::ReplyComment {
        thread: t.clone(),
        body: "second".to_owned(),
        ts: Instant::<Authored>::new(2),
    });
    a.apply_remote(&reply.update.expect("the reply is a write"));
    let by = |st: &ToileState| -> Vec<_> {
        let thread = st.comment_thread(&t).expect("the thread");
        thread.messages.into_iter().map(|m| m.by).collect()
    };
    assert_eq!(by(&a), [Me, Another]);
    assert_eq!(by(&b), [Another, Me]);
}

/// `TOILE-FEAT-126`: a correction marks its message alone, and a later one
/// moves the mark. An edit that changes nothing marks nothing. A peer reads
/// the same marks.
#[test]
fn correcting_a_message_marks_it_as_edited() {
    let mut st = ToileState::new();
    st.set_user_id(Id::<User>::mint());
    let t = comment_on(
        &mut st,
        CommentAnchor::Point(Point::ZERO),
        "frist",
        Instant::<Authored>::new(1),
    );
    st.handle_command(ToileCommand::ReplyComment {
        thread: t.clone(),
        body: "second".to_owned(),
        ts: Instant::<Authored>::new(2),
    });
    let correct = |st: &mut ToileState, delta: TextDelta, at: u64| {
        st.handle_command(ToileCommand::EditComment {
            thread: t.clone(),
            message: Pos::<ThreadMessage>::ZERO,
            delta,
            ts: Instant::<Authored>::new(at),
        })
    };
    let silent = correct(&mut st, TextDelta::default(), 3);
    assert!(silent.update.is_none(), "an empty edit writes nothing");
    assert_eq!(corrections(&st, &t), [None, None]);
    for at in [4, 5] {
        correct(&mut st, insert_notes(0, "the "), at);
        assert_eq!(
            corrections(&st, &t),
            [Some(Instant::<Authored>::new(at)), None]
        );
    }
    let mut peer = ToileState::new();
    peer.apply_remote_snapshot(&st.export_snapshot());
    introduce(&mut peer, &mut st);
    assert_eq!(corrections(&peer, &t), corrections(&st, &t));
}

#[test]
fn editing_another_authors_message_is_refused() {
    // No rule says who may edit whose message
    // (`features/ambre-spec-toile-comments.md section 6`), so the engine allows
    // the one case that needs no rule: the author's own message.
    let mut a = ToileState::new();
    a.set_user_id(Id::<User>::mint());
    let t = comment_on(
        &mut a,
        CommentAnchor::Point(kurbo::Point::new(0.0, 0.0)),
        "mine",
        Instant::<Authored>::new(0),
    );

    let mut b = ToileState::new();
    b.set_user_id(Id::<User>::mint());
    b.apply_remote_snapshot(&a.export_snapshot());
    introduce(&mut b, &mut a);

    let out = b.handle_command(ToileCommand::EditComment {
        thread: t.clone(),
        message: Pos::<ThreadMessage>::ZERO,
        delta: insert_notes(0, "hijacked"),
        ts: Instant::<Authored>::new(5),
    });
    assert!(
        out.update.is_none(),
        "a refused edit must not mutate the doc"
    );
    assert_eq!(bodies(&b, &t), vec!["mine".to_owned()]);
    assert_eq!(corrections(&b, &t), [None]);
}

#[test]
fn concurrent_resolves_converge_and_keep_the_messages() {
    // TOILE-FEAT-015: resolving is idempotent and convergent, and it destroys
    // neither the thread nor its messages.
    let mut a = ToileState::new();
    a.set_user_id(Id::<User>::mint());
    let t = comment_on(
        &mut a,
        CommentAnchor::Point(kurbo::Point::new(0.0, 0.0)),
        "settled?",
        Instant::<Authored>::new(0),
    );

    let mut b = ToileState::new();
    b.set_user_id(Id::<User>::mint());
    b.apply_remote_snapshot(&a.export_snapshot());
    introduce(&mut b, &mut a);

    let da = a
        .handle_command(ToileCommand::ResolveThread {
            thread: t.clone(),
            state: ambre_core::ThreadState::Resolved,
        })
        .update
        .expect("A's resolve broadcasts a delta");
    let db = b
        .handle_command(ToileCommand::ResolveThread {
            thread: t.clone(),
            state: ambre_core::ThreadState::Resolved,
        })
        .update
        .expect("B's resolve broadcasts a delta");

    b.apply_remote(&da);
    a.apply_remote(&db);

    let ra = stored_thread(&a, &t).expect("A still holds the thread");
    let rb = stored_thread(&b, &t).expect("B still holds the thread");
    assert_eq!(ra, rb, "concurrent resolves diverged");
    assert_eq!(
        ra.resolved,
        ambre_core::ThreadState::Resolved,
        "the thread reads resolved on both peers"
    );
    assert_eq!(ra.messages.len(), 1, "resolving keeps the messages");

    // Idempotent: resolving an already-resolved thread writes nothing.
    let again = a.handle_command(ToileCommand::ResolveThread {
        thread: t.clone(),
        state: ambre_core::ThreadState::Resolved,
    });
    assert!(again.update.is_none(), "a redundant resolve is not a write");

    // Reopening restores the thread whole.
    a.handle_command(ToileCommand::ResolveThread {
        thread: t.clone(),
        state: ambre_core::ThreadState::Open,
    });
    let reopened = a.comment_thread(&t).expect("the thread survives a reopen");
    assert_eq!(reopened.resolved, ambre_core::ThreadState::Open);
    assert_eq!(reopened.messages.len(), 1);
}

#[test]
fn a_thread_survives_the_deletion_of_its_anchor_element() {
    // TOILE-FEAT-016 / TOILE-025: the element may come back through an undo.
    // Deleting the discussion because the drawing changed destroys the record of
    // why it changed. The board stops painting the pin, and that half belongs to
    // the derived viewport.
    let mut st = ToileState::new();
    st.set_user_id(Id::<User>::mint());
    let e = create_sticky(&mut st, Point::ZERO, "note");
    let t = comment_on(
        &mut st,
        CommentAnchor::Element(e.clone()),
        "about the note",
        Instant::<Authored>::new(0),
    );

    st.handle_command(ToileCommand::DeleteElements {
        ids: vec![e.clone()],
    });

    let thread = st
        .comment_thread(&t)
        .expect("the thread outlives its anchor");
    assert_eq!(thread.anchor, CommentAnchor::Element(e));
    assert_eq!(thread.messages.len(), 1);
    assert_eq!(st.comment_thread_ids(), vec![t]);
}

#[test]
fn undo_reverts_the_drawing_and_never_the_comment() {
    // TOILE-FEAT-017: Ctrl+Z reverts what the user drew. Withdrawing a message a
    // teammate has already read is a deletion nobody asked for.
    let mut st = ToileState::new();
    st.set_user_id(Id::<User>::mint());
    let e = create_sticky(&mut st, Point::ZERO, "note");
    let t = comment_on(
        &mut st,
        CommentAnchor::Element(e),
        "already read",
        Instant::<Authored>::new(0),
    );

    st.handle_command(ToileCommand::Undo);

    assert_eq!(
        st.element_count(),
        Count::<Elements>::ZERO,
        "undo reverts the last drawing action"
    );
    assert_eq!(
        bodies(&st, &t),
        vec!["already read".to_owned()],
        "the message stays on the board"
    );

    // The comment left no item of its own either: a second undo finds an empty
    // stack rather than the thread.
    let out = st.handle_command(ToileCommand::Undo);
    assert!(out.update.is_none(), "the undo stack holds no comment item");
    assert_eq!(bodies(&st, &t).len(), 1);
}

#[test]
fn replying_to_a_missing_thread_is_a_rejected_no_op() {
    let mut st = ToileState::new();
    st.set_user_id(Id::<User>::mint());
    let out = st.handle_command(ToileCommand::ReplyComment {
        thread: Id::<Thread>::from_text("ghost".to_owned()),
        body: "nobody".to_owned(),
        ts: Instant::<Authored>::new(0),
    });
    assert!(
        out.update.is_none(),
        "a rejected reply must not mutate the doc"
    );
    assert!(
        out.display
            .iter()
            .any(|e| matches!(e, ToileEvent::Error(ToileError::NoSuchThread(_)))),
    );
}

/// The pins the board would paint for the default camera.
fn pins(st: &ToileState) -> Vec<crate::logic::command::CommentPin> {
    st.debug_viewport().pins
}

/// The events one `ReadComments` answers.
fn read_comments(st: &mut ToileState, thread: Option<Id<Thread>>) -> Vec<ToileEvent> {
    let out = st.handle_command(ToileCommand::ReadComments { thread });
    assert!(out.update.is_none(), "a read must not mutate the doc");
    out.display
}

#[test]
fn a_fresh_thread_is_open_anchored_and_carries_its_first_message() {
    // TOILE-FEAT-070: the three clauses of a drop, read back off the document.
    let mut st = ToileState::new();
    st.set_user_id(Id::<User>::mint());
    let e = create_sticky(&mut st, Point::ZERO, "note");
    let t = comment_on(
        &mut st,
        CommentAnchor::Element(e.clone()),
        "the point",
        Instant::<Authored>::new(11),
    );

    let thread = st.comment_thread(&t).expect("the thread reads back");
    assert_eq!(
        thread.resolved,
        ambre_core::ThreadState::Open,
        "a dropped thread is open"
    );
    assert_eq!(thread.anchor, CommentAnchor::Element(e));
    assert_eq!(
        thread
            .messages
            .iter()
            .map(|m| m.body.clone())
            .collect::<Vec<_>>(),
        vec!["the point".to_owned()],
        "the thread carries the message it was dropped with"
    );
}

#[test]
fn a_reply_lands_at_the_end_of_the_thread() {
    // TOILE-FEAT-071: the rule is an order, not a count. A reply inserted before
    // an earlier one fails here.
    let mut st = ToileState::new();
    st.set_user_id(Id::<User>::mint());
    let t = comment_on(
        &mut st,
        CommentAnchor::Point(kurbo::Point::new(0.0, 0.0)),
        "one",
        Instant::<Authored>::new(0),
    );
    for body in ["two", "three"] {
        st.handle_command(ToileCommand::ReplyComment {
            thread: t.clone(),
            body: body.to_owned(),
            ts: Instant::<Authored>::new(0),
        });
    }
    assert_eq!(
        bodies(&st, &t),
        vec!["one".to_owned(), "two".to_owned(), "three".to_owned()]
    );
}

#[test]
fn correcting_a_message_leaves_its_neighbours_as_they_read() {
    // TOILE-FEAT-072: the frame half of a correction, which needs an untouched
    // neighbour to read back.
    let mut st = ToileState::new();
    st.set_user_id(Id::<User>::mint());
    let t = comment_on(
        &mut st,
        CommentAnchor::Point(kurbo::Point::new(0.0, 0.0)),
        "first",
        Instant::<Authored>::new(0),
    );
    st.handle_command(ToileCommand::ReplyComment {
        thread: t.clone(),
        body: "secnd".to_owned(),
        ts: Instant::<Authored>::new(0),
    });
    st.handle_command(ToileCommand::ReplyComment {
        thread: t.clone(),
        body: "third".to_owned(),
        ts: Instant::<Authored>::new(0),
    });

    // Correct the middle message: insert the missing letter.
    st.handle_command(ToileCommand::EditComment {
        thread: t.clone(),
        message: Pos::<ThreadMessage>::new(1),
        delta: TextDelta {
            at: Pos::<Char>::new(3),
            delete: Len::<Char>::ZERO,
            insert: "o".to_owned(),
        },
        ts: Instant::<Authored>::new(7),
    });

    assert_eq!(
        bodies(&st, &t),
        vec!["first".to_owned(), "second".to_owned(), "third".to_owned()],
        "only the corrected message changed"
    );
}

#[test]
fn a_reply_moves_neither_the_pin_nor_the_resolved_flag() {
    // TOILE-FEAT-073: writing in a thread touches the message list alone.
    let mut st = ToileState::new();
    st.set_user_id(Id::<User>::mint());
    let anchor = CommentAnchor::Point(kurbo::Point::new(12.0, -4.0));
    let t = comment_on(
        &mut st,
        anchor.clone(),
        "open it",
        Instant::<Authored>::new(0),
    );
    st.handle_command(ToileCommand::ResolveThread {
        thread: t.clone(),
        state: ambre_core::ThreadState::Resolved,
    });
    st.handle_command(ToileCommand::ReplyComment {
        thread: t.clone(),
        body: "one more".to_owned(),
        ts: Instant::<Authored>::new(0),
    });

    let thread = st.comment_thread(&t).expect("the thread reads back");
    assert_eq!(thread.anchor, anchor, "a reply does not move the pin");
    assert_eq!(
        thread.resolved,
        ambre_core::ThreadState::Resolved,
        "a reply does not reopen the thread"
    );
}

#[test]
fn a_resolve_keeps_every_message_body() {
    // TOILE-FEAT-074: a settled point stays readable. A resolve that blanked the
    // message it kept fails here.
    let mut st = ToileState::new();
    st.set_user_id(Id::<User>::mint());
    let t = comment_on(
        &mut st,
        CommentAnchor::Point(kurbo::Point::new(0.0, 0.0)),
        "why",
        Instant::<Authored>::new(0),
    );
    st.handle_command(ToileCommand::ReplyComment {
        thread: t.clone(),
        body: "because".to_owned(),
        ts: Instant::<Authored>::new(0),
    });
    st.handle_command(ToileCommand::ResolveThread {
        thread: t.clone(),
        state: ambre_core::ThreadState::Resolved,
    });
    assert_eq!(
        bodies(&st, &t),
        vec!["why".to_owned(), "because".to_owned()]
    );
}

#[test]
fn two_peers_answering_one_brand_new_thread_both_keep_their_reply() {
    // TOILE-FEAT-068: the birth seeding. A lazily created message list would let
    // each peer mint a rival container, and Loro would keep one.
    let mut a = ToileState::new();
    let mut b = ToileState::new();
    a.set_user_id(Id::<User>::mint());
    b.set_user_id(Id::<User>::mint());

    let t = comment_on(
        &mut a,
        CommentAnchor::Point(kurbo::Point::new(0.0, 0.0)),
        "seed",
        Instant::<Authored>::new(0),
    );
    b.apply_remote_snapshot(&a.export_snapshot());
    introduce(&mut b, &mut a);

    let ra = a.handle_command(ToileCommand::ReplyComment {
        thread: t.clone(),
        body: "from A".to_owned(),
        ts: Instant::<Authored>::new(0),
    });
    let rb = b.handle_command(ToileCommand::ReplyComment {
        thread: t.clone(),
        body: "from B".to_owned(),
        ts: Instant::<Authored>::new(0),
    });
    b.apply_remote(&ra.update.expect("A's reply broadcasts a delta"));
    a.apply_remote(&rb.update.expect("B's reply broadcasts a delta"));

    let merged = bodies(&a, &t);
    assert_eq!(merged, bodies(&b, &t), "both peers read the same thread");
    assert_eq!(merged.len(), 3, "neither reply wrote over the other");
    assert!(merged.contains(&"from A".to_owned()) && merged.contains(&"from B".to_owned()));
}

#[test]
fn a_pin_carries_its_place_its_count_and_its_state() {
    // TOILE-026: the board says where each pin sits, how many messages it holds
    // and whether anyone has closed it.
    let mut st = ToileState::new();
    st.set_user_id(Id::<User>::mint());
    let e = create_sticky(&mut st, Point::new(10.0, 20.0), "note");
    let on_element = comment_on(
        &mut st,
        CommentAnchor::Element(e),
        "about it",
        Instant::<Authored>::new(0),
    );
    st.handle_command(ToileCommand::ReplyComment {
        thread: on_element.clone(),
        body: "agreed".to_owned(),
        ts: Instant::<Authored>::new(0),
    });
    let on_board = comment_on(
        &mut st,
        CommentAnchor::Point(kurbo::Point::new(5.0, 6.0)),
        "here",
        Instant::<Authored>::new(0),
    );
    st.handle_command(ToileCommand::ResolveThread {
        thread: on_board.clone(),
        state: ambre_core::ThreadState::Resolved,
    });

    let pins = pins(&st);
    let element_pin = pins
        .iter()
        .find(|p| p.thread == on_element)
        .expect("the anchored thread has a pin");
    assert_eq!(element_pin.messages.get(), 2);
    assert_eq!(element_pin.resolved, ambre_core::ThreadState::Open);
    // The pin sits on the element it is about: its top-right corner.
    assert_eq!(element_pin.at, Point::new(90.0, 20.0));

    let board_pin = pins
        .iter()
        .find(|p| p.thread == on_board)
        .expect("the free-point thread has a pin");
    assert_eq!(board_pin.at, Point::new(5.0, 6.0));
    assert_eq!(board_pin.resolved, ambre_core::ThreadState::Resolved);
}

#[test]
fn a_pin_leaves_the_board_with_its_anchor_element() {
    // TOILE-025: a pin whose element is gone is not painted -- and the thread
    // itself stays, which `a_thread_survives_the_deletion_of_its_anchor_element`
    // holds.
    let mut st = ToileState::new();
    st.set_user_id(Id::<User>::mint());
    let e = create_sticky(&mut st, Point::ZERO, "note");
    let t = comment_on(
        &mut st,
        CommentAnchor::Element(e.clone()),
        "about it",
        Instant::<Authored>::new(0),
    );
    assert_eq!(pins(&st).len(), 1);

    st.handle_command(ToileCommand::DeleteElements { ids: vec![e] });

    assert!(pins(&st).is_empty(), "a dangling pin is not painted");
    assert_eq!(
        st.comment_thread_ids(),
        vec![t],
        "and the thread is untouched"
    );
}

#[test]
fn the_board_carries_no_body_and_a_read_carries_them_all() {
    // TOILE-205: opening a thread reads it. The pin type has no body field at
    // all, so the compiler holds half of this. The other half is that the read
    // answers with the bodies, and nothing else does.
    let mut st = ToileState::new();
    st.set_user_id(Id::<User>::mint());
    let t = comment_on(
        &mut st,
        CommentAnchor::Point(kurbo::Point::new(0.0, 0.0)),
        "the body",
        Instant::<Authored>::new(0),
    );

    // The board-wide list carries the opening line and the counts, no more.
    let list = read_comments(&mut st, None);
    let Some(ToileEvent::CommentList(rows)) = list.first() else {
        panic!("expected a CommentList, got {list:?}");
    };
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, t);
    assert_eq!(rows[0].messages.get(), 1);
    assert_eq!(rows[0].preview, "the body");

    // The whole thread, bodies included, only on an explicit read.
    let one = read_comments(&mut st, Some(t.clone()));
    let Some(ToileEvent::CommentThreadData(thread)) = one.first() else {
        panic!("expected a CommentThreadData, got {one:?}");
    };
    assert_eq!(thread.id, t);
    assert_eq!(thread.messages[0].body, "the body");

    // An unknown thread answers nothing rather than an empty thread.
    assert!(
        read_comments(&mut st, Some(Id::<Thread>::from_text("ghost".to_owned()))).is_empty(),
        "a missing thread answers nothing"
    );
}

// -----------------------------------------------------------------------------
// 2-peer CRDT convergence property test (DoD)
// -----------------------------------------------------------------------------

/// A local command a peer issues, parameterized over a small shared id pool.
/// The replay resolves that pool, so both peers can name each other's creations
/// after a sync round.
#[derive(Clone, Debug)]
enum PeerOp {
    Create {
        shape: ShapeKind,
        x: f64,
        y: f64,
    },
    /// Opens a thread, or corrects the first message of the first one. A
    /// message of the other peer refuses it (`TOILE-FEAT-096`).
    Comment {
        correct: bool,
        ts: u64,
    },
    MoveNth {
        nth: usize,
        dx: f64,
        dy: f64,
    },
    ResizeNth {
        nth: usize,
        w: f64,
        h: f64,
    },
    RotateNth {
        nth: usize,
        radians: f64,
    },
    /// One field of the style of an element, and of an arrow.
    RestyleNth {
        nth: usize,
        edit: LookEdit,
    },
    /// The line of an arrow: its kind, or what one end draws (`TOILE-379`).
    WireNth {
        nth: usize,
        edit: crate::message::WireEdit,
    },
    /// A shape drawn on the board (`TOILE-UI-554`).
    DrawShapeAt {
        shape: crate::message::DrawnShape,
        x: f64,
    },
    /// One shape made of two (`TOILE-FEAT-034`).
    CombineNth {
        op: BoolOp,
        i: usize,
        j: usize,
    },
    /// One field of the look of a text.
    FormatNth {
        nth: usize,
        bold: bool,
    },
    /// A press on the Bold of two texts, which reads what they hold.
    SwitchPair {
        i: usize,
        j: usize,
    },
    PlaceNth {
        nth: usize,
        field: PlaceField,
    },
    DeleteNth {
        nth: usize,
    },
    // The content of a frame and of a group, copied and removed as one.
    DuplicateNth {
        nth: usize,
    },
    CutNth {
        nth: usize,
    },
    /// One element and one arrow deleted together (`TOILE-351`).
    DeleteNodesNth {
        nth: usize,
    },
    ReorderNthToBack {
        nth: usize,
    },
    // Layers / children-heavy paths -- where concurrent `LoroMovableList`
    // ordering and derived-cache rebuilds are most likely to diverge.
    GroupNth {
        i: usize,
        j: usize,
    },
    UngroupNth {
        nth: usize,
    },
    ConnectNth {
        i: usize,
        j: usize,
    },
    Stroke {
        x: f64,
        y: f64,
    },
    // Presentation sequence -- concurrent `LoroMovableList<Id<Frame>>` reorders.
    CreateFrame {
        x: f64,
        y: f64,
    },
    /// An image element: its address feeds the picture cache an export
    /// lists its pictures from (`TOILE-IO-099`).
    CreateImage {
        x: f64,
        y: f64,
    },
    SetSlideOrderRot {
        by: usize,
    },
    // Frame membership -- the `children` writes the parent cache mirrors
    // (`TOILE-056`). A pick that is no frame answers no delta.
    FrameNth {
        frame: usize,
        nth: usize,
    },
    UnframeNth {
        nth: usize,
    },
    // Auto-layout spec -- concurrent edits of its fields, and clears, on a
    // shared frame. The direction past the last is a clear.
    LayOutNth {
        nth: usize,
        dir: u8,
        gap: f64,
    },
    // One place back or forth in the frame that lays the element out.
    StepNth {
        nth: usize,
        forth: bool,
    },
    // Reactions -- concurrent per-user entries on a shared target. Each
    // peer holds a distinct `Id<User>`, so two reactions on one target must both
    // survive and the derived count must converge.
    ReactNth {
        nth: usize,
        emoji: bool,
        weight: i32,
    },
    // Align / distribute -- one batch rewriting the coordinates of every live
    // element at once. Two peers aligning the same board concurrently write the
    // same registers, which is exactly where a batch could tear.
    AlignAll {
        op: u8,
    },
    // Adds a slide after the nth element, or the last slide of the show.
    AddSlideNth {
        nth: usize,
    },
    // Draws a frame over a part of the board, with what it holds.
    DrawFrameAt {
        x: u8,
        wide: u8,
    },
    // The advisory lock (`TOILE-033`): every later op on a locked element
    // must write nothing, on both peers alike.
    LockNth {
        nth: usize,
        locked: bool,
    },
}

/// An edit of one field of a style. A few values come back often, the default
/// ones among them, so a field also goes back to no key.
fn look_strategy() -> impl Strategy<Value = LookEdit> {
    let paint = prop_oneof![
        Just(None),
        Just(ElementStyle::default().fill),
        any::<u32>().prop_map(|bits| Some(Rgba::from_bits(bits))),
    ];
    (0u8..5, paint, 0u8..4).prop_map(|(field, paint, v)| {
        let length = Px::<StoredBoard>::new(f32::from(v));
        match field {
            0 => LookEdit::Fill(paint),
            1 => LookEdit::Stroke(paint),
            2 => LookEdit::StrokeWidth(length),
            3 => LookEdit::Opacity(ambre_core::Bounded::clamped(1.0 - 0.3 * f32::from(v))),
            _ => LookEdit::Corner(length),
        }
    })
}

/// An edit of the line of an arrow.
fn wire_strategy() -> impl Strategy<Value = crate::message::WireEdit> {
    use crate::message::{Cap, End, WireEdit};
    prop_oneof![
        proptest::sample::select(&[PathType::Straight, PathType::Elbow, PathType::Curved][..])
            .prop_map(WireEdit::Route),
        (any::<bool>(), any::<bool>()).prop_map(|(from, cap)| {
            WireEdit::Cap(
                if from { End::From } else { End::To },
                <Cap as ambre_core::Flag>::from_bool(cap),
            )
        }),
    ]
}

fn op_strategy() -> impl Strategy<Value = PeerOp> {
    prop_oneof![
        (
            proptest::sample::select(&CLOSED_SHAPES[..]),
            -200.0f64..200.0,
            -200.0f64..200.0
        )
            .prop_map(|(shape, x, y)| PeerOp::Create { shape, x, y }),
        (any::<bool>(), 0u64..100).prop_map(|(correct, ts)| PeerOp::Comment { correct, ts }),
        (0usize..6, -50.0f64..50.0, -50.0f64..50.0).prop_map(|(nth, dx, dy)| PeerOp::MoveNth {
            nth,
            dx,
            dy
        }),
        (0usize..6, 5.0f64..80.0, 5.0f64..80.0).prop_map(|(nth, w, h)| PeerOp::ResizeNth {
            nth,
            w,
            h
        }),
        (0usize..6, -3.0f64..3.0).prop_map(|(nth, radians)| PeerOp::RotateNth { nth, radians }),
        (0usize..6, look_strategy()).prop_map(|(nth, edit)| PeerOp::RestyleNth { nth, edit }),
        (0usize..6, wire_strategy()).prop_map(|(nth, edit)| PeerOp::WireNth { nth, edit }),
        (
            proptest::sample::select(
                &[
                    crate::message::DrawnShape::Rounded,
                    crate::message::DrawnShape::Line,
                    crate::message::DrawnShape::Flow(crate::message::FlowShape::Diamond),
                ][..]
            ),
            -200.0f64..200.0
        )
            .prop_map(|(shape, x)| PeerOp::DrawShapeAt { shape, x }),
        (
            proptest::sample::select(&[BoolOp::Union, BoolOp::Intersect, BoolOp::Subtract][..]),
            0usize..6,
            0usize..6
        )
            .prop_map(|(op, i, j)| PeerOp::CombineNth { op, i, j }),
        (0usize..6, any::<bool>()).prop_map(|(nth, bold)| PeerOp::FormatNth { nth, bold }),
        (0usize..6, 0usize..6).prop_map(|(i, j)| PeerOp::SwitchPair { i, j }),
        (0usize..6, 0u8..5, -80.0f64..80.0).prop_map(|(nth, field, v)| PeerOp::PlaceNth {
            nth,
            field: match field {
                0 => PlaceField::X(Px::new(v)),
                1 => PlaceField::Y(Px::new(v)),
                2 => PlaceField::Width(Px::new(v)),
                3 => PlaceField::Height(Px::new(v)),
                _ => PlaceField::Rotation(ambre_core::Radians::new(v)),
            },
        }),
        (0usize..6).prop_map(|nth| PeerOp::DeleteNth { nth }),
        (0usize..6).prop_map(|nth| PeerOp::ReorderNthToBack { nth }),
        (0usize..6, 0usize..6).prop_map(|(i, j)| PeerOp::GroupNth { i, j }),
        (0usize..6).prop_map(|nth| PeerOp::UngroupNth { nth }),
        (0usize..6, 0usize..6).prop_map(|(i, j)| PeerOp::ConnectNth { i, j }),
        (-200.0f64..200.0, -200.0f64..200.0).prop_map(|(x, y)| PeerOp::Stroke { x, y }),
        (-200.0f64..200.0, -200.0f64..200.0).prop_map(|(x, y)| PeerOp::CreateFrame { x, y }),
        (-200.0f64..200.0, -200.0f64..200.0).prop_map(|(x, y)| PeerOp::CreateImage { x, y }),
        (0usize..6).prop_map(|by| PeerOp::SetSlideOrderRot { by }),
        (0usize..6, 0usize..6).prop_map(|(frame, nth)| PeerOp::FrameNth { frame, nth }),
        (0usize..6).prop_map(|nth| PeerOp::UnframeNth { nth }),
        (0usize..6, 0u8..4, 0.0f64..24.0).prop_map(|(nth, dir, gap)| PeerOp::LayOutNth {
            nth,
            dir,
            gap
        }),
        (0usize..6, any::<bool>()).prop_map(|(nth, forth)| PeerOp::StepNth { nth, forth }),
        (0u8..8).prop_map(|op| PeerOp::AlignAll { op }),
        (0usize..6, any::<bool>(), -2i32..3).prop_map(|(nth, emoji, weight)| PeerOp::ReactNth {
            nth,
            emoji,
            weight
        }),
        (0usize..6, any::<bool>()).prop_map(|(nth, locked)| PeerOp::LockNth { nth, locked }),
        (0usize..6).prop_map(|nth| PeerOp::DuplicateNth { nth }),
        (0usize..6).prop_map(|nth| PeerOp::CutNth { nth }),
        (0usize..6).prop_map(|nth| PeerOp::DeleteNodesNth { nth }),
        (0usize..6).prop_map(|nth| PeerOp::AddSlideNth { nth }),
        (0u8..8, 1u8..8).prop_map(|(x, wide)| PeerOp::DrawFrameAt { x, wide }),
    ]
}

/// The element ids currently live on a peer, in a stable order (by id string) so
/// `nth` resolves identically regardless of insertion history.
fn live_ids(st: &ToileState) -> Vec<Id<Element>> {
    let mut ids: Vec<Id<Element>> = st
        .layer_order()
        .iter()
        .filter_map(|n| match n {
            NodeId::Element(e) => Some(e.clone()),
            NodeId::Connector(_) => None,
        })
        .collect();
    ids.sort();
    ids
}

/// Apply one op locally and return the CRDT delta it produced (if any) to relay.
fn apply_local(
    st: &mut ToileState,
    op: &PeerOp,
) -> Option<ambre_core::Payload<ambre_core::DeltaBytes>> {
    let ids = live_ids(st);
    let nth = |n: usize| ids.get(n % ids.len().max(1)).cloned();
    // The frame an op names, or another when it names no frame.
    let frames: Vec<_> = ids.iter().filter(|id| st.frame(id).is_some()).collect();
    let nth_frame = |n: usize| match nth(n) {
        Some(id) if frames.contains(&&id) => Some(id),
        _ => frames.get(n % frames.len().max(1)).map(|&id| id.clone()),
    };
    let out = match op {
        PeerOp::Comment { correct, ts } => {
            let ts = Instant::<Authored>::new(*ts);
            match st.comment_thread_ids().first() {
                Some(thread) if *correct => st.handle_command(ToileCommand::EditComment {
                    thread: thread.clone(),
                    message: Pos::<ThreadMessage>::ZERO,
                    delta: insert_notes(0, "so "),
                    ts,
                }),
                _ => st.handle_command(ToileCommand::CreateComment {
                    anchor: CommentAnchor::Point(Point::ZERO),
                    body: "a remark".to_owned(),
                    ts,
                }),
            }
        }
        PeerOp::Create { shape, x, y } => st.handle_command(ToileCommand::CreateElement {
            kind: ElementKind::Shape(*shape),
            at: Point::new(*x, *y),
            size: Size::new(20.0, 20.0),
            content: InitContent::None,
            fill: None,
            correlate: None,
        }),
        PeerOp::MoveNth { nth: n, dx, dy } => {
            let id = nth(*n)?;
            st.handle_command(ToileCommand::MoveElements {
                ids: vec![id],
                delta: Vec2::new(*dx, *dy),
            })
        }
        PeerOp::AlignAll { op } => {
            let op = [
                AlignOp::Left,
                AlignOp::HCenter,
                AlignOp::Right,
                AlignOp::Top,
                AlignOp::VCenter,
                AlignOp::Bottom,
                AlignOp::DistributeH,
                AlignOp::DistributeV,
            ][usize::from(*op) % 8];
            st.handle_command(ToileCommand::AlignElements {
                ids: ids.clone(),
                op,
            })
        }
        PeerOp::RestyleNth { nth: n, edit } => {
            let edits = vec![*edit];
            let arrows = st.connector_ids();
            // An odd pick styles an arrow, once the board holds one.
            match arrows.get(n % arrows.len().max(1)) {
                Some(arrow) if n % 2 == 1 => st.handle_command(ToileCommand::RestyleConnectors {
                    ids: vec![arrow.clone()],
                    edits,
                }),
                _ => st.handle_command(ToileCommand::RestyleElements {
                    ids: vec![nth(*n)?],
                    edits,
                }),
            }
        }
        PeerOp::WireNth { nth: n, edit } => {
            let arrows = st.connector_ids();
            let ids = vec![arrows.get(n % arrows.len().max(1))?.clone()];
            st.handle_command(ToileCommand::EditWires { ids, edit: *edit })
        }
        PeerOp::DrawShapeAt { shape, x } => st.handle_command(ToileCommand::DrawShape {
            shape: *shape,
            area: crate::message::DrawnArea {
                rect: Rect::new(*x, 0.0, *x + 60.0, 40.0),
                turn: ambre_core::Radians::ZERO,
            },
            correlate: None,
        }),
        PeerOp::CombineNth { op, i, j } => st.handle_command(ToileCommand::BooleanOp {
            op: *op,
            ids: vec![nth(*i)?, nth(*j)?],
            correlate: None,
        }),
        PeerOp::FormatNth { nth: n, bold } => {
            let weight = if *bold {
                ambre_core::Weight::Bold
            } else {
                ambre_core::Weight::Regular
            };
            st.handle_command(ToileCommand::FormatText {
                ids: vec![nth(*n)?],
                edit: crate::message::TextEdit::Weight(weight),
            })
        }
        PeerOp::SwitchPair { i, j } => st.handle_command(ToileCommand::SwitchText {
            ids: vec![nth(*i)?, nth(*j)?],
            edit: crate::message::TextEdit::Weight(ambre_core::Weight::Bold),
        }),
        PeerOp::PlaceNth { nth: n, field } => {
            let id = nth(*n)?;
            st.handle_command(ToileCommand::PlaceElement { id, field: *field })
        }
        PeerOp::DeleteNth { nth: n } => {
            let id = nth(*n)?;
            st.handle_command(ToileCommand::DeleteElements { ids: vec![id] })
        }
        PeerOp::DuplicateNth { nth: n } => {
            let id = nth(*n)?;
            st.handle_command(ToileCommand::DuplicateElements {
                ids: vec![id],
                delta: Vec2::new(16.0, 16.0),
            })
        }
        PeerOp::DeleteNodesNth { nth: n } => {
            let arrows = st.connector_ids();
            let arrow = arrows.get(n % arrows.len().max(1)).cloned();
            let nodes = std::iter::once(NodeId::Element(nth(*n)?))
                .chain(arrow.map(NodeId::Connector))
                .collect();
            st.handle_command(ToileCommand::DeleteNodes { nodes })
        }
        PeerOp::AddSlideNth { nth: n } => st.handle_command(ToileCommand::AddSlide {
            near: nth(*n),
            at: Point::ZERO,
            format: crate::message::SlideFormat::Wide,
        }),
        PeerOp::DrawFrameAt { x, wide } => {
            let x0 = f64::from(*x) * 40.0 - 80.0;
            st.handle_command(ToileCommand::DrawFrame {
                area: crate::message::FrameArea::Drawn(kurbo::Rect::new(
                    x0,
                    -100.0,
                    x0 + f64::from(*wide) * 80.0,
                    400.0,
                )),
                correlate: None,
            })
        }
        PeerOp::CutNth { nth: n } => {
            let id = nth(*n)?;
            st.handle_command(ToileCommand::CutElements { ids: vec![id] })
        }
        PeerOp::ReorderNthToBack { nth: n } => {
            let id = nth(*n)?;
            st.handle_command(ToileCommand::ReorderAll {
                nodes: vec![NodeId::Element(id)],
                to: ZTarget::Back,
            })
        }
        PeerOp::ResizeNth { nth: n, w, h } => {
            let id = nth(*n)?;
            st.handle_command(ToileCommand::ResizeElement {
                id,
                new: Rect::new(0.0, 0.0, *w, *h),
            })
        }
        PeerOp::RotateNth { nth: n, radians } => {
            let id = nth(*n)?;
            st.handle_command(ToileCommand::RotateElement {
                id,
                radians: ambre_core::Radians::new(*radians),
            })
        }
        PeerOp::GroupNth { i, j } => match (nth(*i), nth(*j)) {
            (Some(a), Some(b)) if a != b => {
                st.handle_command(ToileCommand::GroupElements { ids: vec![a, b] })
            }
            _ => return None,
        },
        PeerOp::UngroupNth { nth: n } => {
            let id = nth(*n)?;
            st.handle_command(ToileCommand::UngroupElements { groups: vec![id] })
        }
        PeerOp::ConnectNth { i, j } => match (nth(*i), nth(*j)) {
            (Some(a), Some(b)) => st.handle_command(ToileCommand::CreateConnector {
                from: a,
                from_anch: Anchor::Right,
                to: b,
                to_anch: Anchor::Left,
                path_type: PathType::Straight,
                arrows: EndCaps {
                    start: crate::message::Cap::Plain,
                    end: crate::message::Cap::Arrow,
                },
            }),
            _ => return None,
        },
        PeerOp::CreateFrame { x, y } => st.handle_command(ToileCommand::CreateElement {
            kind: ElementKind::Frame,
            at: Point::new(*x, *y),
            size: Size::new(200.0, 200.0),
            content: InitContent::None,
            fill: None,
            correlate: None,
        }),
        PeerOp::CreateImage { x, y } => st.handle_command(ToileCommand::CreateElement {
            kind: ElementKind::Image,
            at: Point::new(*x, *y),
            size: Size::new(60.0, 40.0),
            content: InitContent::Image(crate::logic::command::MediaRef::Stored(
                ambre_core::Validated::<ambre_core::ContentHash>::parse("cd".repeat(32))
                    .expect("a hash"),
            )),
            fill: None,
            correlate: None,
        }),
        PeerOp::FrameNth { frame, nth: n } => match (nth_frame(*frame), nth(*n)) {
            (Some(f), Some(id)) => st.handle_command(ToileCommand::SetFrameChildren {
                frame: f,
                add: vec![id],
                remove: vec![],
            }),
            _ => return None,
        },
        PeerOp::UnframeNth { nth: n } => {
            let id = nth(*n)?;
            st.handle_command(ToileCommand::RemoveFromFrames { ids: vec![id] })
        }
        PeerOp::SetSlideOrderRot { by } => {
            // Rotate the current live-id set to build a permutation, so concurrent
            // peers set overlapping-but-different slide orders (convergence).
            if ids.is_empty() {
                return None;
            }
            let k = by % ids.len();
            // Any live id, frame or not: a slide naming a non-frame is kept and
            // skipped at derivation.
            let mut order: Vec<Id<Frame>> = ids
                .iter()
                .map(|id| Id::<Frame>::from_text(id.as_str().to_owned()))
                .collect();
            order.rotate_left(k);
            st.handle_command(ToileCommand::SetSlideOrder { order })
        }
        PeerOp::LayOutNth { nth: n, dir, gap } => {
            let id = nth_frame(*n)?;
            let direction = match *dir {
                0 => Some(Direction::Horizontal),
                1 => Some(Direction::Vertical),
                2 => Some(Direction::Wrap),
                _ => None,
            };
            // The three modes of size, each on a third of the gaps.
            let sizing = match *gap {
                g if g < 8.0 => Sizing::Fixed,
                g if g < 16.0 => Sizing::Hug,
                _ => Sizing::Fill,
            };
            let rule = direction.map(|direction| AutoLayout {
                sizing,
                ..a_layout(direction, *gap)
            });
            st.lay_out(&Id::<Frame>::from_text(id.as_str().to_owned()), rule)
        }
        PeerOp::StepNth { nth: n, forth } => {
            let id = nth(*n)?;
            let step = if *forth {
                RankStep::Forth
            } else {
                RankStep::Back
            };
            st.handle_command(ToileCommand::StepInLayout { id, step })
        }
        PeerOp::ReactNth {
            nth: n,
            emoji: is_emoji,
            weight,
        } => {
            let id = nth(*n)?;
            let reaction = if *is_emoji {
                // A tiny emoji alphabet so distinct peers sometimes agree
                // (merged count) and sometimes differ (distinct rows).
                let set = ["up", "down", "heart"];
                emoji(set[(*weight).rem_euclid(3) as usize])
            } else {
                vote(*weight)
            };
            st.handle_command(react(id, reaction))
        }
        PeerOp::LockNth { nth: n, locked } => {
            let id = nth(*n)?;
            st.handle_command(ToileCommand::LockElements {
                ids: vec![id],
                lock: crate::message::LockState::locked_if(*locked),
            })
        }
        PeerOp::Stroke { x, y } => st.handle_command(ToileCommand::CommitStroke {
            points: vec![
                StrokePoint::full_pressure(
                    Px::<StoredBoard>::new(*x as f32),
                    Px::<StoredBoard>::new(*y as f32),
                ),
                StrokePoint::full_pressure(
                    Px::<StoredBoard>::new(*x as f32 + 10.0),
                    Px::<StoredBoard>::new(*y as f32 + 5.0),
                ),
            ],
            style: ElementStyle::default(),
        }),
    };
    out.update
}

/// A viewport wide enough to cull nothing, so `debug_viewport()` returns the
/// full derived paint set for cross-peer / rebuild comparison.
fn wide_viewport() -> crate::logic::index::Viewport {
    crate::logic::index::Viewport {
        center: Point::ZERO,
        zoom: ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(0.01),
        size: Size::new(2000.0, 2000.0),
    }
}

/// Two peers pinned to `peers`, which drive `ops_a` and `ops_b` in rounds. Each
/// round applies one op per peer locally, then hands each delta to the other
/// peer. Operations therefore target a partly-shared state. A final exchange of
/// snapshots settles a straggler. An op picks its target by rank among ids
/// that embed the peer. A found case therefore replays only under the same two
/// ids, so the two ids are pinned.
fn interleave(
    peers: (ambre_core::PeerId, ambre_core::PeerId),
    ops_a: &[PeerOp],
    ops_b: &[PeerOp],
) -> (ToileState, ToileState) {
    let mut a = ToileState::with_peer(peers.0);
    let mut b = ToileState::with_peer(peers.1);
    // Distinct canonical identities, as `SessionReady` would seed them. A
    // `ReactNth` on each peer then writes under its own key, and concurrent
    // reactions on one target must both survive. They are pinned too, so a
    // found case replays with the same reaction keys.
    a.set_user_id(Id::<User>::from_bytes([0xA1; 16]));
    b.set_user_id(Id::<User>::from_bytes([0xB2; 16]));
    introduce(&mut a, &mut b);
    let rounds = ops_a.len().max(ops_b.len());
    for i in 0..rounds {
        let da = ops_a.get(i).and_then(|op| apply_local(&mut a, op));
        let db = ops_b.get(i).and_then(|op| apply_local(&mut b, op));
        if let Some(d) = da {
            b.apply_remote(&d);
        }
        if let Some(d) = db {
            a.apply_remote(&d);
        }
    }
    for _ in 0..2 {
        let da = a.export_snapshot();
        let db = b.export_snapshot();
        b.apply_remote_snapshot(&da);
        a.apply_remote_snapshot(&db);
    }
    (a, b)
}

/// The derived caches a fresh engine rebuilds from `st`'s document.
fn rebuilt_caches(st: &ToileState) -> String {
    let mut fresh = ToileState::new();
    fresh
        .import_snapshot(&st.export_snapshot())
        .expect("a board this build wrote");
    fresh.debug_caches()
}

/// `TOILE-017`, `TOILE-271`: the history `two_peers_converge` found. Peer A frames
/// B's stroke, then deletes it while B concurrently sends it to the back. The
/// delete left the stroke on the frame's list. A's parent cache forgot the
/// link, while B and a rebuild kept it, so B still named the stroke framed. The
/// two ids are pinned in the order that put the stroke under both picks.
#[test]
fn a_delete_concurrent_with_a_reorder_leaves_no_frame_member_behind() {
    let ops_a = [
        PeerOp::FrameNth { frame: 0, nth: 3 },
        PeerOp::ReactNth {
            nth: 1,
            emoji: false,
            weight: -2,
        },
        PeerOp::CreateFrame { x: 190.8, y: -13.9 },
        PeerOp::FrameNth { frame: 3, nth: 2 },
        PeerOp::UngroupNth { nth: 4 },
        PeerOp::SetSlideOrderRot { by: 1 },
        PeerOp::DeleteNth { nth: 3 },
    ];
    let ops_b = [
        PeerOp::MoveNth {
            nth: 1,
            dx: -13.5,
            dy: 4.6,
        },
        PeerOp::MoveNth {
            nth: 1,
            dx: 16.5,
            dy: -22.5,
        },
        PeerOp::Stroke {
            x: -100.9,
            y: -177.5,
        },
        PeerOp::ConnectNth { i: 5, j: 1 },
        PeerOp::LayOutNth {
            nth: 1,
            dir: 1,
            gap: 6.7,
        },
        PeerOp::Create {
            shape: ShapeKind::Rect,
            x: 34.0,
            y: 126.7,
        },
        PeerOp::ReorderNthToBack { nth: 3 },
        PeerOp::SetSlideOrderRot { by: 5 },
        PeerOp::ConnectNth { i: 0, j: 4 },
        PeerOp::CreateFrame { x: 124.9, y: 138.9 },
        PeerOp::Stroke { x: 112.0, y: 184.4 },
        PeerOp::UngroupNth { nth: 4 },
    ];
    let peers = (
        ambre_core::PeerId::new(PEER_A),
        ambre_core::PeerId::new(PEER_B),
    );
    let (mut a, mut b) = interleave(peers, &ops_a, &ops_b);
    let live = live_ids(&a);
    assert_eq!(
        framed_of(&mut a, live.clone()),
        framed_of(&mut b, live),
        "frame membership diverged"
    );
    assert_eq!(a.debug_caches(), rebuilt_caches(&a), "peer A");
    assert_eq!(b.debug_caches(), rebuilt_caches(&b), "peer B");
}

/// Two peers that each add one rect to one frame, concurrently, leave the id
/// on the frame's list twice. A remove then takes every entry off, so the rect
/// leaves the frame, and each peer's caches equal a rebuild.
#[test]
fn a_remove_takes_every_entry_a_concurrent_add_left() {
    let mut a = ToileState::new();
    let frame = create_frame(&mut a, Point::ZERO, Size::new(200.0, 200.0));
    let rect = create_rect(&mut a, Point::new(310.0, 10.0), Size::new(20.0, 20.0));
    let mut b = ToileState::new();
    b.apply_remote_snapshot(&a.export_snapshot());
    introduce(&mut b, &mut a);
    let add = |st: &mut ToileState| {
        st.handle_command(ToileCommand::SetFrameChildren {
            frame: frame.clone(),
            add: vec![rect.clone()],
            remove: vec![],
        })
        .update
        .expect("a delta")
    };
    let from_a = add(&mut a);
    let from_b = add(&mut b);
    a.apply_remote(&from_b);
    b.apply_remote(&from_a);
    assert_eq!(
        a.membership_of(&frame),
        vec![rect.clone(), rect.clone()],
        "the merge holds both adds"
    );
    let removed = a
        .handle_command(ToileCommand::SetFrameChildren {
            frame: frame.clone(),
            add: vec![],
            remove: vec![rect.clone()],
        })
        .update
        .expect("a delta");
    b.apply_remote(&removed);
    for (name, st) in [("remover", &mut a), ("receiver", &mut b)] {
        assert_eq!(
            st.membership_of(&frame),
            Vec::<Id<Element>>::new(),
            "{name}"
        );
        assert_eq!(st.debug_caches(), rebuilt_caches(st), "{name}");
    }
}

/// An undo of a delete puts the id back on its frame's list. A peer that
/// took the member out and in again meanwhile left one entry of its own.
/// The history puts an element back by its value, and finds it already
/// listed, so the list names the member once. Each peer's caches still
/// equal a rebuild of its own document, and one remove takes the member out.
#[test]
fn an_undone_delete_after_a_concurrent_re_add_keeps_the_caches_whole() {
    let (mut a, mut b, frame, rect) = a_framed_rect_on_two_peers();
    let deleted = a
        .handle_command(ToileCommand::DeleteElements {
            ids: vec![rect.clone()],
        })
        .update
        .expect("a delta");
    let re_added = b
        .handle_command(ToileCommand::SetFrameChildren {
            frame: frame.clone(),
            add: vec![],
            remove: vec![rect.clone()],
        })
        .update
        .into_iter()
        .chain(
            b.handle_command(ToileCommand::SetFrameChildren {
                frame: frame.clone(),
                add: vec![rect.clone()],
                remove: vec![],
            })
            .update,
        )
        .collect::<Vec<_>>();
    for delta in &re_added {
        a.apply_remote(delta);
    }
    b.apply_remote(&deleted);
    let undone = a
        .handle_command(ToileCommand::Undo)
        .update
        .expect("a delta");
    b.apply_remote(&undone);
    for (name, st) in [("undoer", &mut a), ("peer", &mut b)] {
        assert_eq!(st.membership_of(&frame), vec![rect.clone()], "{name}");
        assert_eq!(st.debug_caches(), rebuilt_caches(st), "{name}");
    }
    let removed = b
        .handle_command(ToileCommand::SetFrameChildren {
            frame: frame.clone(),
            add: vec![],
            remove: vec![rect.clone()],
        })
        .update
        .expect("a delta");
    a.apply_remote(&removed);
    for (name, st) in [("undoer", &mut a), ("peer", &mut b)] {
        assert_eq!(
            st.membership_of(&frame),
            Vec::<Id<Element>>::new(),
            "{name}"
        );
        assert_eq!(st.debug_caches(), rebuilt_caches(st), "{name}");
    }
}

/// Two peers holding one frame and one rect, the rect a member of the frame.
fn a_framed_rect_on_two_peers() -> (ToileState, ToileState, Id<Element>, Id<Element>) {
    let mut a = ToileState::new();
    let frame = create_frame(&mut a, Point::ZERO, Size::new(200.0, 200.0));
    let rect = create_rect(&mut a, Point::new(10.0, 10.0), Size::new(20.0, 20.0));
    a.handle_command(ToileCommand::SetFrameChildren {
        frame: frame.clone(),
        add: vec![rect.clone()],
        remove: vec![],
    });
    let mut b = ToileState::new();
    b.apply_remote_snapshot(&a.export_snapshot());
    introduce(&mut b, &mut a);
    (a, b, frame, rect)
}

/// `TOILE-271`: deleting a framed element takes its id off the frame's list, on
/// the peer that deleted and on the peer that received the delta. Each peer's
/// caches then equal a rebuild of its own document.
#[test]
fn a_delete_takes_the_id_off_its_frame_list() {
    let (mut a, mut b, frame, rect) = a_framed_rect_on_two_peers();
    let delta = a
        .handle_command(ToileCommand::DeleteElements {
            ids: vec![rect.clone()],
        })
        .update
        .expect("a delta");
    b.apply_remote(&delta);
    for (name, st) in [("deleter", &mut a), ("receiver", &mut b)] {
        assert_eq!(
            st.membership_of(&frame),
            Vec::<Id<Element>>::new(),
            "{name}"
        );
        assert_eq!(st.debug_caches(), rebuilt_caches(st), "{name}");
    }
}

/// `TOILE-017`, found by `caches_match_a_full_rebuild`: a deleted frame keeps
/// its member on the board. The deleter's parent cache kept the link the
/// frame's list held, where the receiver and a rebuild dropped it.
#[test]
fn deleting_a_frame_drops_the_links_its_list_held() {
    let (mut a, mut b, frame, rect) = a_framed_rect_on_two_peers();
    let delta = a
        .handle_command(ToileCommand::DeleteElements {
            ids: vec![frame.clone()],
        })
        .update
        .expect("a delta");
    b.apply_remote(&delta);
    for (name, st) in [("deleter", &mut a), ("receiver", &mut b)] {
        assert!(st.bounds_of(&rect).is_some(), "{name}: the member stays");
        assert_eq!(st.debug_caches(), rebuilt_caches(st), "{name}");
    }
}

/// `TOILE-271`, found by `two_peers_converge`: deleting both members of a group
/// a frame holds prunes the group, and the frame's list drops the group too.
#[test]
fn a_pruned_group_leaves_its_frame_list() {
    let mut a = ToileState::new();
    let frame = create_frame(&mut a, Point::ZERO, Size::new(200.0, 200.0));
    let x = create_rect(&mut a, Point::new(10.0, 10.0), Size::new(20.0, 20.0));
    let y = create_rect(&mut a, Point::new(50.0, 10.0), Size::new(20.0, 20.0));
    a.handle_command(ToileCommand::SetFrameChildren {
        frame: frame.clone(),
        add: vec![x.clone(), y.clone()],
        remove: vec![],
    });
    let group = created_id(&a.handle_command(ToileCommand::GroupElements {
        ids: vec![x.clone(), y.clone()],
    }));
    assert_eq!(
        a.membership_of(&frame),
        vec![group],
        "the group took their place"
    );
    let mut b = ToileState::new();
    b.apply_remote_snapshot(&a.export_snapshot());
    introduce(&mut b, &mut a);
    let delta = a
        .handle_command(ToileCommand::DeleteElements { ids: vec![x, y] })
        .update
        .expect("a delta");
    b.apply_remote(&delta);
    for (name, st) in [("deleter", &mut a), ("receiver", &mut b)] {
        assert_eq!(
            st.membership_of(&frame),
            Vec::<Id<Element>>::new(),
            "{name}"
        );
        assert_eq!(st.debug_caches(), rebuilt_caches(st), "{name}");
    }
}

/// `TOILE-157`, found by `two_peers_converge`: ungrouping a group a
/// frame holds hands its children to the frame. The frame's list kept the dead
/// group and lost the children, and the caches disagreed with a rebuild.
#[test]
fn ungrouping_a_framed_group_hands_its_children_to_the_frame() {
    let mut a = ToileState::new();
    let frame = create_frame(&mut a, Point::ZERO, Size::new(200.0, 200.0));
    let x = create_rect(&mut a, Point::new(10.0, 10.0), Size::new(20.0, 20.0));
    let y = create_rect(&mut a, Point::new(50.0, 10.0), Size::new(20.0, 20.0));
    a.handle_command(ToileCommand::SetFrameChildren {
        frame: frame.clone(),
        add: vec![x.clone(), y.clone()],
        remove: vec![],
    });
    let group = created_id(&a.handle_command(ToileCommand::GroupElements {
        ids: vec![x.clone(), y.clone()],
    }));
    let mut b = ToileState::new();
    b.apply_remote_snapshot(&a.export_snapshot());
    introduce(&mut b, &mut a);
    let delta = a
        .handle_command(ToileCommand::UngroupElements {
            groups: vec![group],
        })
        .update
        .expect("a delta");
    b.apply_remote(&delta);
    for (name, st) in [("ungrouper", &mut a), ("receiver", &mut b)] {
        assert_eq!(
            st.membership_of(&frame),
            vec![x.clone(), y.clone()],
            "{name}"
        );
        assert_eq!(st.debug_caches(), rebuilt_caches(st), "{name}");
    }
}

/// `TOILE-011`: the clamp lifts a framed group alone, so its children still
/// paint below the frame. When the group goes, the frame takes them, and they
/// must then paint above it on both peers. The clamp lands in the ungroup's
/// commit, so one undo restores the group, its frame link and the paint order.
#[test]
fn an_ungroup_into_a_frame_lifts_the_children_above_it() {
    let mut a = ToileState::new();
    let x = create_rect(&mut a, Point::new(10.0, 10.0), Size::new(20.0, 20.0));
    let y = create_rect(&mut a, Point::new(50.0, 10.0), Size::new(20.0, 20.0));
    let frame = create_frame(&mut a, Point::ZERO, Size::new(200.0, 200.0));
    let group = created_id(&a.handle_command(ToileCommand::GroupElements {
        ids: vec![x.clone(), y.clone()],
    }));
    a.handle_command(ToileCommand::SetFrameChildren {
        frame: frame.clone(),
        add: vec![group.clone()],
        remove: vec![],
    });
    let before = a.layer_order().to_vec();
    let mut b = ToileState::new();
    b.apply_remote_snapshot(&a.export_snapshot());
    introduce(&mut b, &mut a);
    let delta = a
        .handle_command(ToileCommand::UngroupElements {
            groups: vec![group.clone()],
        })
        .update
        .expect("a delta");
    b.apply_remote(&delta);
    for (name, st) in [("ungrouper", &a), ("receiver", &b)] {
        let order = st.layer_order();
        let idx = |id: &Id<Element>| order.iter().position(|n| n == &NodeId::Element(id.clone()));
        assert_eq!(
            st.membership_of(&frame),
            vec![x.clone(), y.clone()],
            "{name}"
        );
        assert!(
            idx(&frame) < idx(&x),
            "{name}: x under its frame in {order:?}"
        );
        assert!(
            idx(&frame) < idx(&y),
            "{name}: y under its frame in {order:?}"
        );
    }
    a.handle_command(ToileCommand::Undo);
    assert_eq!(a.membership_of(&frame), vec![group.clone()]);
    assert_eq!(a.membership_of(&group), vec![x, y]);
    assert_eq!(a.layer_order(), before);
    assert_eq!(a.debug_caches(), rebuilt_caches(&a));
}

/// `TOILE-272`: B frames an element while A deletes it, so the merged list
/// names an element neither peer holds. A board an earlier build stored holds
/// the same entry, since its delete left every frame list alone. Each peer, and
/// a fresh load of the stored bytes, names no member and keeps caches equal to
/// a rebuild.
#[test]
fn a_frame_entry_for_a_deleted_element_names_no_member() {
    let (mut a, mut b, frame, _) = a_framed_rect_on_two_peers();
    let other = create_rect(&mut a, Point::new(350.0, 50.0), Size::new(20.0, 20.0));
    b.apply_remote_snapshot(&a.export_snapshot());
    introduce(&mut b, &mut a);
    let da = a
        .handle_command(ToileCommand::DeleteElements {
            ids: vec![other.clone()],
        })
        .update
        .expect("a delta");
    let db = b
        .handle_command(ToileCommand::SetFrameChildren {
            frame: frame.clone(),
            add: vec![other.clone()],
            remove: vec![],
        })
        .update
        .expect("a delta");
    b.apply_remote(&da);
    a.apply_remote(&db);
    let mut stored = ToileState::new();
    stored
        .import_snapshot(&a.export_snapshot())
        .expect("a board with a dangling member loads");
    for (name, st) in [
        ("deleter", &mut a),
        ("framer", &mut b),
        ("stored", &mut stored),
    ] {
        assert!(
            st.membership_of(&frame).contains(&other),
            "{name}: the entry"
        );
        assert_eq!(
            framed_of(st, vec![other.clone()]),
            Vec::<Id<Element>>::new(),
            "{name}"
        );
        assert_eq!(st.debug_caches(), rebuilt_caches(st), "{name}");
    }
}

/// The two peer ids the regression above replays under.
const PEER_A: u64 = 2;
/// See [`PEER_A`].
const PEER_B: u64 = 1;

/// The pair of peer ids a case runs under, both orders drawn, so a found case
/// carries its order and replays.
fn peers_strategy() -> impl Strategy<Value = (ambre_core::PeerId, ambre_core::PeerId)> {
    let (a, b) = (
        ambre_core::PeerId::new(PEER_A),
        ambre_core::PeerId::new(PEER_B),
    );
    prop_oneof![Just((a, b)), Just((b, a))]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn two_peers_converge(ops_a in proptest::collection::vec(op_strategy(), 0..20),
                          ops_b in proptest::collection::vec(op_strategy(), 0..20),
                          peers in peers_strategy()) {
        let (mut a, mut b) = interleave(peers, &ops_a, &ops_b);

        // Each peer's incremental caches equal a rebuild of its own document.
        prop_assert_eq!(a.debug_caches(), rebuilt_caches(&a), "peer A diverged from a rebuild");
        prop_assert_eq!(b.debug_caches(), rebuilt_caches(&b), "peer B diverged from a rebuild");

        // Identical derived caches.
        let mut la: Vec<_> = live_ids(&a);
        let mut lb: Vec<_> = live_ids(&b);
        la.sort();
        lb.sort();
        prop_assert_eq!(&la, &lb, "element populations diverged");

        for id in &la {
            prop_assert_eq!(
                a.bounds_of(id), b.bounds_of(id),
                "bounds diverged for {:?}", id
            );
        }

        // Identical z-order.
        prop_assert_eq!(a.layer_order(), b.layer_order(), "layer order diverged");
        // No write, local or merged, lists a node twice (`TOILE-060`).
        for st in [&a, &b] {
            let raw = st.debug_raw_layers();
            let distinct: ambre_core::hash::HashSet<&String> = raw.iter().collect();
            prop_assert_eq!(distinct.len(), raw.len(), "a node is listed twice: {:?}", raw);
        }

        // Identical frame membership, read from each peer's parent cache.
        prop_assert_eq!(
            framed_of(&mut a, la.clone()),
            framed_of(&mut b, la.clone()),
            "frame membership diverged"
        );

        // Identical threads, with the time each message was corrected at.
        let threads = |st: &ToileState| -> Vec<_> {
            st.comment_thread_ids().iter().map(|id| stored_thread(st, id)).collect()
        };
        prop_assert_eq!(threads(&a), threads(&b), "the comments diverged");

        // Identical slide sequence: concurrent `SetSlideOrder` reorders must
        // converge on the shared `LoroMovableList<Id<Frame>>`.
        prop_assert_eq!(a.slide_order(), b.slide_order(), "slide order diverged");

        // Identical auto-layout spec on every surviving element: concurrent
        // Layout edits converge, one register per field.
        for id in &la {
            let frame = Id::<Frame>::from_text(id.as_str().to_owned());
            prop_assert_eq!(
                a.auto_layout(&frame), b.auto_layout(&frame),
                "auto-layout spec diverged for {:?}", id
            );
        }

        // Identical derived reaction count on every surviving target: concurrent
        // per-user reactions converge and no vote is double-counted.
        for id in &la {
            prop_assert_eq!(
                shared_counts(&a, id), shared_counts(&b, id),
                "reaction counts diverged for {:?}", id
            );
        }

        // Comprehensive check: the full derived paint set (elements + routed
        // connectors + group union bounds) must match under an identical, wide
        // viewport. Debug equality captures every DisplayNode field.
        a.handle_command(ToileCommand::SetViewport(wide_viewport()));
        b.handle_command(ToileCommand::SetViewport(wide_viewport()));
        prop_assert_eq!(
            format!("{:?}", shared_viewport(&a)),
            format!("{:?}", shared_viewport(&b)),
            "derived paint set diverged"
        );
    }

    /// `TOILE-092`: a peer that receives every change as a delta refreshes only
    /// what each delta touched. It still holds the caches a full rebuild of the
    /// same document gives.
    #[test]
    fn a_remote_refresh_matches_a_full_rebuild(
        ops in proptest::collection::vec(op_strategy(), 0..40)
    ) {
        let mut a = ToileState::new();
        a.set_user_id(Id::<User>::mint());
        let mut b = ToileState::new();
        b.apply_remote_snapshot(&a.export_snapshot());
        introduce(&mut b, &mut a);
        for op in &ops {
            if let Some(d) = apply_local(&mut a, op) {
                b.apply_remote(&d);
            }
        }
        let mut c = ToileState::new();
        c.import_snapshot(&b.export_snapshot()).expect("a board this build wrote");
        prop_assert_eq!(b.debug_caches(), c.debug_caches(), "the refresh diverged");
    }

    /// The invariant beyond the isolated `SpatialIndex`. Every derived cache
    /// `ToileState` holds (bounds, layers, group unions, routed connectors) must
    /// equal what a full rebuild from the CRDT snapshot produces. Only
    /// `apply_remote` feeds `b`, which is the `rebuild_caches` path, so this
    /// asserts incremental == rebuild across the whole command surface.
    #[test]
    fn caches_match_a_full_rebuild(ops in proptest::collection::vec(op_strategy(), 0..40)) {
        let mut a = ToileState::new();
        // Seed an identity so `ReactNth` ops actually write (else a no-op), so the
        // rebuilt peer `b` exercises the reactions map on the snapshot path too.
        let user = Id::<User>::mint();
        a.set_user_id(user);
        for op in &ops {
            let _ = apply_local(&mut a, op);
        }
        // The rebuild is of the same member, so it knows their own vote.
        let mut b = ToileState::new();
        b.set_user_id(user);
        b.apply_remote_snapshot(&a.export_snapshot());
        introduce(&mut b, &mut a);

        a.handle_command(ToileCommand::SetViewport(wide_viewport()));
        b.handle_command(ToileCommand::SetViewport(wide_viewport()));

        // Every cache the engine keeps, the parent cache included.
        prop_assert_eq!(a.debug_caches(), b.debug_caches(), "caches diverged from a rebuild");
        prop_assert_eq!(a.element_count(), b.element_count(), "element count diverged from rebuild");
        prop_assert_eq!(a.layer_order(), b.layer_order(), "layers diverged from rebuild");
        // The parent cache: the group each painted element names is in the
        // paint set below, and frame membership is read here.
        let live = live_ids(&a);
        prop_assert_eq!(
            framed_of(&mut a, live.clone()),
            framed_of(&mut b, live),
            "frame membership diverged from rebuild"
        );
        prop_assert_eq!(
            format!("{:?}", a.debug_viewport()),
            format!("{:?}", b.debug_viewport()),
            "derived caches diverged from a full rebuild"
        );
    }
}

// -----------------------------------------------------------------------------
// A command that names nothing answers an error
// -----------------------------------------------------------------------------

/// `TOILE-194`: a move naming an element the board does not hold answers an
/// error, not a silent skip.
#[test]
fn a_move_naming_a_missing_element_answers_an_error() {
    let mut st = ToileState::new();
    let out = st.handle_command(ToileCommand::MoveElements {
        ids: vec![Id::<Element>::from_text("ghost".to_owned())],
        delta: Vec2::new(1.0, 1.0),
    });
    assert!(matches!(
        out.display.as_slice(),
        [ToileEvent::Error(ToileError::NoSuchElement(_))]
    ));
}

/// `TOILE-194`: a restyle naming a missing element answers an error.
#[test]
fn a_restyle_naming_a_missing_element_answers_an_error() {
    let mut st = ToileState::new();
    let out = st.handle_command(ToileCommand::RestyleElements {
        ids: vec![Id::<Element>::from_text("ghost".to_owned())],
        edits: LookEdit::all_of(&ElementStyle::default()),
    });
    assert!(matches!(
        out.display.as_slice(),
        [ToileEvent::Error(ToileError::NoSuchElement(_))]
    ));
}

/// Two boards that hold one snapshot of `a`, each as a peer of its own.
fn twin_of(a: &ToileState) -> ToileState {
    let mut b = ToileState::with_peer(ambre_core::PeerId::new(2));
    b.import_snapshot(&a.export_snapshot())
        .expect("a snapshot this build wrote reads back");
    b
}

/// `TOILE-018`, `TOILE-163`: two users change two fields of one element at the
/// same moment, and both changes stay. So do they on an arrow, and between a
/// field of the look and one of the text. An undo takes back the field of its
/// user alone.
#[test]
fn two_fields_changed_at_once_both_stay() {
    let mut a = ToileState::with_peer(ambre_core::PeerId::new(1));
    let arrow = create_connector(&mut a);
    let id = live_ids(&a)[0].clone();
    let mut b = twin_of(&a);
    let red = Some(Rgba::from_bits(0xFF00_00FF));
    let wide = Px::<StoredBoard>::new(8.0);
    let shape = vec![id.clone()];
    let (fill, width) = (LookEdit::Fill(red), LookEdit::StrokeWidth(wide));

    let of_a = [
        ToileCommand::RestyleConnectors {
            ids: vec![arrow.clone()],
            edits: vec![LookEdit::Stroke(red)],
        },
        ToileCommand::RestyleElements {
            ids: shape.clone(),
            edits: vec![fill],
        },
    ]
    .map(|cmd| a.handle_command(cmd).update.expect("a delta"));
    let of_b = [
        ToileCommand::RestyleConnectors {
            ids: vec![arrow.clone()],
            edits: vec![width],
        },
        ToileCommand::FormatText {
            ids: shape.clone(),
            edit: crate::message::TextEdit::Slant(ambre_core::Slant::Italic),
        },
        ToileCommand::RestyleElements {
            ids: shape,
            edits: vec![width],
        },
    ]
    .map(|cmd| b.handle_command(cmd).update.expect("a delta"));
    of_b.iter().for_each(|delta| drop(a.apply_remote(delta)));
    of_a.iter().for_each(|delta| drop(b.apply_remote(delta)));

    for st in [&a, &b] {
        let style = st.style_of(&id);
        assert_eq!((style.fill, style.stroke_w), (red, wide));
        assert_eq!(style.font.italic, ambre_core::Slant::Italic);
        let style = conn_style(st, &arrow);
        assert_eq!((style.stroke, style.stroke_w), (red, wide));
    }

    let undo = a
        .handle_command(ToileCommand::Undo)
        .update
        .expect("a delta");
    b.apply_remote(&undo);
    for st in [&a, &b] {
        let style = st.style_of(&id);
        assert_eq!(style.fill, ElementStyle::default().fill, "one undo");
        assert_eq!(style.stroke_w, wide, "the field of the other user");
        assert_eq!(style.font.italic, ambre_core::Slant::Italic);
    }
}

/// `TOILE-228`: two users who write one field at the same moment read one of
/// the two values, on both screens. A field put back at the default is a
/// value like another.
#[test]
fn one_field_written_twice_at_once_keeps_one_value() {
    let default = ElementStyle::default().fill;
    for back in [Some(Rgba::from_bits(0x0000_FFFF)), default, None] {
        let mut a = ToileState::with_peer(ambre_core::PeerId::new(1));
        let id = create_rect(&mut a, Point::ZERO, Size::new(10.0, 10.0));
        let fill = |st: &mut ToileState, fill| {
            st.handle_command(ToileCommand::RestyleElements {
                ids: vec![id.clone()],
                edits: vec![LookEdit::Fill(fill)],
            })
            .update
            .expect("a delta")
        };
        fill(&mut a, Some(Rgba::from_bits(0x00FF_00FF)));
        let mut b = twin_of(&a);
        let red = Some(Rgba::from_bits(0xFF00_00FF));
        let (da, db) = (fill(&mut a, red), fill(&mut b, back));
        a.apply_remote(&db);
        b.apply_remote(&da);
        let got = a.style_of(&id).fill;
        assert_eq!(got, b.style_of(&id).fill, "the two screens agree");
        assert!(got == red || got == back, "{got:?}");
    }
}

/// `TOILE-201`: a delete naming a missing element answers an error.
#[test]
fn a_delete_naming_a_missing_element_answers_an_error() {
    let mut st = ToileState::new();
    let out = st.handle_command(ToileCommand::DeleteElements {
        ids: vec![Id::<Element>::from_text("ghost".to_owned())],
    });
    assert!(matches!(
        out.display.as_slice(),
        [ToileEvent::Error(ToileError::NoSuchElement(_))]
    ));
}

/// `TOILE-055`: a group of one refuses loudly, not in silence.
#[test]
fn a_group_of_one_answers_an_error() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let out = st.handle_command(ToileCommand::GroupElements { ids: vec![a] });
    assert!(matches!(
        out.display.as_slice(),
        [ToileEvent::Error(ToileError::GroupNeedsTwo)]
    ));
}

/// `TOILE-159`: ungrouping an id that is not a group refuses loudly.
#[test]
fn an_ungroup_of_a_non_group_answers_an_error() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let out = st.handle_command(ToileCommand::UngroupElements { groups: vec![a] });
    assert!(matches!(
        out.display.as_slice(),
        [ToileEvent::Error(ToileError::NotAGroup(_))]
    ));
}

/// `TOILE-FEAT-060`: a reaction on a target the board no longer holds answers
/// an error instead of storing an entry nothing will render.
#[test]
fn a_reaction_on_a_missing_target_answers_an_error() {
    let mut st = ToileState::new();
    st.set_user_id(Id::<User>::mint());
    let out = st.handle_command(react(
        Id::<Element>::from_text("ghost".to_owned()),
        emoji("thumbsup"),
    ));
    assert!(matches!(
        out.display.as_slice(),
        [ToileEvent::Error(ToileError::NoSuchElement(_))]
    ));
}

/// `TOILE-214`: a remote change that cannot be imported reports a distinct
/// import failure, never a `NoSuchElement` with an empty id.
#[test]
fn a_remote_change_that_cannot_import_reports_an_import_failure() {
    let mut st = ToileState::new();
    let events = st.apply_remote(&b"not a loro delta".to_vec().into());
    assert!(matches!(
        events.as_slice(),
        [ToileEvent::Error(ToileError::RemoteImportFailed)]
    ));
}

/// `TOILE-215`: one failed delta of a batch reports the failure while the
/// surviving deltas still merge.
#[test]
fn a_batch_with_one_failed_delta_reports_the_failure() {
    let mut src = ToileState::new();
    let out = src.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Rect),
        at: Point::ZERO,
        size: Size::new(10.0, 10.0),
        content: InitContent::None,
        fill: None,
        correlate: None,
    });
    let good = out.update.expect("a create carries a delta");

    let mut st = ToileState::new();
    let events = st.apply_remote_batch(&[good, b"garbage".to_vec().into()]);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, ToileEvent::Error(ToileError::RemoteImportFailed)))
    );
    assert_eq!(
        st.element_count(),
        Count::<Elements>::new(1),
        "the surviving delta still merges"
    );
}

// -----------------------------------------------------------------------------
// Connectors and paths held (`toile-connectors`, `toile-vector-paths`,
// `toile-auto-layout`, `toile-freehand`)
// -----------------------------------------------------------------------------

/// The paint position of one node, or a panic when it is not in the order.
fn order_of(st: &ToileState, node: &NodeId) -> usize {
    st.layer_order()
        .iter()
        .position(|n| n == node)
        .expect("the node is in the paint order")
}

/// `TOILE-007`: a peer deleting an endpoint while another joins it leaves
/// the arrow dangling on both boards, its record whole on each.
#[test]
fn an_arrow_whose_end_a_peer_deleted_keeps_its_record() {
    let mut a = ToileState::with_peer(ambre_core::PeerId::new(1));
    let from = create_rect(&mut a, Point::ZERO, Size::new(10.0, 10.0));
    let to = create_rect(&mut a, Point::new(100.0, 0.0), Size::new(10.0, 10.0));
    let mut b = ToileState::with_peer(ambre_core::PeerId::new(2));
    b.apply_remote_snapshot(&a.export_snapshot());
    introduce(&mut b, &mut a);
    let conn = connect(&mut a, from.clone(), to.clone());
    let joined = a.connector_of(&conn).expect("the arrow is stored");
    let gone = b.handle_command(ToileCommand::DeleteElements {
        ids: vec![to.clone()],
    });
    a.apply_remote(&gone.update.expect("a delete writes"));
    b.apply_remote_snapshot(&a.export_snapshot());
    introduce(&mut b, &mut a);
    for peer in [&a, &b] {
        assert_eq!(peer.connector_ids(), vec![conn.clone()], "not destroyed");
        assert_eq!(peer.connector_of(&conn).as_ref(), Some(&joined));
        assert_eq!(connector_node_count(peer), 0, "dangling, so not painted");
    }
}

/// `TOILE-043`: an arrow sits in the one paint order, so a reorder can put
/// it behind the elements it joins.
#[test]
fn an_arrow_goes_behind_an_element() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(100.0, 0.0), Size::new(10.0, 10.0));
    let conn = connect(&mut st, a.clone(), b.clone());
    st.handle_command(ToileCommand::ReorderAll {
        nodes: vec![NodeId::Connector(conn.clone())],
        to: ZTarget::Back,
    });
    assert_eq!(
        st.layer_order(),
        &[
            NodeId::Connector(conn),
            NodeId::Element(a),
            NodeId::Element(b)
        ]
    );
}

/// `TOILE-168`: a create naming an element the board does not hold is
/// refused, and writes nothing.
#[test]
fn a_create_to_a_missing_element_is_refused() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let order = st.layer_order().to_vec();
    let ghost = Id::<Element>::from_text("ffff_0000".to_owned());
    for (from, to) in [(a.clone(), ghost.clone()), (ghost.clone(), a.clone())] {
        let out = st.handle_command(ToileCommand::CreateConnector {
            from,
            from_anch: Anchor::Right,
            to,
            to_anch: Anchor::Left,
            path_type: PathType::Straight,
            arrows: EndCaps {
                start: crate::message::Cap::Plain,
                end: crate::message::Cap::Arrow,
            },
        });
        assert!(out.update.is_none(), "a refused create writes nothing");
        assert!(matches!(
            out.display.as_slice(),
            [ToileEvent::Error(ToileError::NoSuchElement(id))] if id == &ghost
        ));
    }
    assert!(st.connector_ids().is_empty());
    assert_eq!(st.layer_order(), order.as_slice());
}

/// `TOILE-169`: a create puts the arrow at the top of the paint order.
#[test]
fn a_new_arrow_lands_on_top() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(100.0, 0.0), Size::new(10.0, 10.0));
    create_rect(&mut st, Point::new(200.0, 0.0), Size::new(10.0, 10.0));
    let conn = connect(&mut st, a, b);
    assert_eq!(st.layer_order().last(), Some(&NodeId::Connector(conn)));
    assert_eq!(st.layer_order().len(), 4);
}

/// `TOILE-171`, `TOILE-238`, `TOILE-173`: a re-aim moves the named end and
/// nothing else. The other end, the path kind, the caps and the paint
/// position read back as they were.
#[test]
fn a_re_aim_moves_only_the_named_end() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(100.0, 0.0), Size::new(10.0, 10.0));
    let c = create_rect(&mut st, Point::new(0.0, 100.0), Size::new(10.0, 10.0));
    let conn = connect(&mut st, a, b);
    let node = NodeId::Connector(conn.clone());
    let before = st.connector_of(&conn).expect("stored");
    let at = order_of(&st, &node);
    st.handle_command(ToileCommand::RetargetConnector {
        id: conn.clone(),
        endpoint: End::To,
        to: c.clone(),
        anch: Anchor::Top,
    });
    let after = st.connector_of(&conn).expect("stored");
    assert_eq!((after.to.clone(), after.to_anch), (c, Anchor::Top));
    assert_eq!(
        (after.from.clone(), after.from_anch),
        (before.from.clone(), before.from_anch),
        "the other end stays"
    );
    assert_eq!(after.path_type, before.path_type);
    assert_eq!(after.arrows, before.arrows);
    assert_eq!(order_of(&st, &node), at, "the paint position stays");
}

/// `TOILE-174`: re-aiming an arrow nobody minted answers an error and
/// leaves the document as it was.
#[test]
fn re_aiming_an_unknown_arrow_changes_nothing() {
    let mut st = ToileState::new();
    let a = create_rect(&mut st, Point::ZERO, Size::new(10.0, 10.0));
    let before = st.crdt().oplog_vv();
    let out = st.handle_command(ToileCommand::RetargetConnector {
        id: Id::<Connector>::from_text("ffff_0000".to_owned()),
        endpoint: End::From,
        to: a,
        anch: Anchor::Left,
    });
    assert!(out.update.is_none());
    assert!(matches!(
        out.display.as_slice(),
        [ToileEvent::Error(ToileError::NoSuchConnector(id))] if id.as_str() == "ffff_0000"
    ));
    assert_eq!(st.crdt().oplog_vv(), before, "nothing was written");
}

/// `TOILE-UI-348`: a caption write changes the caption alone. The ends, the
/// path kind, the caps and the paint position read back as they were.
#[test]
fn a_caption_changes_nothing_else_on_the_arrow() {
    let mut st = ToileState::new();
    let conn = create_connector(&mut st);
    let node = NodeId::Connector(conn.clone());
    let before = st.connector_of(&conn).expect("stored");
    let at = order_of(&st, &node);
    st.handle_command(ToileCommand::SetConnectorLabel {
        id: conn.clone(),
        base: String::new(),
        text: "yes".to_owned(),
    });
    assert_eq!(caption(&st, &conn), "yes");
    assert_eq!(st.connector_of(&conn), Some(before));
    assert_eq!(order_of(&st, &node), at);
}

/// The stored value of one element, as the document holds it.
fn stored(st: &ToileState, id: &Id<Element>) -> loro::LoroValue {
    st.crdt()
        .get_map(crate::logic::state::Root::Elements.as_str())
        .get_deep_value()
        .into_map()
        .ok()
        .and_then(|m| m.get(id.as_str()).cloned())
        .expect("the element is stored")
}

/// `TOILE-FEAT-030`: setting a rule writes the rule and no solved box. The
/// children's stored boxes, and every other field of the frame, read back
/// as they were, after a derivation too.
#[test]
fn a_layout_rule_writes_no_solved_box() {
    let mut st = ToileState::new();
    let f = create_frame(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    let a = create_rect(&mut st, Point::new(50.0, 70.0), Size::new(10.0, 10.0));
    let b = create_rect(&mut st, Point::new(120.0, 20.0), Size::new(10.0, 10.0));
    st.handle_command(ToileCommand::SetFrameChildren {
        frame: f.clone(),
        add: vec![a.clone(), b.clone()],
        remove: vec![],
    });
    let (sa, sb) = (stored(&st, &a), stored(&st, &b));
    let frame_before = stored(&st, &f).into_map().expect("a map");
    st.lay_out(
        &st.frame(&f).expect("a frame"),
        Some(a_layout(Direction::Horizontal, 8.0)),
    );
    st.debug_viewport();
    assert_eq!(stored(&st, &a), sa);
    assert_eq!(stored(&st, &b), sb);
    let mut frame_after = stored(&st, &f).into_map().expect("a map").as_ref().clone();
    let count = frame_after.len();
    frame_after.retain(|key, _| !key.starts_with("layout_"));
    assert!(frame_after.len() < count, "the rule is stored");
    assert_eq!(
        &frame_after,
        frame_before.as_ref(),
        "nothing else on the frame"
    );
}

/// `TOILE-FEAT-052`: a rule identical to the stored one writes nothing and
/// sends nothing.
#[test]
fn an_unchanged_layout_rule_writes_nothing() {
    let mut st = ToileState::new();
    let f = create_slide(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    st.lay_out(&f, Some(a_layout(Direction::Vertical, 6.0)));
    let before = st.crdt().oplog_vv();
    let out = st.lay_out(&f, Some(a_layout(Direction::Vertical, 6.0)));
    assert!(out.update.is_none(), "nothing reaches the other users");
    assert_eq!(st.crdt().oplog_vv(), before, "nothing was written");
}

fn filled_rect(st: &mut ToileState, x: f64, fill: Rgba) -> Id<Element> {
    created_id(&st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Rect),
        at: Point::new(x, 0.0),
        size: Size::new(10.0, 10.0),
        content: InitContent::None,
        fill: Some(fill),
        correlate: None,
    }))
}

/// `TOILE-FEAT-034`: a union, an intersection and an exclusion carry the
/// style of the top source in paint order. A subtraction carries the style of
/// its subject, the first source.
#[test]
fn a_combined_path_wears_the_top_sources_style_and_a_cut_its_subjects() {
    let combine = |op: BoolOp| {
        let mut st = ToileState::new();
        let red = filled_rect(&mut st, 0.0, Rgba::from_bits(0xFF00_00FF));
        let blue = filled_rect(&mut st, 5.0, Rgba::from_bits(0x0000_FFFF));
        // The bottom shape is selected first, so the selection order and the
        // paint order disagree on which source comes first.
        let out = st.handle_command(ToileCommand::BooleanOp {
            op,
            ids: vec![red, blue],
            correlate: None,
        });
        let result = created_id(&out);
        st.style_of(&result).fill
    };
    let blue = Some(Rgba::from_bits(0x0000_FFFF));
    let red = Some(Rgba::from_bits(0xFF00_00FF));
    assert_eq!(combine(BoolOp::Union), blue, "the top source");
    assert_eq!(combine(BoolOp::Intersect), blue, "the top source");
    assert_eq!(combine(BoolOp::Exclude), blue, "the top source");
    assert_eq!(combine(BoolOp::Subtract), red, "the subject");
}

/// `TOILE-FEAT-035`: a locked element and a non-shape among the ids are
/// ignored, not consumed. The two shapes are.
#[test]
fn a_combine_consumes_only_its_sources() {
    let mut st = ToileState::new();
    let one = filled_rect(&mut st, 0.0, Rgba::from_bits(0xFF00_00FF));
    let two = filled_rect(&mut st, 5.0, Rgba::from_bits(0xFF00_00FF));
    let locked = filled_rect(&mut st, 3.0, Rgba::from_bits(0xFF00_00FF));
    st.handle_command(ToileCommand::LockElements {
        ids: vec![locked.clone()],
        lock: crate::message::LockState::Locked,
    });
    let note = create_sticky(&mut st, Point::new(2.0, 2.0), "note");
    st.handle_command(ToileCommand::BooleanOp {
        op: BoolOp::Union,
        ids: vec![locked.clone(), note.clone(), one.clone(), two.clone()],
        correlate: None,
    });
    assert!(st.bounds_of(&locked).is_some(), "the locked shape stays");
    assert!(st.bounds_of(&note).is_some(), "the note stays");
    assert!(st.bounds_of(&one).is_none() && st.bounds_of(&two).is_none());
    assert_eq!(st.element_count(), Count::<Elements>::new(3));
}

/// `TOILE-FEAT-037`: an empty result is refused, and nothing is written.
#[test]
fn an_empty_combine_is_refused() {
    let mut st = ToileState::new();
    let a = filled_rect(&mut st, 0.0, Rgba::from_bits(0xFF00_00FF));
    let b = filled_rect(&mut st, 100.0, Rgba::from_bits(0xFF00_00FF));
    let before = st.crdt().oplog_vv();
    let out = st.handle_command(ToileCommand::BooleanOp {
        op: BoolOp::Intersect,
        ids: vec![a, b],
        correlate: None,
    });
    assert!(matches!(
        out.display.as_slice(),
        [ToileEvent::Error(ToileError::NoOverlap)]
    ));
    assert!(out.update.is_none());
    assert_eq!(st.crdt().oplog_vv(), before);
    assert_eq!(st.element_count(), Count::<Elements>::new(2));
}

fn sample(x: f32, y: f32) -> StrokePoint {
    StrokePoint::full_pressure(Px::<StoredBoard>::new(x), Px::<StoredBoard>::new(y))
}

/// `TOILE-041`: a stroke's box runs from its lowest to its highest sample on
/// both axes.
#[test]
fn a_stroke_box_spans_its_samples() {
    let mut st = ToileState::new();
    let out = st.handle_command(ToileCommand::CommitStroke {
        points: vec![
            sample(10.0, 40.0),
            sample(-20.0, 5.0),
            sample(35.0, -15.0),
            sample(0.0, 60.0),
        ],
        style: ElementStyle::default(),
    });
    let id = created_id(&out);
    assert_eq!(st.bounds_of(&id), Some(Rect::new(-20.0, -15.0, 35.0, 60.0)));
}

/// `TOILE-107`: a one-sample stroke still has a box with area, so the cull
/// and the pick can find it.
#[test]
fn a_dot_has_a_box_with_area() {
    let mut st = ToileState::new();
    let out = st.handle_command(ToileCommand::CommitStroke {
        points: vec![sample(7.0, 9.0)],
        style: ElementStyle::default(),
    });
    let b = st.bounds_of(&created_id(&out)).expect("bounds");
    assert!(b.area() > 0.0, "the dot has no area: {b:?}");
    assert!(b.contains(Point::new(7.0, 9.0)));
}

// -----------------------------------------------------------------------------
// An undo refreshes what it wrote, held equal to the whole reseed
// -----------------------------------------------------------------------------

/// One step of the undo refresh property: an edit, an undo or a redo, run on
/// one of two peers. The other peer takes the delta it writes.
#[derive(Clone, Debug)]
enum HistoryOp {
    Edit(PeerOp),
    Undo,
    Redo,
}

/// Which of the two peers runs a step.
#[derive(Clone, Copy, Debug)]
enum Side {
    A,
    B,
}

fn history_op_strategy() -> impl Strategy<Value = (Side, HistoryOp)> {
    let side = prop_oneof![3 => Just(Side::A), 1 => Just(Side::B)];
    let op = prop_oneof![
        4 => op_strategy().prop_map(HistoryOp::Edit),
        3 => Just(HistoryOp::Undo),
        2 => Just(HistoryOp::Redo),
    ];
    (side, op)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    /// `TOILE-292`, `UNDO-005`: edits, remote changes, undos and redos run on
    /// two peers. After every step, each peer's caches equal a whole reseed of
    /// its own document. An undo refreshes only what it wrote, and a remote
    /// undo only what its delta wrote.
    #[test]
    fn an_undo_refresh_matches_a_whole_reseed(
        steps in proptest::collection::vec(history_op_strategy(), 1..40)
    ) {
        let mut a = ToileState::with_peer(ambre_core::PeerId::new(PEER_A));
        let mut b = ToileState::with_peer(ambre_core::PeerId::new(PEER_B));
        a.set_user_id(Id::<User>::from_bytes([0xA1; 16]));
        b.set_user_id(Id::<User>::from_bytes([0xB2; 16]));
        b.apply_remote_snapshot(&a.export_snapshot());
        introduce(&mut b, &mut a);
        for (step, (side, op)) in steps.iter().enumerate() {
            let (actor, other) = match side {
                Side::A => (&mut a, &mut b),
                Side::B => (&mut b, &mut a),
            };
            let delta = match op {
                HistoryOp::Edit(op) => apply_local(actor, op),
                HistoryOp::Undo => actor.handle_command(ToileCommand::Undo).update,
                HistoryOp::Redo => actor.handle_command(ToileCommand::Redo).update,
            };
            if let Some(d) = delta {
                other.apply_remote(&d);
            }
            prop_assert_eq!(a.debug_caches(), rebuilt_caches(&a), "step {} {:?}: peer A", step, op);
            prop_assert_eq!(b.debug_caches(), rebuilt_caches(&b), "step {} {:?}: peer B", step, op);
        }
    }
}

/// `TOILE-FEAT-117`: a board with frames and no slide order presents every
/// frame in reading order, top to bottom then left to right. It writes
/// nothing: no delta, no undo item, and still no written order.
#[test]
fn a_board_with_no_order_presents_its_frames_in_reading_order() {
    let mut st = ToileState::new();
    let right = create_slide(&mut st, Point::new(300.0, 0.0), Size::new(200.0, 200.0));
    let below = create_slide(&mut st, Point::new(0.0, 300.0), Size::new(200.0, 200.0));
    let first = create_slide(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    let rect = |f: &Id<Frame>| st.element_rect(&Id::<Element>::from(f.clone()));
    let (first_rect, right_rect, below_rect) = (rect(&first), rect(&right), rect(&below));

    let out = st.handle_command(ToileCommand::EnterPresent);
    assert!(out.update.is_none(), "presenting a board writes nothing");
    let change = slide_change(&out);
    assert_eq!(change.position.count().get(), 3, "every frame is a slide");
    assert_eq!(change.frame, Some(first.clone()));
    assert_eq!(change.to_rect, first_rect);

    let change = slide_change(&st.handle_command(ToileCommand::NextSlide));
    assert_eq!(change.to_rect, right_rect, "left to right on one row");
    let change = slide_change(&st.handle_command(ToileCommand::NextSlide));
    assert_eq!(change.to_rect, below_rect, "then the next row");
    assert!(st.slide_order().is_empty(), "the order stays unwritten");
}

/// `TOILE-FEAT-117`: a written order wins over the reading order.
#[test]
fn a_written_order_wins_over_the_reading_order() {
    let mut st = ToileState::new();
    let a = create_slide(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    let b = create_slide(&mut st, Point::new(300.0, 0.0), Size::new(200.0, 200.0));
    st.handle_command(ToileCommand::SetSlideOrder {
        order: vec![b.clone()],
    });
    let change = slide_change(&st.handle_command(ToileCommand::EnterPresent));
    assert_eq!(change.position.count().get(), 1);
    assert_eq!(change.frame, Some(b));
    let _ = a;
}

/// `TOILE-FEAT-118`: a board with no frame refuses the show, says why, and
/// stays in editing.
#[test]
fn a_board_with_no_frame_refuses_the_show() {
    let mut st = ToileState::new();
    let out = st.handle_command(ToileCommand::EnterPresent);
    assert!(
        out.display
            .iter()
            .any(|e| matches!(e, ToileEvent::Error(ToileError::NoFrameToPresent))),
        "the user is told a frame is missing"
    );
    assert!(
        !out.display.iter().any(|e| matches!(
            e,
            ToileEvent::PresentModeChanged(_) | ToileEvent::SlideChanged(_)
        )),
        "no show opens"
    );
    assert!(out.update.is_none() && out.ephemeral.is_none());
    assert!(!st.playback().0.is_presenting());
}

/// `TOILE-FEAT-119`: entering the show starts the broadcast, and the peers
/// hear the first slide at once. The Live switch stops it and resumes it.
#[test]
fn entering_the_show_starts_the_broadcast() {
    let mut st = ToileState::new();
    deck_of_three(&mut st);
    let out = st.handle_command(ToileCommand::EnterPresent);
    assert!(st.broadcast().is_on(), "the show is live");
    assert!(out.display.iter().any(|e| matches!(
        e,
        ToileEvent::PresentBroadcastChanged(Broadcast::Broadcasting)
    )));
    assert_eq!(
        broadcast_slide(&out),
        Some(0),
        "the peers hear the first slide"
    );
    assert!(out.update.is_none(), "the broadcast is no delta");

    let out = st.handle_command(ToileCommand::SetPresentBroadcast(Broadcast::Private));
    assert!(!st.broadcast().is_on());
    assert_eq!(
        broadcast_slide(&out),
        None,
        "the last sample names no slide"
    );
    let out = st.handle_command(ToileCommand::NextSlide);
    assert!(out.ephemeral.is_none(), "a private show sends nothing");
    let out = st.handle_command(ToileCommand::SetPresentBroadcast(Broadcast::Broadcasting));
    assert_eq!(
        broadcast_slide(&out),
        Some(1),
        "resuming sends the slide on screen"
    );
}

/// `TOILE-UI-494`: the Live switch of the Present menu is a choice for the
/// next show. It sends nothing, and a show set private starts with no
/// broadcast and no sample. Turned on again, the next show is live.
#[test]
fn a_show_set_private_before_it_starts_with_no_broadcast() {
    let mut st = ToileState::new();
    deck_of_three(&mut st);
    let out = st.handle_command(ToileCommand::SetLiveStart(Broadcast::Private));
    assert!(matches!(
        out.display.as_slice(),
        [ToileEvent::LiveStartChanged(Broadcast::Private)]
    ));
    assert!(
        out.ephemeral.is_none(),
        "nothing is broadcast before the show"
    );
    assert!(!st.broadcast().is_on());
    let out = st.handle_command(ToileCommand::EnterPresent);
    assert!(!st.broadcast().is_on(), "the show is private");
    assert!(
        !out.display
            .iter()
            .any(|e| matches!(e, ToileEvent::PresentBroadcastChanged(_))),
        "the role did not change"
    );
    assert!(out.ephemeral.is_none(), "the peers hear no slide");
    let out = st.handle_command(ToileCommand::NextSlide);
    assert!(out.ephemeral.is_none(), "nor any next one");
    st.handle_command(ToileCommand::ExitPresent);
    st.handle_command(ToileCommand::SetLiveStart(Broadcast::Broadcasting));
    let out = st.handle_command(ToileCommand::EnterPresent);
    assert!(st.broadcast().is_on(), "the next show is live again");
    assert_eq!(broadcast_slide(&out), Some(0));
}

/// `TOILE-UI-484`: Follow from outside the show enters it on the presenter's
/// slide. The follower starts no broadcast of its own.
#[test]
fn follow_from_outside_the_show_enters_it_on_the_presenters_slide() {
    let mut rx = ToileState::new();
    deck_of_three(&mut rx);
    let alice = Id::<User>::mint();
    let frame = postcard::to_allocvec(&PresencePayload {
        present_slide: Some(Pos::<Slide>::new(2)),
        ..Default::default()
    })
    .unwrap();
    rx.apply_ephemeral(alice, &frame.into());
    assert!(!rx.playback().0.is_presenting());

    let out = rx.handle_command(ToileCommand::FollowPresenter(Some(alice)));
    assert!(
        rx.playback().0.is_presenting(),
        "the follower is in the show"
    );
    assert!(
        out.display
            .iter()
            .any(|e| matches!(e, ToileEvent::PresentModeChanged(PresentMode::Presenting)))
    );
    assert_eq!(slide_changed(&out), Some(2), "on the presenter's slide");
    assert!(!rx.broadcast().is_on(), "a follower broadcasts nothing");
    assert!(out.ephemeral.is_none());
}

/// A follower who leaves the show stops following, so the presenter's next
/// slide moves no board being edited.
#[test]
fn leaving_the_show_ends_the_follow() {
    let mut rx = ToileState::new();
    deck_of_three(&mut rx);
    let alice = Id::<User>::mint();
    rx.handle_command(ToileCommand::FollowPresenter(Some(alice)));
    let out = rx.handle_command(ToileCommand::ExitPresent);
    assert_eq!(rx.following(), None);
    assert!(
        out.display
            .iter()
            .any(|e| matches!(e, ToileEvent::FollowingChanged(None)))
    );
}

/// `TOILE-UI-468`: the start from a frame opens the show on that frame's
/// slide. An element that names no frame of the show starts on the first.
#[test]
fn the_start_from_a_frame_opens_its_slide() {
    let mut st = ToileState::new();
    let a = create_slide(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    let b = create_slide(&mut st, Point::new(300.0, 0.0), Size::new(200.0, 200.0));
    st.handle_command(ToileCommand::SetSlideOrder {
        order: vec![a, b.clone()],
    });
    let out = st.handle_command(ToileCommand::EnterPresentAt(b.into()));
    assert!(st.playback().0.is_presenting());
    assert_eq!(slide_changed(&out), Some(1), "the slide of the frame");

    st.handle_command(ToileCommand::ExitPresent);
    let stray = Id::<Element>::from_text("nothing".to_owned());
    let out = st.handle_command(ToileCommand::EnterPresentAt(stray));
    assert_eq!(slide_changed(&out), Some(0), "the first slide");
}

/// `TOILE-UI-487`: the deck read back names what the show plays, for the
/// strip of the presenter view. With no written order that is every frame,
/// in reading order.
#[test]
fn the_deck_read_back_names_what_the_show_plays() {
    let mut st = ToileState::new();
    let right = create_slide(&mut st, Point::new(300.0, 0.0), Size::new(200.0, 200.0));
    let first = create_slide(&mut st, Point::ZERO, Size::new(200.0, 200.0));
    let shown = |st: &mut ToileState| -> Vec<Id<Frame>> {
        let out = st.handle_command(ToileCommand::ReadDeck);
        out.display
            .iter()
            .find_map(|e| match e {
                ToileEvent::DeckData(view) => {
                    Some(view.show.iter().map(|f| f.id.clone()).collect())
                }
                _ => None,
            })
            .expect("the deck")
    };
    assert_eq!(shown(&mut st), [first.clone(), right.clone()]);
    st.handle_command(ToileCommand::SetSlideOrder {
        order: vec![right.clone()],
    });
    assert_eq!(shown(&mut st), [right]);
}
