use kurbo::{Point, Rect, Shape as _, Size, Vec2};

use crate::logic::command::{
    DisplayNode, DisplayViewport, InitContent, ToileCommand, ToileEvent, Viewport,
};
use loro::LoroValue;

use crate::logic::command::DisplayGeom;
use crate::logic::document::values::{ElementKind, ElementStyle, NodeId, ShapeKind, StrokePoint};
use crate::logic::state::names::ElementKey;
use crate::logic::state::{BoardKey, ToileState};
use ambre_core::id::{Element, Id};
use ambre_core::{Px, StoredBoard};

fn rect_at(x: f64, y: f64) -> ToileCommand {
    ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Rect),
        at: Point::new(x, y),
        size: Size::new(10.0, 10.0),
        content: InitContent::None,
        fill: None,
        correlate: None,
    }
}

fn create_rect(st: &mut ToileState, x: f64) -> Id<Element> {
    st.handle_command(rect_at(x, 0.0))
        .display
        .into_iter()
        .find_map(|e| match e {
            ToileEvent::ElementCreated { id, .. } => Some(id),
            _ => None,
        })
        .expect("CreateElement must report the element it minted")
}

fn painted_elements(vp: &DisplayViewport) -> Vec<Id<Element>> {
    vp.nodes
        .iter()
        .filter_map(|n| match n {
            DisplayNode::Element(de) => Some(de.id.clone()),
            DisplayNode::Connector(_) => None,
        })
        .collect()
}

/// `derive_viewport_at` culls against the camera it is handed, not
/// `self.viewport`, and leaves `self.viewport` untouched.
#[test]
fn derive_viewport_at_uses_the_given_camera() {
    let mut st = ToileState::new();
    st.handle_command(rect_at(0.0, 0.0)); // near origin
    st.handle_command(rect_at(5000.0, 0.0)); // far away

    // The live camera sits at the origin: only the near rect is visible.
    let here = st.derive_viewport();
    assert_eq!(here.nodes.len(), 1, "origin camera sees the near rect only");

    // Borrow a far camera without disturbing the live one.
    let far = Viewport {
        center: Point::new(5000.0, 0.0),
        ..Viewport::default()
    };
    let there = st.derive_viewport_at(far);
    assert_eq!(there.nodes.len(), 1, "far camera sees the far rect only");
    assert_eq!(
        there.viewport, far,
        "the returned viewport is the borrowed one"
    );

    // The live viewport is unchanged: no mutate-then-restore.
    assert_eq!(st.derive_viewport().viewport, here.viewport);
}

/// `TOILE-UI-440`: a new board takes the grid unit of the mockup, the
/// scaffold keeps its own, and an undo does not retract the seed.
#[test]
fn a_new_board_takes_the_grid_unit_of_the_mockup() {
    let mut st = ToileState::new();
    assert_eq!(st.derive_viewport().grid_unit.get(), 32.0, "the scaffold");
    let out = st.handle_command(ToileCommand::SeedNewDocument);
    assert_eq!(st.derive_viewport().grid_unit.get(), 20.0, "the seed");
    // The seed answers its frame, so the view never draws the scaffold's
    // unit (`TOILE-UI-463`).
    assert!(
        out.display
            .iter()
            .any(|ev| matches!(ev, ToileEvent::ViewportData(dv) if dv.grid_unit.get() == 20.0)),
        "the seed answers the frame that carries its unit"
    );
    let _ = st.handle_command(ToileCommand::Undo);
    assert_eq!(
        st.derive_viewport().grid_unit.get(),
        20.0,
        "no undo takes it back"
    );
}

/// `TOILE-UI-279`: each frame carries the grid unit the board's register
/// holds, the one the scaffold wrote and then the one a peer wrote over it.
#[test]
fn a_frame_carries_the_boards_grid_unit() {
    let st = ToileState::new();
    assert_eq!(
        st.derive_viewport().grid_unit.get(),
        32.0,
        "the scaffold's unit"
    );
    let _ = crate::logic::state::board(&st.doc).insert(BoardKey::GridSize, 50.0);
    assert_eq!(
        st.derive_viewport().grid_unit.get(),
        50.0,
        "a rewritten unit"
    );
}

/// `TOILE-058` / `TOILE-121`: an element the document holds but the order
/// omits still paints, last, in an order every peer computes alike (by id).
#[test]
fn an_omitted_element_paints_last_in_id_order() {
    let mut st = ToileState::new();
    let listed = create_rect(&mut st, 0.0);
    let omitted: Vec<Id<Element>> = (1..=4)
        .map(|i| create_rect(&mut st, f64::from(i) * 40.0))
        .collect();
    for id in &omitted {
        st.debug_remove_layer_entry(&NodeId::Element(id.clone()));
    }

    let painted = painted_elements(&st.debug_viewport());
    assert_eq!(painted.len(), 5, "the omitted elements still paint");
    assert_eq!(painted[0], listed, "the listed element keeps its place");
    // The omitted tail is sorted by id: the fallback is deterministic rather
    // than the element map's iteration order (`TOILE-121`).
    let mut tail = painted[1..].to_vec();
    tail.sort();
    assert_eq!(&painted[1..], &tail[..], "the omitted tail is in id order");
}

/// `TOILE-268`: a stored pressure of 2.0, -0.5 or NaN reads clamped, so
/// the stroke still draws and raises no undecodable notice.
#[test]
fn an_out_of_range_pressure_reads_clamped() {
    let mut st = ToileState::new();
    let sample =
        |x: f32| StrokePoint::full_pressure(Px::<StoredBoard>::new(x), Px::<StoredBoard>::new(x));
    let id = st
        .handle_command(ToileCommand::CommitStroke {
            points: vec![sample(0.0), sample(10.0)],
            style: ElementStyle::default(),
        })
        .display
        .into_iter()
        .find_map(|e| match e {
            ToileEvent::ElementCreated { id, .. } => Some(id),
            _ => None,
        })
        .expect("CommitStroke must report the stroke it minted");
    // Three samples a foreign peer wrote, each 12 bytes like a `StrokePoint`.
    let forged: Vec<(f32, f32, f32)> =
        vec![(0.0, 0.0, 2.0), (5.0, 2.0, -0.5), (10.0, 5.0, f32::NAN)];
    let bytes = postcard::to_allocvec(&forged).expect("three f32 tuples encode");
    let em = st.element_map(&id).expect("the stroke is in the document");
    let _ = em.insert(ElementKey::Points, LoroValue::Binary(bytes.into()));
    st.doc.commit();

    let geom = st
        .derive_viewport()
        .nodes
        .into_iter()
        .find_map(|n| match n {
            DisplayNode::Element(de) if de.id == id => Some(de.geom),
            _ => None,
        });
    match geom {
        Some(DisplayGeom::Stroke(path)) => {
            assert!(!path.is_empty(), "the stroke draws")
        }
        other => panic!("the stroke paints as a stroke, not {other:?}"),
    }
    assert!(
        !st.undecodable.get(),
        "a clamped pressure is no decode failure"
    );
}

/// `TOILE-319`, audit `W445`: a stroke a peer wrote is read within the
/// sample bound, each sample inside the world bound. A coordinate that is
/// not finite reads as zero. A style's lengths are held inside the style
/// bound.
#[test]
fn a_peer_stroke_and_style_are_read_within_their_bounds() {
    let mut st = ToileState::new();
    let sample =
        |x: f32| StrokePoint::full_pressure(Px::<StoredBoard>::new(x), Px::<StoredBoard>::new(x));
    let id = st
        .handle_command(ToileCommand::CommitStroke {
            points: vec![sample(0.0), sample(10.0)],
            style: ElementStyle::default(),
        })
        .display
        .into_iter()
        .find_map(|e| match e {
            ToileEvent::ElementCreated { id, .. } => Some(id),
            _ => None,
        })
        .expect("a stroke");
    let bound = usize::try_from(super::super::derive::STROKE_MAX_SAMPLES.get()).expect("fits");
    let mut forged: Vec<(f32, f32, f32)> = vec![(f32::NAN, f32::INFINITY, 1.0), (1e30, -1e30, 1.0)];
    forged.extend((0..bound).map(|at| (at as f32, 0.0, 1.0)));
    let bytes = postcard::to_allocvec(&forged).expect("the samples encode");
    let em = st.element_map(&id).expect("the stroke");
    let _ = em.insert(ElementKey::Points, LoroValue::Binary(bytes.into()));
    st.doc.commit();
    let em = st.element_map(&id).expect("the stroke");
    let points = st.stroke_of(&em, Rect::new(0.0, 0.0, 1.0, 1.0));
    assert!(!points.is_empty());
    assert!(
        points
            .iter()
            .all(|p| p.x.is_finite() && p.y.is_finite() && p.x.abs() <= 1e6 && p.y.abs() <= 1e6),
        "each sample is finite and inside the world bound"
    );

    let huge = ElementStyle {
        stroke_w: Px::<StoredBoard>::new(f32::INFINITY),
        corner: Px::<StoredBoard>::new(1e30),
        ..ElementStyle::default()
    };
    let read = ElementStyle::try_from_bytes(&huge.to_bytes()).expect("a style");
    assert_eq!(read.stroke_w, Px::<StoredBoard>::new(0.0));
    assert_eq!(read.corner, crate::message::STYLE_MAX_LENGTH);
}

/// Where the board draws what `id` holds: the box of its outline or its line.
fn inked(st: &ToileState, id: &Id<Element>) -> Rect {
    match st.display_element(id).expect("on the board").geom {
        DisplayGeom::Path(path) => path.bounding_box(),
        DisplayGeom::Stroke(line) => line
            .iter()
            .map(|p| Rect::from_points(*p, *p))
            .reduce(|a, b| a.union(b))
            .expect("a line"),
        other => panic!("no ink: {:?}", std::mem::discriminant(&other)),
    }
}

/// `TOILE-383`: the outline of a path and the line of a pen follow the box, on
/// the board and in a file. A move carries them, and a resize scales them.
#[test]
fn the_ink_follows_its_box() {
    let made = |st: &mut ToileState, command| {
        let out = st.handle_command(command);
        let id = out.display.into_iter().find_map(|e| match e {
            ToileEvent::ElementCreated { id, .. } => Some(id),
            _ => None,
        });
        id.expect("an element")
    };
    let mut st = ToileState::new();
    let outline = kurbo::BezPath::from_svg("M0 0 L40 0 L40 20 Z").expect("a path");
    let path = made(
        &mut st,
        ToileCommand::CreateElement {
            kind: ElementKind::Shape(ShapeKind::Path),
            at: Point::ZERO,
            size: Size::new(40.0, 20.0),
            content: InitContent::Path(outline),
            fill: None,
            correlate: None,
        },
    );
    let sample = |x, y| StrokePoint::full_pressure(Px::new(x), Px::new(y));
    let line = made(
        &mut st,
        ToileCommand::CommitStroke {
            points: vec![sample(0.0, 0.0), sample(20.0, 10.0), sample(40.0, 20.0)],
            style: ElementStyle::default(),
        },
    );
    let near = |a: Rect, b: Rect| {
        let off = (a.origin() - b.origin()).hypot() + (a.size() - b.size()).to_vec2().hypot();
        off < 1e-3
    };
    for id in [&path, &line] {
        let at = |st: &ToileState| (inked(st, id), st.export_element(id).expect("an element"));
        assert!(near(at(&st).0, Rect::new(0.0, 0.0, 40.0, 20.0)), "{id:?}");
        st.handle_command(ToileCommand::MoveElements {
            ids: vec![id.clone()],
            delta: Vec2::new(100.0, 50.0),
        });
        assert!(near(at(&st).0, Rect::new(100.0, 50.0, 140.0, 70.0)));
        let to = Rect::new(0.0, 0.0, 80.0, 60.0);
        st.handle_command(ToileCommand::ResizeElement {
            id: id.clone(),
            new: to,
        });
        let (shown, file) = at(&st);
        assert!(near(shown, to), "{shown:?}");
        if let Some(path) = file.path {
            assert!(near(path.bounding_box(), to), "the file draws the same");
        }
    }
}
