use ambre_core::cell::CellVAlign;
use ambre_core::crdt::CrdtName as _;
use ambre_core::id::{Connector, Element, Id};
use ambre_core::index::{Pos, Span};
use ambre_core::{Char, Count, Elements, TextAlign, Weight};
use kurbo::{Point, Size, Vec2};

use crate::logic::command::{
    ClipSlot, ClipValue, ClipboardPayload, InitContent, ToileCommand, ToileEvent, ToileOutcome,
    ZTarget,
};
use crate::logic::document::values::{Anchor, ElementKind, EndCaps, NodeId, PathType, ShapeKind};
use crate::logic::state::ToileState;
use crate::logic::state::names::Root;
use crate::message::{Body, Cap, DisplayNode, ElementStyle, ListKind, LockState, TextEdit};

/// `TOILE-374`: a copy carries the style whole, so an element and an arrow
/// paste with the look they had, on another board too. An element of an older
/// board, whose style is one register, pastes the same way.
#[test]
fn a_copy_keeps_the_look_of_each_element_and_arrow() {
    use crate::message::LookEdit;
    let mut st = ToileState::new();
    let kinds = [
        ElementKind::Shape(ShapeKind::Rect),
        ElementKind::Shape(ShapeKind::Ellipse),
        ElementKind::Sticky,
        ElementKind::Text,
    ];
    let ids = kinds.map(|kind| add(&mut st, kind, Point::ZERO, 20.0));
    let line = arrow(&mut st, &ids[0], &ids[1]);
    let edits = vec![
        LookEdit::Fill(None),
        LookEdit::StrokeWidth(ambre_core::Px::new(5.0)),
        LookEdit::Corner(ambre_core::Px::new(3.0)),
    ];
    st.handle_command(ToileCommand::RestyleElements {
        ids: vec![ids[1].clone(), ids[2].clone()],
        edits: edits.clone(),
    });
    st.handle_command(ToileCommand::RestyleConnectors {
        ids: vec![line],
        edits,
    });
    let older = ElementStyle {
        corner: ambre_core::Px::new(12.0),
        ..ElementStyle::default()
    };
    st.element_map(&ids[3])
        .expect("the text")
        .insert(
            crate::message::ElementKey::Style,
            loro::LoroValue::Binary(older.to_bytes().into()),
        )
        .expect("the register of an older board");
    assert_eq!(st.style_of(&ids[3]), older);

    let payload = copied(&mut st, &ids.iter().collect::<Vec<_>>());
    let styles = |st: &ToileState, ids: &[Id<Element>]| -> Vec<ElementStyle> {
        ids.iter().map(|id| st.style_of(id)).collect()
    };
    let arrows = |st: &ToileState| -> Vec<ElementStyle> {
        st.connector_ids()
            .iter()
            .filter_map(|id| Some(st.style_read(&st.connector_map(id)?)))
            .collect()
    };
    let want = (styles(&st, &ids), arrows(&st));
    assert_eq!(want.1.len(), 1);
    let mut other = ToileState::new();
    let landed = paste(&mut other, payload);
    assert_eq!((styles(&other, &landed), arrows(&other)), want);
}

/// `TOILE-281`: a pasted payload is read through the schema of the map it lands in. A
/// field the schema does not name is skipped as the clipboard bytes are
/// read. A paste never writes a key the board does not read.
#[test]
fn a_paste_writes_only_the_keys_the_schema_names() {
    let mut st = ToileState::new();
    let out = st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Rect),
        at: Point::new(10.0, 10.0),
        size: Size::new(20.0, 20.0),
        content: InitContent::None,
        fill: None,
        correlate: None,
    });
    let Some(id) = out.display.into_iter().find_map(|e| match e {
        ToileEvent::ElementCreated { id, .. } => Some(id),
        _ => None,
    }) else {
        panic!("no ElementCreated");
    };
    let copy = st.handle_command(ToileCommand::CopyElements {
        ids: vec![id],
        ticket: None,
    });
    let Some(copied) = copy.display.into_iter().find_map(|e| match e {
        ToileEvent::Clipboard(_, p) => Some(p),
        _ => None,
    }) else {
        panic!("no Clipboard");
    };
    // The bytes a board that names one more key would put on the
    // clipboard: each key as the word it stores, then the stray one.
    let mut fields: Vec<(String, ClipValue)> = copied.elements[0]
        .fields
        .iter()
        .map(|(key, value)| (key.as_str().to_owned(), value.clone()))
        .collect();
    fields.push(("stray".to_owned(), ClipValue::Bool(true)));
    let raw = (
        vec![(
            fields,
            copied.elements[0].notes.clone(),
            None::<crate::message::ChartContent>,
        )],
        &copied.connectors,
        &copied.membership,
        copied.origin,
        &copied.pictures,
    );
    let bytes = postcard::to_allocvec(&raw).expect("a payload encodes");
    let payload: ClipboardPayload = postcard::from_bytes(&bytes).expect("the payload reads");
    assert_eq!(
        payload, copied,
        "the stray key is dropped as the bytes are read"
    );
    let paste = st.handle_command(ToileCommand::PasteElements {
        payload,
        at: Point::new(100.0, 100.0),
    });
    let Some(pasted) = paste.display.into_iter().find_map(|e| match e {
        ToileEvent::ElementCreated { id, .. } => Some(id),
        _ => None,
    }) else {
        panic!("the paste created nothing");
    };
    let Some(em) = st.element_map(&pasted) else {
        panic!("no pasted map");
    };
    assert!(em.map().get("stray").is_none(), "the stray key is skipped");
    assert_eq!(
        st.bounds_of(&pasted),
        Some(kurbo::Rect::new(100.0, 100.0, 120.0, 120.0)),
        "the schema keys land, offset to the cursor"
    );
}

/// `UI-THREAD-082`, audit `W412`: a paste of more items than one import may
/// create is refused whole, and writes nothing. Any page can write the
/// private type, so the count is a stranger's.
#[test]
fn a_paste_past_the_import_count_is_refused_whole() {
    let mut st = ToileState::new();
    let out = st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Rect),
        at: Point::new(10.0, 10.0),
        size: Size::new(20.0, 20.0),
        content: InitContent::None,
        fill: None,
        correlate: None,
    });
    let id = out
        .display
        .into_iter()
        .find_map(|e| match e {
            ToileEvent::ElementCreated { id, .. } => Some(id),
            _ => None,
        })
        .expect("an element");
    let copied = st
        .handle_command(ToileCommand::CopyElements {
            ids: vec![id],
            ticket: None,
        })
        .display
        .into_iter()
        .find_map(|e| match e {
            ToileEvent::Clipboard(_, p) => Some(p),
            _ => None,
        })
        .expect("a copy");
    let bound = usize::try_from(crate::logic::interop::Limits::default().max_elements.get())
        .expect("a count fits");
    let mut payload = copied.clone();
    payload.elements = vec![copied.elements[0].clone(); bound + 1];
    let before = st.doc.oplog_vv();
    let paste = st.handle_command(ToileCommand::PasteElements {
        payload,
        at: Point::new(100.0, 100.0),
    });
    assert!(
        paste
            .display
            .iter()
            .any(|e| matches!(e, ToileEvent::Error(crate::ToileError::PasteTooLarge)))
    );
    assert_eq!(st.doc.oplog_vv(), before, "nothing is written");
    let mut payload = copied.clone();
    payload.elements = vec![copied.elements[0].clone(); 2];
    st.handle_command(ToileCommand::PasteElements {
        payload,
        at: Point::new(100.0, 100.0),
    });
    assert_ne!(st.doc.oplog_vv(), before, "a paste inside the bound lands");
}

/// The payload a copy of `ids` answers.
fn copied(st: &mut ToileState, ids: &[&Id<Element>]) -> ClipboardPayload {
    st.handle_command(ToileCommand::CopyElements {
        ids: ids.iter().copied().cloned().collect(),
        ticket: None,
    })
    .display
    .into_iter()
    .find_map(|event| match event {
        ToileEvent::Clipboard(_, payload) => Some(payload),
        _ => None,
    })
    .expect("a copy answers its payload")
}

/// The elements an outcome created, in paint order.
fn created(out: ToileOutcome) -> Vec<Id<Element>> {
    out.display
        .into_iter()
        .filter_map(|event| match event {
            ToileEvent::ElementCreated { id, .. } => Some(id),
            _ => None,
        })
        .collect()
}

fn paste(st: &mut ToileState, payload: ClipboardPayload) -> Vec<Id<Element>> {
    created(st.handle_command(ToileCommand::PasteElements {
        payload,
        at: Point::new(1000.0, 1000.0),
    }))
}

fn add(st: &mut ToileState, kind: ElementKind, at: Point, side: f64) -> Id<Element> {
    created(st.handle_command(ToileCommand::CreateElement {
        kind,
        at,
        size: Size::new(side, side),
        content: InitContent::None,
        fill: None,
        correlate: None,
    }))
    .remove(0)
}

fn join(st: &mut ToileState, frame: &Id<Element>, members: &[&Id<Element>]) {
    st.handle_command(ToileCommand::SetFrameChildren {
        frame: frame.clone(),
        add: members.iter().copied().cloned().collect(),
        remove: Vec::new(),
    });
}

fn arrow(st: &mut ToileState, from: &Id<Element>, to: &Id<Element>) -> Id<Connector> {
    let before = st.connector_ids();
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
    st.connector_ids()
        .into_iter()
        .find(|id| !before.contains(id))
        .expect("an arrow")
}

/// A slide on a board that holds another shape. The frame holds a nested
/// frame and a group. An arrow joins two of its members, below the top one,
/// and another goes to the outside.
struct Slide {
    st: ToileState,
    frame: Id<Element>,
    /// Every element of the slide, the frame first, in paint order.
    content: Vec<Id<Element>>,
    outside: Id<Element>,
}

const SLIDE: usize = 7;

fn slide() -> Slide {
    let mut st = ToileState::new();
    let shape = ElementKind::Shape(ShapeKind::Rect);
    let outside = add(&mut st, shape, Point::new(-300.0, 0.0), 20.0);
    let frame = add(&mut st, ElementKind::Frame, Point::ZERO, 400.0);
    let first = add(&mut st, shape, Point::new(10.0, 10.0), 20.0);
    let nested = add(&mut st, ElementKind::Frame, Point::new(100.0, 100.0), 100.0);
    let deep = add(&mut st, shape, Point::new(110.0, 110.0), 20.0);
    let left = add(&mut st, shape, Point::new(210.0, 10.0), 20.0);
    let right = add(&mut st, shape, Point::new(250.0, 10.0), 20.0);
    arrow(&mut st, &first, &deep);
    arrow(&mut st, &first, &outside);
    let group = created(st.handle_command(ToileCommand::GroupElements {
        ids: vec![left.clone(), right.clone()],
    }))
    .remove(0);
    join(&mut st, &nested, &[&deep]);
    join(&mut st, &frame, &[&first, &nested, &group]);
    // The arrow between two members goes below the shapes it does not join.
    st.handle_command(ToileCommand::ReorderAll {
        nodes: vec![NodeId::Element(deep.clone())],
        to: ZTarget::Front,
    });
    let content: Vec<_> = st
        .layer_order()
        .iter()
        .filter_map(|node| match node {
            NodeId::Element(id) if *id != outside => Some(id.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(content.len(), SLIDE);
    Slide {
        st,
        frame,
        content,
        outside,
    }
}

/// The board without its identities: the paint order, arrows included, and
/// the members of each element. Each one goes by its rank in `ids`.
fn picture_of(st: &ToileState, ids: &[Id<Element>]) -> (Vec<String>, Vec<Vec<usize>>) {
    let rank = |id: &Id<Element>| ids.iter().position(|known| known == id);
    let order = st
        .layer_order()
        .iter()
        .filter_map(|node| match node {
            NodeId::Element(id) => rank(id).map(|at| format!("element {at}")),
            NodeId::Connector(id) => {
                let joined = st.connector_of(id)?;
                let ends = (rank(&joined.from)?, rank(&joined.to)?);
                Some(format!("arrow {ends:?}"))
            }
        })
        .collect();
    let members = ids
        .iter()
        .map(|id| st.membership_of(id).iter().filter_map(rank).collect())
        .collect();
    (order, members)
}

/// What each text of the board shows: its letters, runs and lists, then the
/// alignment and the place its style sets.
fn texts(st: &ToileState) -> Vec<(Body, ElementStyle)> {
    st.debug_viewport()
        .nodes
        .into_iter()
        .filter_map(|node| match node {
            DisplayNode::Element(e) => Some((e.geom.body()?.clone(), e.style)),
            DisplayNode::Connector(_) => None,
        })
        .filter(|(body, _)| !body.text().is_empty())
        .collect()
}

/// `TOILE-132`, `TOILE-UI-505`: a text inside a copied frame keeps its runs,
/// its lists, its alignment and its place, on another board and after a cut.
#[test]
fn a_copied_frame_keeps_the_looks_of_its_texts() {
    let mut st = ToileState::new();
    let frame = add(&mut st, ElementKind::Frame, Point::ZERO, 400.0);
    let note = add(&mut st, ElementKind::Sticky, Point::new(10.0, 10.0), 80.0);
    let mut text = Body::from("one\ntwo");
    text.restyle(Span::<Char>::new(Pos::new(0), Pos::new(2)), |look| {
        look.weight = Some(Weight::Bold)
    });
    st.handle_command(ToileCommand::SetText {
        id: note.clone(),
        base: Body::default(),
        text,
    });
    for edit in [
        TextEdit::List(Some(ListKind::Bullet)),
        TextEdit::Align(TextAlign::Center),
        TextEdit::Place(CellVAlign::Bottom),
    ] {
        st.handle_command(ToileCommand::FormatText {
            ids: vec![note.clone()],
            edit,
        });
    }
    let source = texts(&st);
    let [(body, style)] = source.as_slice() else {
        panic!("the note alone holds a text, not {source:?}");
    };
    assert!(!body.is_plain());
    assert!(body.paragraphs().all(|(_, _, look)| look.list.is_some()));
    assert_eq!(style.align, Some(TextAlign::Center));
    assert_eq!(style.place, Some(CellVAlign::Bottom));

    let payload = copied(&mut st, &[&frame]);
    st.handle_command(ToileCommand::CutElements { ids: vec![frame] });
    assert!(texts(&st).is_empty());
    for board in [&mut st, &mut ToileState::new()] {
        // In the part of the board the display reads.
        board.handle_command(ToileCommand::PasteElements {
            payload: payload.clone(),
            at: Point::ZERO,
        });
        assert_eq!(texts(board), source);
    }
}

/// `TOILE-132`, `TOILE-331`: the copy of a frame alone takes its content, at
/// any depth, on its board and on another. The paint order and the arrow
/// between two members come too. The arrow to the outside stays behind.
#[test]
fn a_copied_frame_brings_its_content() {
    let mut slide = slide();
    let source = picture_of(&slide.st, &slide.content);
    assert_eq!(source.0.len(), SLIDE + 1, "the elements and one arrow");
    assert_ne!(
        source.0.last().map(String::as_str),
        source
            .0
            .iter()
            .map(String::as_str)
            .find(|n| n.starts_with("arrow")),
        "the arrow is not on top, so its place is tested"
    );
    let payload = copied(&mut slide.st, &[&slide.frame]);
    let here = paste(&mut slide.st, payload.clone());
    assert_eq!(picture_of(&slide.st, &here), source, "on its board");
    let mut other = ToileState::new();
    let there = paste(&mut other, payload);
    assert_eq!(picture_of(&other, &there), source, "on another board");
    assert_eq!(other.connector_ids().len(), 1);
    assert_eq!(
        picture_of(&slide.st, &slide.content),
        source,
        "the source keeps its content"
    );
}

/// `TOILE-132`: a duplicate and a paste of a frame are one undo step each.
#[test]
fn one_undo_takes_back_a_copied_frame_and_its_content() {
    let mut slide = slide();
    let before = (slide.st.element_count(), slide.st.connector_ids());
    let payload = copied(&mut slide.st, &[&slide.frame]);
    paste(&mut slide.st, payload);
    slide.st.handle_command(ToileCommand::Undo);
    assert_eq!(
        (slide.st.element_count(), slide.st.connector_ids()),
        before,
        "the paste"
    );
    let copy = created(slide.st.handle_command(ToileCommand::DuplicateElements {
        ids: vec![slide.frame.clone()],
        delta: Vec2::new(16.0, 16.0),
    }));
    assert_eq!(copy.len(), SLIDE);
    slide.st.handle_command(ToileCommand::Undo);
    assert_eq!(
        (slide.st.element_count(), slide.st.connector_ids()),
        before,
        "the duplicate"
    );
}

/// `TOILE-330`: a cut frame leaves with its content, so its paste loses
/// nothing and doubles nothing. One undo brings the slide back, arrows
/// included. What sits outside stays.
#[test]
fn a_cut_frame_leaves_whole_and_comes_back_whole() {
    let mut slide = slide();
    let source = picture_of(&slide.st, &slide.content);
    let arrows = slide.st.connector_ids();
    let payload = copied(&mut slide.st, &[&slide.frame]);
    let cut = |slide: &mut Slide| {
        slide.st.handle_command(ToileCommand::CutElements {
            ids: vec![slide.frame.clone()],
        });
    };
    cut(&mut slide);
    let left: Vec<_> = slide.st.layer_order().to_vec();
    assert_eq!(left, [NodeId::Element(slide.outside.clone())]);
    slide.st.handle_command(ToileCommand::Undo);
    assert_eq!(picture_of(&slide.st, &slide.content), source, "one undo");
    assert_eq!(slide.st.connector_ids(), arrows);
    cut(&mut slide);
    let back = paste(&mut slide.st, payload);
    assert_eq!(picture_of(&slide.st, &back), source, "the paste");
}

/// `TOILE-330`: a cut leaves a locked member where it is, and a
/// locked frame whole.
#[test]
fn a_cut_leaves_what_is_locked() {
    let mut slide = slide();
    let locked = slide.st.membership_of(&slide.frame).remove(0);
    let lock = |st: &mut ToileState, id: &Id<Element>, lock| {
        st.handle_command(ToileCommand::LockElements {
            ids: vec![id.clone()],
            lock,
        });
    };
    lock(&mut slide.st, &slide.frame, LockState::Locked);
    let cut = ToileCommand::CutElements {
        ids: vec![slide.frame.clone()],
    };
    assert!(slide.st.handle_command(cut.clone()).update.is_none());
    lock(&mut slide.st, &slide.frame, LockState::Unlocked);
    lock(&mut slide.st, &locked, LockState::Locked);
    slide.st.handle_command(cut);
    assert!(slide.st.element_map(&locked).is_some(), "the locked member");
    assert!(slide.st.element_map(&slide.frame).is_none());
    assert_eq!(slide.st.element_count(), Count::<Elements>::new(2));
}

/// `TOILE-333`: a member list may name an element the board no longer holds.
/// The copy leaves it out, and the paste writes nothing for it.
#[test]
fn a_copy_carries_no_member_the_board_lost() {
    let mut st = ToileState::new();
    let frame = add(&mut st, ElementKind::Frame, Point::ZERO, 400.0);
    let member = add(&mut st, ElementKind::Sticky, Point::new(10.0, 10.0), 20.0);
    join(&mut st, &frame, &[&member]);
    let elements = st.doc.get_map(Root::Elements.as_str());
    elements.delete(member.as_str()).expect("a peer's delete");
    st.doc.commit();
    st.rebuild_caches();
    assert_eq!(st.membership_of(&frame), [member], "still listed");
    let payload = copied(&mut st, &[&frame]);
    assert_eq!(payload.elements.len(), 1);
    assert_eq!(paste(&mut st, payload).len(), 1);
}

/// `TOILE-331`: any page writes the payload. It holds an arrow out of order,
/// one that names no slot, and a member below its frame. The order still
/// holds each node once, and each member sits above its frame.
#[test]
fn a_crafted_paste_keeps_the_order_whole() {
    let mut slide = slide();
    let mut payload = copied(&mut slide.st, &[&slide.frame]);
    let mut stray = payload.connectors[0].clone();
    stray.from_slot = Pos::new(9_999);
    let mut late = payload.connectors[0].clone();
    late.under = Pos::new(9_999);
    payload.connectors.insert(0, late);
    payload.connectors.push(stray);
    payload.elements.swap(0, 1);
    for list in &mut payload.membership {
        let swap = |slot: &mut Pos<ClipSlot>| {
            *slot = match slot.get() {
                0 => Pos::new(1),
                1 => Pos::new(0),
                _ => *slot,
            };
        };
        swap(&mut list.parent_slot);
        list.child_slots.iter_mut().for_each(swap);
    }
    let mut st = ToileState::new();
    let ids = paste(&mut st, payload);
    assert_eq!(st.connector_ids().len(), 2);
    assert_eq!(st.layer_order().len(), SLIDE + 2);
    let place = |id: &Id<Element>| {
        st.layer_order()
            .iter()
            .position(|node| *node == NodeId::Element(id.clone()))
    };
    let frame = ids
        .iter()
        .find(|id| st.membership_of(id).len() == 3)
        .expect("the frame");
    for member in st.membership_of(frame) {
        assert!(place(&member) > place(frame));
    }
}
