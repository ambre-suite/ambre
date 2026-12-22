//! The bounds of an avatar picture, which the client meets and the relay
//! holds (`ambre-spec-profile.md section 3`, `ambre-spec-budgets.md
//! section 6`).

use ambre_core::{Count, Image, Octets, Px};

/// The bytes an avatar picture stays under. The relay refuses a link and a
/// confirmation at or past it (`PROFILE-005`). A member list draws one
/// picture per member, so the cap bounds the list of a large space.
pub const AVATAR_CAP: Count<Octets> = Count::new(48 * 1024);

/// The edge of the square the client scales a picture to (`PROFILE-012`).
pub const AVATAR_EDGE: Px<Image> = Px::new(256);

/// A size no avatar picture takes: empty, or at [`AVATAR_CAP`] or past it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AvatarSizeRefused;

/// Checks that `size` is the size of an avatar picture the relay takes: at
/// least one byte, and under [`AVATAR_CAP`].
///
/// # Errors
///
/// [`AvatarSizeRefused`] for any other size.
pub fn check_avatar_size(size: Count<Octets>) -> Result<(), AvatarSizeRefused> {
    if size > Count::new(0) && size < AVATAR_CAP {
        Ok(())
    } else {
        Err(AvatarSizeRefused)
    }
}
