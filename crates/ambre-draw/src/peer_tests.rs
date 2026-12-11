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

/// Every user takes one of the avatar colours of the mockups, and the
/// hash reaches each of them (`PROFILE-002`).
#[test]
fn a_user_takes_one_of_the_mockup_avatar_colours() {
    let mut seen = [false; IDENTITY_COLOURS.len()];
    for seed in 0..=u8::MAX {
        let colour = peer_rgb(&Id::<User>::from_bytes([seed; 16]));
        let at = IDENTITY_COLOURS.iter().position(|c| *c == colour);
        assert!(at.is_some(), "{colour:?} is no avatar colour");
        if let Some(slot) = at.and_then(|i| seen.get_mut(i)) {
            *slot = true;
        }
    }
    assert!(seen.iter().all(|s| *s), "each colour is reached: {seen:?}");
    assert_eq!(IDENTITY_COLOURS.first(), Some(&OWN_GOLD));
}

/// The initials of each avatar colour read at 4.5 to 1 or more, white
/// on the dark fills and black on the light ones (`PROFILE-010`).
#[test]
fn the_initials_of_each_avatar_colour_read_at_four_and_a_half_to_one() {
    for colour in IDENTITY_COLOURS {
        let ink = colour.initials_ink();
        assert!(
            colour.contrast(ink) >= 4.5,
            "{colour:?} with {ink:?} reads at {}",
            colour.contrast(ink)
        );
    }
    assert_eq!(OWN_GOLD.initials_ink(), Rgb::BLACK, "the gold is light");
    assert_eq!(
        Rgb::from_channels(0x5b, 0x64, 0x72).initials_ink(),
        Rgb::WHITE,
        "the slate is dark"
    );
}

#[test]
fn opaque() {
    // Presence colours are always fully opaque; alpha is applied by the
    // caller per overlay element (halo vs cursor vs laser trail).
    let c = peer_color(&Id::<User>::from_bytes([42u8; 16]));
    assert_eq!(c.components[3], 1.0);
}
