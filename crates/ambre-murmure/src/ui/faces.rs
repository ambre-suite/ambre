//! The faces of the avatars the canvases draw (`ambre-spec-profile.md
//! section 3`).
//!
//! The Logic thread decodes each picture the page holds and masks it to a
//! circle. The view keeps the faces here, and each face of a member draws
//! the picture in place of the initials (`PROFILE-003`).

use ambre_bus::AvatarFace;
use ambre_core::id::{Avatar, Id, User};
use ambre_draw::{ImageKey, ImageSource};
use std::collections::HashMap;

/// The face of each user whose picture the page holds.
#[derive(Debug, Default)]
pub struct Faces {
    held: HashMap<Id<User>, AvatarFace>,
}

impl Faces {
    /// Take the face of `user`, or drop it for `None`: the user then shows
    /// their initials. Answers whether a paint changes.
    pub fn land(&mut self, user: Id<User>, face: Option<AvatarFace>) -> bool {
        match face {
            Some(face) => {
                self.held.insert(user, face);
                true
            }
            None => self.held.remove(&user).is_some(),
        }
    }

    /// The picture a face of `user` draws, `None` for the initials.
    pub fn image_of(&self, user: Id<User>) -> Option<ImageSource<'_>> {
        self.held.get(&user).map(|face| ImageSource {
            key: key_of(face.avatar),
            pixels: &face.pixels,
            size: face.size,
        })
    }
}

/// The key of the samples of `avatar`. Each picture has an id of its own, so
/// a new picture is a new texture and the old one is never shown for it.
fn key_of(avatar: Id<Avatar>) -> ImageKey {
    let folded = avatar
        .as_bytes()
        .iter()
        .fold(0u64, |acc, byte| acc.rotate_left(8) ^ u64::from(*byte));
    ImageKey::new(folded)
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "faces_tests.rs"]
mod tests;
