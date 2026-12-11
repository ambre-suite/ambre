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
