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

/// The unit tests of this module.
#[cfg(test)]
#[path = "peer_tests.rs"]
mod tests;
