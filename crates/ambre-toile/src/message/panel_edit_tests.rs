use super::*;
use crate::message::{FontFamily, FontSizeChoice, FontSpec, Shadow};

/// `TOILE-UI-172`: each look edit writes its own field, clamped to its range,
/// and leaves every other field as the element holds it.
#[test]
fn a_panel_edit_keeps_every_field_it_did_not_edit() {
    let base = ElementStyle {
        fill: Some(Rgba::from_bits(0x1122_33ff)),
        stroke: Some(Rgba::from_bits(0x4455_66ff)),
        stroke_w: Px::<StoredBoard>::new(3.0),
        opacity: Bounded::<Opacity>::clamped(0.5),
        corner: Px::<StoredBoard>::new(7.0),
        text_color: Some(Rgba::from_bits(0x7788_99ff)),
        shadow: Some(Shadow {
            dx: Px::<StoredBoard>::new(1.0),
            dy: Px::<StoredBoard>::new(2.0),
            blur: Px::<StoredBoard>::new(4.0),
            color: Rgba::from_bits(0x0000_0040),
        }),
        font: FontSpec {
            family: Some(FontFamily::Other("Comic Sans MS".to_owned())),
            size: FontSizeChoice::from_whole_points(Some(18)),
            ..FontSpec::default()
        },
        ..ElementStyle::default()
    };
    let after = |edit: LookEdit| {
        let mut style = base.clone();
        edit.apply_to(&mut style);
        style
    };
    let mut want = base.clone();
    want.fill = None;
    assert_eq!(after(LookEdit::Fill(None)), want);
    want = base.clone();
    want.stroke = None;
    assert_eq!(after(LookEdit::Stroke(None)), want);
    want = base.clone();
    want.stroke_w = Px::<StoredBoard>::ZERO;
    assert_eq!(after(LookEdit::StrokeWidth(Px::new(-2.0))), want);
    want = base.clone();
    want.opacity = Bounded::<Opacity>::OPAQUE;
    assert_eq!(after(LookEdit::Opacity(Bounded::clamped(2.0))), want);
}

/// `CHROME-335`: a corner edit writes the radius alone, floored at zero.
#[test]
fn a_corner_edit_writes_the_radius_alone() {
    let before = ElementStyle::default();
    let mut style = before.clone();
    LookEdit::Corner(Px::new(10.0)).apply_to(&mut style);
    assert_eq!(style.corner, Px::<StoredBoard>::new(10.0));
    style.corner = before.corner;
    assert_eq!(style, before, "no other field moved");
    LookEdit::Corner(Px::new(-3.0)).apply_to(&mut style);
    assert_eq!(style.corner, Px::<StoredBoard>::ZERO);
}

/// `CHROME-688`: the edits that wait for one command keep one edit per
/// field, the last one, and none of them drops another field.
#[test]
fn a_waiting_edit_replaces_its_own_field_alone() {
    let mut waiting = Vec::new();
    for edit in [
        LookEdit::Fill(None),
        LookEdit::StrokeWidth(Px::new(2.0)),
        LookEdit::StrokeWidth(Px::new(5.0)),
    ] {
        edit.wait_in(&mut waiting);
    }
    assert_eq!(
        waiting,
        [LookEdit::Fill(None), LookEdit::StrokeWidth(Px::new(5.0))]
    );
}
