// ambre-draw/src/peer.rs
// ============================================================================
// The shared cross-app presence-colour algorithm.
//
// Every collaborator is painted in a stable colour derived purely from the seed
// bytes of their canonical `Id<User>`. The colour is one avatar colour of the
// mockups. The mapping is a pure function of those 16
// bytes: no per-app state, no random salt. The same user therefore keeps one
// colour across Prose, Trame and Toile. The colour holds even when they are
//
// signed in from two devices (`toile-presence`). Its home is `ambre-draw`
// because that is the render-primitives crate every app's canvas already
// depends on. It is seeded on the canonical `Id<User>` (not a raw `Uuid`), so the
// newtype is preserved end-to-end through presence. That is the sole reason
// `ambre-draw` takes a scoped `ambre-core` dependency (types only).
// ============================================================================

use ambre_core::Rgb;
use ambre_core::id::{Id, User};

use crate::Color;

/// The identity colour of the given peer, seeded on their canonical
/// [`Id<User>`] (`PROFILE-002`).
///
/// The id bytes are folded with FNV-1a, and the hash picks one colour of
/// [`IDENTITY_COLOURS`], the avatar colours of the chrome mockups. The same
/// colour draws the avatar, the cursor and the selection of that user.
pub fn peer_color(user_id: &Id<User>) -> Color {
    let [r, g, b] = identity_rgb(user_id).channels();
    Color::from_rgba8(r, g, b, 255)
}

/// The colour of [`peer_color`] as an [`Rgb`]. The DOM chrome draws a user
/// with it beside the canvas: an avatar, a member row.
pub fn peer_rgb(user_id: &Id<User>) -> Rgb {
    identity_rgb(user_id)
}

/// The avatar colours of the chrome mockup and of the Murmure mockup, in
/// the order the two files name them. Each one carries the white initials
/// of an avatar.
pub const IDENTITY_COLOURS: [Rgb; 9] = [
    OWN_GOLD,
    Rgb::from_channels(0x2f, 0x6f, 0xd6),
    Rgb::from_channels(0x2f, 0x8f, 0x5b),
    Rgb::from_channels(0x8a, 0x4f, 0xd1),
    Rgb::from_channels(0x13, 0x8a, 0x86),
    Rgb::from_channels(0xc2, 0x3a, 0x78),
    Rgb::from_channels(0x3f, 0x8a, 0x2f),
    Rgb::from_channels(0x8f, 0x6a, 0x00),
    Rgb::from_channels(0x5b, 0x64, 0x72),
];

/// The first avatar colour, the gold of the signed-in user of the shared
/// chrome mockup.
const OWN_GOLD: Rgb = Rgb::from_channels(0xc9, 0xa2, 0x27);

/// The colour of [`IDENTITY_COLOURS`] the id seed bytes pick, folded with
/// FNV-1a.
fn identity_rgb(user_id: &Id<User>) -> Rgb {
    let mut hash: u32 = 0x811c_9dc5;
    for &b in user_id.as_bytes() {
        hash ^= u32::from(b);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    // The remainder is below the length, so the lookup always finds a
    // colour; the first one stands in for a miss that cannot happen.
    let at = usize::try_from(hash).unwrap_or(0) % IDENTITY_COLOURS.len();
    IDENTITY_COLOURS.get(at).copied().unwrap_or(OWN_GOLD)
}

#[cfg(test)]
mod tests {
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
}
