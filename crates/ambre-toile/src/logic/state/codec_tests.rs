use super::*;
use crate::message::LookEdit;

/// `TOILE-282`: a free anchor reads back as it was written, and a fraction off the
/// side reads as the middle rather than outside the box.
#[test]
fn a_free_anchor_reads_back_and_a_fraction_off_the_side_reads_as_the_middle() {
    let quarter = Bounded::<UnitFraction>::new(0.25).expect("a fraction of the side");
    let free = Anchor::Free {
        u: quarter,
        v: Bounded::<UnitFraction>::HALF,
    };
    assert_eq!(encode_anchor(free), "f:0.25:0.5");
    assert_eq!(decode_anchor("f:0.25:0.5"), free);
    let off = Anchor::Free {
        u: Bounded::<UnitFraction>::HALF,
        v: Bounded::<UnitFraction>::HALF,
    };
    assert_eq!(decode_anchor("f:1.5:NaN"), off);
}

/// A detached element map that stores `outline` as its path.
fn path_element(outline: &str) -> Fields<ElementKey> {
    let doc = loro::LoroDoc::new();
    let em = Fields::<ElementKey>::new(doc.get_map("element"));
    em.insert(ElementKey::Path, outline).expect("a path text");
    em
}

/// `TOILE-316`, audit `W441`: a stored outline is read within its bound. An
/// arc of two huge radii reads as no outline, before `kurbo` cuts any curve.
/// A text past the byte bound and a count past the segment bound do too. A
/// huge point is held inside the world bound, and an honest outline reads
/// back whole.
#[test]
fn a_stored_outline_is_read_within_its_bound() {
    assert!(path_of(&path_element("M0 0 A1e45 1e45 0 1 1 1 0")).is_none());
    assert!(path_of(&path_element("M0 0 a1e45 1e45 0 1 1 1 0")).is_none());
    let long = format!(
        "M0 0{}",
        " L1 1".repeat(OUTLINE_MAX_BYTES.to_usize() / 5 + 1)
    );
    assert!(path_of(&path_element(&long)).is_none());
    let many = format!(
        "M0 0{}",
        "L1 1".repeat(usize::try_from(OUTLINE_MAX_SEGMENTS.get()).expect("fits") + 1)
    );
    assert!(path_of(&path_element(&many)).is_none());

    let huge = path_of(&path_element("M0 0 C1e45 1e45 -1e45 1e45 1 1")).expect("a cubic");
    let bound = Limits::default()
        .clamp_coord(Px::<Board>::new(f64::MAX))
        .get();
    assert!(
        huge.elements()
            .iter()
            .flat_map(|el| match *el {
                PathEl::CurveTo(a, b, p) => vec![a, b, p],
                PathEl::MoveTo(p) | PathEl::LineTo(p) => vec![p],
                PathEl::QuadTo(a, p) => vec![a, p],
                PathEl::ClosePath => Vec::new(),
            })
            .all(|p| p.x.abs() <= bound && p.y.abs() <= bound),
        "each point is held inside the world bound"
    );

    let honest = "M0 0L10 0Q20 10 10 20C0 20 0 10 0 0Z";
    let read = path_of(&path_element(honest)).expect("an honest outline");
    assert_eq!(
        read.to_svg(),
        BezPath::from_svg(honest).expect("svg").to_svg()
    );
}

/// `TOILE-366`: a shape whose tag a newer build wrote paints as a rectangle.
/// Each edit of this build leaves the stored tag alone, and each copy carries
/// it on. The newer build still reads its own shape.
#[test]
fn a_shape_tag_this_build_cannot_read_outlives_every_edit() {
    use crate::logic::command::{InitContent, ToileCommand, ToileEvent};
    use crate::logic::state::ToileState;
    use crate::message::{DisplayGeom, LockState};
    use kurbo::{Size, Vec2};

    let mut newer = ToileState::new();
    let made = newer.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Ellipse),
        at: Point::ZERO,
        size: Size::new(80.0, 40.0),
        content: InitContent::None,
        fill: None,
        correlate: None,
    });
    let id = made
        .display
        .iter()
        .find_map(|event| match event {
            ToileEvent::ElementCreated { id, .. } => Some(id.clone()),
            _ => None,
        })
        .expect("a shape");
    let em = newer.element_map(&id).expect("its map");
    em.insert(ElementKey::Shape, "star").expect("a newer tag");
    newer.doc.commit();

    let mut st = ToileState::new();
    st.apply_remote_snapshot(&newer.export_snapshot());
    let ids = vec![id.clone()];
    let edits = [
        ToileCommand::MoveElements {
            ids: ids.clone(),
            delta: Vec2::new(5.0, 5.0),
        },
        ToileCommand::ResizeElement {
            id: id.clone(),
            new: Rect::new(0.0, 0.0, 120.0, 60.0),
        },
        ToileCommand::RotateElement {
            id: id.clone(),
            radians: ambre_core::Radians::new(0.5),
        },
        ToileCommand::RestyleElements {
            ids: ids.clone(),
            edits: LookEdit::all_of(&ElementStyle {
                fill: Some(ambre_core::Rgba::from_bits(0x1122_33FF)),
                ..ElementStyle::default()
            }),
        },
        ToileCommand::SetText {
            id: id.clone(),
            base: String::new().into(),
            text: "Launch".into(),
        },
        ToileCommand::DuplicateElements {
            ids: ids.clone(),
            delta: Vec2::new(16.0, 16.0),
        },
        ToileCommand::LockElements {
            ids: ids.clone(),
            lock: LockState::Locked,
        },
        ToileCommand::LockElements {
            ids: ids.clone(),
            lock: LockState::Unlocked,
        },
        ToileCommand::DeleteElements { ids: ids.clone() },
        ToileCommand::Undo,
    ];
    for edit in edits {
        let what = format!("{edit:?}");
        let out = st.handle_command(edit);
        assert!(out.update.is_some(), "{what} writes");
    }
    let copied = st
        .handle_command(ToileCommand::CopyElements { ids, ticket: None })
        .display
        .into_iter()
        .find_map(|event| match event {
            ToileEvent::Clipboard(_, payload) => Some(payload),
            _ => None,
        })
        .expect("a payload");
    st.handle_command(ToileCommand::PasteElements {
        payload: copied,
        at: Point::new(300.0, 0.0),
    });

    let mut reopened = ToileState::new();
    reopened
        .import_snapshot(&st.export_snapshot())
        .expect("a board this build wrote");
    let shown: Vec<_> = reopened
        .debug_viewport()
        .nodes
        .into_iter()
        .filter_map(|node| match node {
            crate::message::DisplayNode::Element(e) => Some(e),
            crate::message::DisplayNode::Connector(_) => None,
        })
        .collect();
    assert_eq!(shown.len(), 3, "the shape, its duplicate and its paste");
    for e in shown {
        let DisplayGeom::Rect(label) = &e.geom else {
            panic!("an unread tag paints as a rectangle: {:?}", e.geom);
        };
        assert_eq!(label.text(), "Launch");
        let em = reopened.element_map(&e.id).expect("its map");
        assert_eq!(str_of(&em, ElementKey::Shape).as_deref(), Some("star"));
    }
}
