use super::*;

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
