use super::*;

/// The phase `t`, for a test that names it by value.
fn at(t: f64) -> Bounded<Phase> {
    Bounded::<Phase>::clamped(t)
}

fn snap(id: &str, bounds: Rect, rotation: f64, opacity: f32, fill: Option<Rgba>) -> SnapElement {
    SnapElement {
        id: Id::<Element>::from_text(id.to_owned()),
        bounds,
        rotation: ambre_core::Radians::new(rotation),
        opacity: ambre_core::Bounded::<ambre_core::Opacity>::new(opacity).unwrap(),
        fill,
    }
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect::new(x, y, x + w, y + h)
}

#[test]
fn shared_id_tweens_at_midpoint() {
    let a = snap(
        "e1",
        rect(0.0, 0.0, 10.0, 10.0),
        0.0,
        1.0,
        Some(Rgba::from_bits(0x0000_00FF)),
    );
    let b = snap(
        "e1",
        rect(20.0, 40.0, 30.0, 50.0),
        2.0,
        0.0,
        Some(Rgba::from_bits(0x0000_FFFF)),
    );
    let from = FrameSnapshot {
        elements: vec![a.clone()],
    };
    let to = FrameSnapshot {
        elements: vec![b.clone()],
    };
    let out = smart_animate(&from, &to, at(0.5));
    assert_eq!(out.len(), 1);
    let m = &out[0];
    assert_eq!(m.id, Id::<Element>::from_text("e1".to_owned()));
    // Geometry / rotation / opacity are the exact midpoints.
    assert_eq!(m.bounds, rect(10.0, 20.0, 20.0, 30.0));
    assert_eq!(m.rotation, ambre_core::Radians::new(1.0));
    assert_eq!(m.opacity.get(), 0.5);
    // Blue channel midpoint of 0x00 -> 0xFF is 0x80 (128), alpha stays 0xFF.
    assert_eq!(m.fill, Some(Rgba::from_bits(0x0000_80FF)));
}

#[test]
fn new_element_fades_in() {
    let b = snap(
        "new",
        rect(0.0, 0.0, 5.0, 5.0),
        0.0,
        0.8,
        Some(Rgba::from_bits(0xAABB_CCFF)),
    );
    let from = FrameSnapshot::default();
    let to = FrameSnapshot {
        elements: vec![b.clone()],
    };
    let out = smart_animate(&from, &to, at(0.25));
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].id, b.id);
    assert_eq!(out[0].bounds, b.bounds); // geometry held at target
    assert!((out[0].opacity.get() - 0.8 * 0.25).abs() < 1e-6);
}

#[test]
fn gone_element_fades_out() {
    let a = snap(
        "old",
        rect(1.0, 2.0, 3.0, 4.0),
        0.5,
        0.6,
        Some(Rgba::from_bits(0x1122_33FF)),
    );
    let from = FrameSnapshot {
        elements: vec![a.clone()],
    };
    let to = FrameSnapshot::default();
    let out = smart_animate(&from, &to, at(0.25));
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].id, a.id);
    assert_eq!(out[0].bounds, a.bounds); // geometry held at source
    assert!((out[0].opacity.get() - 0.6 * 0.75).abs() < 1e-6);
}

#[test]
fn endpoints_reproduce_source_and_target() {
    let a = snap(
        "e",
        rect(0.0, 0.0, 10.0, 10.0),
        0.0,
        1.0,
        Some(Rgba::from_bits(0x0000_00FF)),
    );
    let b = snap(
        "e",
        rect(100.0, 100.0, 20.0, 20.0),
        3.0,
        0.2,
        Some(Rgba::from_bits(0xFFFF_FFFF)),
    );
    // t = 0 reproduces A, t = 1 reproduces B.
    let at0 = AnimatedElement::lerp(&a, &b, Bounded::<Phase>::MIN);
    assert_eq!(at0.bounds, a.bounds);
    assert_eq!(at0.rotation, a.rotation);
    assert_eq!(at0.opacity, a.opacity);
    assert_eq!(at0.fill, a.fill);
    let at1 = AnimatedElement::lerp(&a, &b, Bounded::<Phase>::MAX);
    assert_eq!(at1.bounds, b.bounds);
    assert_eq!(at1.rotation, b.rotation);
    // f32 lerp `a + (b - a) * 1.0` reproduces b within rounding.
    assert!((at1.opacity.get() - b.opacity.get()).abs() < 1e-6);
    assert_eq!(at1.fill, b.fill);
    // Fade endpoints.
    assert_eq!(
        AnimatedElement::fade_in(&b, Bounded::<Phase>::MIN)
            .opacity
            .get(),
        0.0
    );
    assert_eq!(
        AnimatedElement::fade_in(&b, Bounded::<Phase>::MAX).opacity,
        b.opacity
    );
    assert_eq!(
        AnimatedElement::fade_out(&a, Bounded::<Phase>::MIN).opacity,
        a.opacity
    );
    assert_eq!(
        AnimatedElement::fade_out(&a, Bounded::<Phase>::MAX)
            .opacity
            .get(),
        0.0
    );
}

#[test]
fn mixed_membership_classifies_each_id() {
    let a = snap("a", rect(0.0, 0.0, 1.0, 1.0), 0.0, 1.0, None);
    let b = snap("b", rect(0.0, 0.0, 1.0, 1.0), 0.0, 1.0, None);
    let a2 = snap("a", rect(5.0, 5.0, 1.0, 1.0), 0.0, 1.0, None);
    let c = snap("c", rect(0.0, 0.0, 1.0, 1.0), 0.0, 1.0, None);
    // from = {a, b}, to = {a, c}
    let from = FrameSnapshot {
        elements: vec![a, b],
    };
    let to = FrameSnapshot {
        elements: vec![a2, c],
    };
    let out = smart_animate(&from, &to, at(0.5));
    // a tweened, c faded in, b faded out -> three animated elements.
    assert_eq!(out.len(), 3);
    // Order: to's order (a, c) then the fade-outs (b).
    assert_eq!(out[0].id, Id::<Element>::from_text("a".to_owned()));
    assert_eq!(out[0].bounds, rect(2.5, 2.5, 1.0, 1.0)); // tween midpoint
    assert_eq!(out[1].id, Id::<Element>::from_text("c".to_owned()));
    assert_eq!(out[1].opacity.get(), 0.5); // fade in at t=0.5
    assert_eq!(out[2].id, Id::<Element>::from_text("b".to_owned()));
    assert_eq!(out[2].opacity.get(), 0.5); // fade out at t=0.5
}

#[test]
fn empty_frames() {
    let e = snap("x", rect(0.0, 0.0, 1.0, 1.0), 0.0, 1.0, None);
    // both empty -> nothing.
    assert!(
        smart_animate(
            &FrameSnapshot::default(),
            &FrameSnapshot::default(),
            at(0.5)
        )
        .is_empty()
    );
    // from empty -> all fade in.
    let to = FrameSnapshot {
        elements: vec![e.clone()],
    };
    let out = smart_animate(&FrameSnapshot::default(), &to, at(0.5));
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].opacity.get(), 0.5);
    // to empty -> all fade out.
    let from = FrameSnapshot { elements: vec![e] };
    let out = smart_animate(&from, &FrameSnapshot::default(), at(0.5));
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].opacity.get(), 0.5);
}

/// `TOILE-FEAT-108`: the easing curve rises from 0 at 0 to 1 at 1, and never
/// decreases between them.
#[test]
fn ease_in_out_cubic_curve() {
    let ease = |t: f64| ease_in_out_cubic(at(t)).get();
    assert_eq!(ease(0.0), 0.0);
    assert_eq!(ease(1.0), 1.0);
    assert!((ease(0.5) - 0.5).abs() < 1e-9);
    // Monotonic non-decreasing over the unit interval.
    let mut prev = -1.0;
    for i in 0..=100 {
        let v = ease(f64::from(i) / 100.0);
        assert!(v >= prev, "ease must be monotonic");
        prev = v;
    }
    // Out-of-range clamps.
    assert_eq!(ease(-1.0), 0.0);
    assert_eq!(ease(2.0), 1.0);
}

/// `TOILE-FEAT-109`: a phase stays in `0.0 ..= 1.0`, and a NaN clock reads as the source,
/// so no interpolation it weights turns NaN.
#[test]
fn a_phase_stays_in_the_unit_interval_and_is_never_nan() {
    assert_eq!(Bounded::<Phase>::clamped(f64::NAN), Bounded::<Phase>::MIN);
    assert_eq!(Bounded::<Phase>::clamped(-3.0), Bounded::<Phase>::MIN);
    assert_eq!(Bounded::<Phase>::clamped(7.0), Bounded::<Phase>::MAX);
    assert_eq!(
        Bounded::<Phase>::clamped(f64::INFINITY),
        Bounded::<Phase>::MAX
    );
    let a = snap("a", rect(0.0, 0.0, 10.0, 10.0), 0.0, 1.0, None);
    let b = snap("a", rect(10.0, 10.0, 10.0, 10.0), 1.0, 0.5, None);
    let mid = AnimatedElement::lerp(&a, &b, Bounded::<Phase>::clamped(f64::NAN).eased());
    assert_eq!(mid.bounds, a.bounds);
    assert!(mid.opacity.get().is_finite());
}
