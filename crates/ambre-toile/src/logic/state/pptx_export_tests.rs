use ambre_bus::interop::Outcome;
use ambre_client_core::FileBytes;
use ambre_core::id::{Element, Frame, Id};
use ambre_core::index::{Len, Pos};
use ambre_core::{Char, Payload, Px, StoredBoard};
use ambre_pptx::model::Item;
use ambre_pptx::opc::{Package, PartName};
use kurbo::{Point, Size};

use crate::logic::command::{InitContent, ToileCommand, ToileEvent};
use crate::logic::document::values::{ElementKind, ElementStyle, ShapeKind};
use crate::logic::state::ToileState;
use crate::message::{StrokePoint, TextDelta, ToileConstruct};

fn create(st: &mut ToileState, kind: ElementKind, x: f64, y: f64, w: f64, h: f64) -> Id<Element> {
    st.handle_command(ToileCommand::CreateElement {
        kind,
        at: Point::new(x, y),
        size: Size::new(w, h),
        content: InitContent::None,
        fill: None,
        correlate: None,
    })
    .display
    .into_iter()
    .find_map(|e| match e {
        ToileEvent::ElementCreated { id, .. } => Some(id),
        _ => None,
    })
    .expect("creation yields an id")
}

fn frame(st: &mut ToileState, x: f64, name: &str) -> Id<Frame> {
    let id = create(st, ElementKind::Frame, x, 0.0, 960.0, 540.0);
    st.handle_command(ToileCommand::RenameFrame {
        frame: id.clone(),
        name: name.to_owned(),
    });
    st.frame(&id).expect("a frame")
}

fn rect(st: &mut ToileState, x: f64) -> Id<Element> {
    create(
        st,
        ElementKind::Shape(ShapeKind::Rect),
        x,
        100.0,
        100.0,
        50.0,
    )
}

fn names(st: &ToileState) -> Vec<String> {
    st.export_pptx_deck()
        .expect("a deck")
        .deck
        .slides
        .into_iter()
        .map(|s| s.name)
        .collect()
}

#[test]
fn one_slide_per_frame_in_play_order() {
    let mut st = ToileState::new();
    let a = frame(&mut st, 0.0, "A");
    let b = frame(&mut st, 2000.0, "B");
    st.handle_command(ToileCommand::SetSlideOrder {
        order: vec![b.clone(), a.clone()],
    });
    assert_eq!(
        names(&st),
        ["B", "A"],
        "the play order, never the creation order"
    );
    st.handle_command(ToileCommand::SetSlideOrder {
        order: vec![a, b.clone()],
    });
    assert_eq!(names(&st), ["A", "B"]);
    st.handle_command(ToileCommand::DeleteElements {
        ids: vec![b.into()],
    });
    assert_eq!(
        names(&st),
        ["A"],
        "a slide whose frame is gone leaves no slide"
    );
}

#[test]
fn each_slide_holds_what_its_frame_shows() {
    let mut st = ToileState::new();
    let a = frame(&mut st, 0.0, "A");
    let b = frame(&mut st, 2000.0, "B");
    rect(&mut st, 10.0);
    rect(&mut st, 2010.0);
    rect(&mut st, 2200.0);
    st.handle_command(ToileCommand::SetSlideOrder { order: vec![a, b] });
    let export = st.export_pptx_deck().expect("a deck");
    let counts: Vec<usize> = export.deck.slides.iter().map(|s| s.items.len()).collect();
    assert_eq!(
        counts,
        [1, 2],
        "a frame of the deck is no item of another slide"
    );
    assert_eq!(
        export
            .report
            .count(ToileConstruct::Frame, Outcome::Dropped)
            .get(),
        0
    );
}

#[test]
fn an_empty_deck_exports_the_whole_board_as_one_slide() {
    let mut st = ToileState::new();
    rect(&mut st, 0.0);
    rect(&mut st, 5000.0);
    let export = st.export_pptx_deck().expect("a deck");
    let [only] = export.deck.slides.as_slice() else {
        panic!("one slide");
    };
    assert_eq!(only.items.len(), 2, "the slide frames the whole board");
}

#[test]
fn an_empty_board_has_no_deck_to_export() {
    assert!(ToileState::new().export_pptx_deck().is_none());
}

#[test]
fn the_notes_of_a_frame_reach_its_slide() {
    let mut st = ToileState::new();
    let a = frame(&mut st, 0.0, "A");
    st.handle_command(ToileCommand::SetSlideOrder {
        order: vec![a.clone()],
    });
    st.handle_command(ToileCommand::EditNotes {
        frame: a,
        base: String::new(),
        delta: TextDelta {
            at: Pos::<Char>::ZERO,
            delete: Len::<Char>::ZERO,
            insert: "say this".to_owned(),
        },
    });
    let export = st.export_pptx_deck().expect("a deck");
    assert_eq!(
        export.deck.slides.first().map(|s| s.notes.as_str()),
        Some("say this")
    );
}

#[test]
fn a_stroke_leaves_as_a_freeform_line() {
    let mut st = ToileState::new();
    st.handle_command(ToileCommand::CommitStroke {
        points: (0..5)
            .map(|i| {
                let v = Px::<StoredBoard>::new(f32::from(u8::try_from(i).unwrap_or(0)) * 10.0);
                StrokePoint::full_pressure(v, v)
            })
            .collect(),
        style: ElementStyle::default(),
    });
    let export = st.export_pptx_deck().expect("a deck");
    let item = export
        .deck
        .slides
        .first()
        .and_then(|s| s.items.first())
        .expect("the stroke lands");
    assert!(
        matches!(item, Item::Shape(s) if matches!(&s.geometry, ambre_pptx::model::Geometry::Freeform(steps) if steps.len() > 1))
    );
    assert_eq!(
        export
            .report
            .count(ToileConstruct::FreehandStroke, Outcome::Approximated)
            .get(),
        1
    );
}

/// An export writes nothing: the version vector of the oplog is the same
/// after it, so no delta can leave for a peer.
#[test]
fn a_pptx_export_leaves_the_oplog_unchanged() {
    let mut st = ToileState::new();
    let a = frame(&mut st, 0.0, "A");
    rect(&mut st, 10.0);
    st.handle_command(ToileCommand::SetSlideOrder { order: vec![a] });
    let before = st.doc.oplog_vv();
    st.export_pptx_deck().expect("a deck");
    assert_eq!(st.doc.oplog_vv(), before, "the export wrote to the board");
    assert_eq!(st.doc.state_vv(), before);
}

/// The whole path on the host. A board of two frames, two shapes, a
/// connector and a note goes through the writer and back out of the file.
#[test]
fn a_board_opens_back_from_its_file() {
    let mut st = ToileState::new();
    let a = frame(&mut st, 0.0, "Intro");
    let b = frame(&mut st, 2000.0, "Plan");
    let left = rect(&mut st, 10.0);
    let right = rect(&mut st, 400.0);
    st.handle_command(ToileCommand::CreateConnector {
        from: left,
        from_anch: crate::logic::document::values::Anchor::Right,
        to: right,
        to_anch: crate::logic::document::values::Anchor::Left,
        path_type: crate::logic::document::values::PathType::Straight,
        arrows: crate::logic::document::values::EndCaps {
            start: crate::message::Cap::Plain,
            end: crate::message::Cap::Arrow,
        },
    });
    st.handle_command(ToileCommand::SetSlideOrder {
        order: vec![a.clone(), b],
    });
    st.handle_command(ToileCommand::EditNotes {
        frame: a,
        base: String::new(),
        delta: TextDelta {
            at: Pos::<Char>::ZERO,
            delete: Len::<Char>::ZERO,
            insert: "hello".to_owned(),
        },
    });
    let export = st.export_pptx_deck().expect("a deck");
    let bytes: Payload<FileBytes> = ambre_pptx::write(&export.deck).expect("the deck writes");
    let mut package = Package::open(bytes.as_bytes()).expect("the file opens back");
    let part = |p: &str| PartName::new(p).expect("a part name");
    let slide1 = String::from_utf8(
        package
            .part(&part("/ppt/slides/slide1.xml"))
            .expect("the part reads")
            .expect("a first slide")
            .as_bytes()
            .to_vec(),
    )
    .expect("UTF-8");
    assert!(slide1.contains("p:cxnSp"), "the connector leaves");
    assert!(slide1.contains("stCxn"), "bound to its first shape");
    assert!(package.contains(&part("/ppt/slides/slide2.xml")));
    assert!(!package.contains(&part("/ppt/slides/slide3.xml")));
    let rels = package
        .relationships(&part("/ppt/slides/slide1.xml"))
        .expect("read");
    assert!(
        rels.iter()
            .any(|r| r.kind.as_str().ends_with("/notesSlide"))
    );
}
