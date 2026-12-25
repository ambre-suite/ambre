//! The avatar picture of a user, decoded for the canvas of the page
//! (`ambre-spec-profile.md section 3`).
//!
//! The DOM shows the JPEG the relay serves as it is. A canvas paints samples,
//! so the page hands this thread the picture of each user it draws. The
//! converter thread decodes it at [`FACE_EDGE`], off the render thread and off
//! this one (`ARCH-097`). This thread masks it to the circle of an avatar, so
//! the view draws the samples with no work of its own.

use super::*;
use ambre_bus::AvatarFace;
use ambre_core::id::{Avatar, User};
use ambre_core::{AvatarJpeg, Image, Payload, Px, RgbaPixels, Size};

/// The side a face decodes at. The largest face, in a call tile of the grid,
/// draws 96 px wide. 128 samples keep it sharp on most screens, for 64 KiB a
/// user.
pub(crate) const FACE_EDGE: Px<Image> = Px::new(128);

impl LogicState {
    /// Decode the picture `avatar` of `user_id` for the canvas of the page.
    /// A file that is no square JPEG within the side of an avatar leaves no
    /// job, and the view draws the initials of the user.
    pub(crate) fn decode_face(
        &mut self,
        user_id: Id<User>,
        avatar: Id<Avatar>,
        picture: Payload<AvatarJpeg>,
    ) {
        match face_decode(picture) {
            Some(conversion) => self.offload(crate::converter_thread::Job {
                ticket: ambre_bus::next_request(),
                owner: crate::converter_thread::JobOwner::Face { user_id, avatar },
                work: crate::converter_thread::Work::Convert(conversion),
            }),
            None => self.send_face(user_id, None),
        }
    }

    /// The answer of the converter thread for the face of `user_id`. One the
    /// module refused, or that did not load, draws the initials of the user.
    pub(crate) fn faced(
        &mut self,
        user_id: Id<User>,
        avatar: Id<Avatar>,
        answer: Result<ambre_convert::images::Pixels, crate::converter_thread::JobFailure>,
    ) {
        let face = answer.ok().and_then(|pixels| {
            let size = pixels.size;
            masked(size, pixels.rgba).map(|pixels| AvatarFace {
                avatar,
                size,
                pixels,
            })
        });
        self.send_face(user_id, face);
    }

    fn send_face(&self, user_id: Id<User>, face: Option<AvatarFace>) {
        self.send_to_ui(UiEvent::Face { user_id, face });
    }
}

/// The decode the images module runs for the face of `picture`: a square
/// JPEG no wider than an avatar, scaled to [`FACE_EDGE`]. `None` for any
/// other file: every client encodes a square (`PROFILE-012`), so another
/// shape is no avatar.
fn face_decode(picture: Payload<AvatarJpeg>) -> Option<ambre_convert::Conversion> {
    use ambre_convert::jpeg;
    let stored = jpeg::stored_size(&picture)?;
    let edge = stored.width;
    if stored.height != edge || edge > ambre_bus::AVATAR_EDGE || edge == Px::new(0) {
        return None;
    }
    let side = edge.min(FACE_EDGE);
    Some(ambre_convert::Conversion::DecodeJpeg(jpeg::JpegDecode {
        data: picture.into_role(),
        bound: Size::new(ambre_bus::AVATAR_EDGE, ambre_bus::AVATAR_EDGE),
        size: Size::new(side, side),
        turn: jpeg::JpegTurn::Stored,
    }))
}

/// The samples of a square face, transparent outside the circle it holds.
/// The rim takes the share of each sample the circle covers, so the edge
/// reads smooth. `None` for samples that are not a square of `size`.
pub(crate) fn masked(
    size: Size<Px<Image>>,
    pixels: Payload<RgbaPixels>,
) -> Option<Payload<RgbaPixels>> {
    let side = size.width.get();
    let edge = usize::try_from(side).ok()?;
    let expected = edge.checked_mul(edge)?.checked_mul(4)?;
    if size.height.get() != side || pixels.as_bytes().len() != expected {
        return None;
    }
    let mut samples = pixels.into_bytes();
    let radius = f64::from(side) / 2.0;
    for (at, [_, _, _, alpha]) in samples.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (row, column) = (at / edge, at % edge);
        let dx = column as f64 + 0.5 - radius;
        let dy = row as f64 + 0.5 - radius;
        let cover = (radius - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
        *alpha = (f64::from(*alpha) * cover).round() as u8;
    }
    Some(Payload::new(samples))
}

/// The unit tests of this module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "faces_tests.rs"]
mod tests;
