use super::*;

/// The DOM colour of a user is their canvas colour, without its alpha.
#[test]
fn the_dom_colour_is_the_canvas_colour() {
    let user = Id::<User>::from_bytes([7u8; 16]);
    let [r, g, b, _] = peer_color(&user).to_rgba8().to_u8_array();
    assert_eq!(peer_rgb(&user).channels(), [r, g, b]);
}

#[test]
fn stable_and_pure() {
    let user = Id::<User>::from_bytes([7u8; 16]);
    assert_eq!(peer_color(&user), peer_color(&user));
}

#[test]
fn distinct_seeds_usually_differ() {
    // Not a guarantee for every pair, but two arbitrary users should not
    // collapse to the same colour in the common case.
    let a = peer_color(&Id::<User>::from_bytes([1u8; 16]));
    let b = peer_color(&Id::<User>::from_bytes([2u8; 16]));
    assert_ne!(a, b);
}

/// A hue lies below 360 degrees, and the peer colour reads it as before:
/// red at zero, green at 120, blue at 240.
#[test]
fn a_hue_lies_below_360_and_spans_the_wheel() {
    assert_eq!(Bounded::<Hue>::new(360), None);
    assert_eq!(Bounded::<Hue>::new(359), Some(Bounded::MAX));
    let channels = |degrees| Bounded::<Hue>::new(degrees).map(|hue| hue_rgb(hue).channels());
    assert_eq!(channels(0), Some([211, 69, 69]));
    assert_eq!(channels(120), Some([69, 211, 69]));
    assert_eq!(channels(240), Some([69, 69, 211]));
    assert!(hue_of_user(&Id::<User>::from_bytes([9u8; 16])).get() < 360);
}

#[test]
fn opaque() {
    // Presence colours are always fully opaque; alpha is applied by the
    // caller per overlay element (halo vs cursor vs laser trail).
    let c = peer_color(&Id::<User>::from_bytes([42u8; 16]));
    assert_eq!(c.components[3], 1.0);
}
