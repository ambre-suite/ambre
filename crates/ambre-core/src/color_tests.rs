use super::{Alpha, Opacity, Rgb, Rgba};
use crate::Bounded;

#[test]
fn an_opacity_reads_back_through_its_fraction() {
    for raw in [0.0_f32, 0.25, 0.5, 1.0] {
        let o = Bounded::<Opacity>::clamped(raw);
        assert_eq!(Bounded::<Opacity>::of_fraction(o.fraction()), o);
        assert_eq!(o.fraction().get(), raw);
    }
}

// One orange in the two packings: red 0xff, green 0x80, blue 0x20,
// alpha 0x40.
const ORANGE_RGBA: u32 = 0xff80_2040;
const ORANGE_RGB: u32 = 0x00ff_8020;

/// A test fraction of `0.0 ..= 1.0`, as a transition phase is.
enum Share {}
impl crate::bounded::Bounds for Share {
    type Repr = f64;
    const MIN: f64 = 0.0;
    const MAX: f64 = 1.0;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Share");
    const REFUSAL: crate::bounded::Refusal = crate::bounded::Refusal::new("a share, not ", "");
}

#[test]
fn an_opacity_interpolates_at_a_typed_fraction_from_one_end_to_the_other() {
    let (from, to) = (Bounded::<Opacity>::TRANSPARENT, Bounded::<Opacity>::OPAQUE);
    let at = |t: f64| from.lerp(to, Bounded::<Share>::new(t).expect("in range"));
    assert_eq!(at(0.0), from);
    assert_eq!(at(1.0), to);
    assert_eq!(at(0.5), Bounded::<Opacity>::clamped(0.5));
}

#[test]
fn each_packing_reads_the_known_channels() {
    assert_eq!(
        Rgba::from_bits(ORANGE_RGBA).channels(),
        [0xff, 0x80, 0x20, 0x40]
    );
    assert_eq!(Rgb::from_bits(ORANGE_RGB).channels(), [0xff, 0x80, 0x20]);
    assert_eq!(
        Rgba::from_channels(0xff, 0x80, 0x20, 0x40).bits(),
        ORANGE_RGBA
    );
    assert_eq!(Rgb::from_channels(0xff, 0x80, 0x20).bits(), ORANGE_RGB);
}

#[test]
fn a_conversion_keeps_the_channels() {
    let rgba = Rgba::from_bits(ORANGE_RGBA);
    let rgb = Rgb::from_bits(ORANGE_RGB);
    assert_eq!(rgba.rgb(), rgb);
    assert_eq!(rgb.to_rgba(Alpha::new(0x40)), rgba);
    assert_eq!(rgba.rgb().to_rgba(Alpha::new(0x40)), rgba);
}

#[test]
fn rgb_drops_a_top_byte() {
    assert_eq!(Rgb::from_bits(0x40ff_8020).bits(), ORANGE_RGB);
}

#[test]
fn a_colour_prints_as_its_css_hex() {
    assert_eq!(Rgba::from_bits(ORANGE_RGBA).to_string(), "#ff802040");
    assert_eq!(Rgb::from_bits(ORANGE_RGB).to_string(), "#ff8020");
    assert_eq!(Rgb::from_bits(0x0000_0102).to_string(), "#000102");
}

#[test]
fn each_packing_serializes_as_its_integer() {
    let json = serde_json::to_string(&Rgb::from_bits(ORANGE_RGB)).ok();
    assert_eq!(json, serde_json::to_string(&ORANGE_RGB).ok());
    let bytes = postcard::to_allocvec(&Rgba::from_bits(ORANGE_RGBA)).ok();
    assert_eq!(bytes, postcard::to_allocvec(&ORANGE_RGBA).ok());
    let back: Option<Rgb> = serde_json::from_str("16744480").ok();
    assert_eq!(back, Some(Rgb::from_bits(ORANGE_RGB)));
}

#[test]
fn an_opacity_lies_between_zero_and_one() {
    assert_eq!(Bounded::<Opacity>::new(1.5), None);
    assert_eq!(Bounded::<Opacity>::new(f32::NAN), None);
    assert_eq!(
        Bounded::<Opacity>::clamped(-1.0),
        Bounded::<Opacity>::TRANSPARENT
    );
    assert_eq!(
        Bounded::<Opacity>::clamped(f32::NAN),
        Bounded::<Opacity>::TRANSPARENT
    );
    assert_eq!(
        Bounded::<Opacity>::OPAQUE.scaled(2.0),
        Bounded::<Opacity>::OPAQUE
    );
    assert_eq!(
        Bounded::<Opacity>::new(0.5).unwrap().fade(Alpha::OPAQUE),
        Alpha::new(128)
    );
    let past: Result<Bounded<Opacity>, _> = serde_json::from_str("2.0");
    assert!(past.is_err(), "a decoded opacity past 1 is refused");
}

/// A `const` opacity holds the range a run-time one holds.
#[test]
fn a_const_opacity_lies_between_zero_and_one() {
    const PAST: Bounded<Opacity> = Bounded::<Opacity>::clamped(3.0);
    const BELOW: Bounded<Opacity> = Bounded::<Opacity>::clamped(-0.5);
    const NOT_A_NUMBER: Bounded<Opacity> = Bounded::<Opacity>::clamped(f32::NAN);
    const FAINT: Bounded<Opacity> = Bounded::<Opacity>::clamped(0.3);
    assert_eq!(PAST, Bounded::<Opacity>::OPAQUE);
    assert_eq!(BELOW, Bounded::<Opacity>::TRANSPARENT);
    assert_eq!(NOT_A_NUMBER, Bounded::<Opacity>::TRANSPARENT);
    assert_eq!(FAINT, Bounded::<Opacity>::new(0.3).expect("in range"));
}
