//! TrameView: the files of the pictures over the cells, and the ways one comes
//! onto the sheet.

use super::*;
use ambre_client_core::FileBytes;
use ambre_core::{Payload, Point, Px, View};

#[cfg(target_arch = "wasm32")]
use leptos::prelude::*;

use crate::message::{FloatingWrite, PictureSpot};

/// The pictures of one drop, and the point of the canvas they fell on.
#[derive(Clone)]
pub struct DroppedPictures {
    pub at: Point<Px<View>>,
    pub files: Vec<Payload<FileBytes>>,
}

impl TrameView {
    /// Ask for the files of the pictures in view, once each time they change.
    /// A full queue leaves the ask for the next frame.
    pub(super) fn want_pictures(&mut self) {
        let seen = self.state.pictures_in_view();
        if let Some(asked) = self.state.floating.asks_for(&seen)
            && self
                .send_command_lossless(TrameCommand::WantPictures(asked))
                .is_err()
        {
            return;
        }
        self.state.floating.asked_for(seen);
    }

    /// The samples of a picture came, or it failed.
    pub(super) fn take_media(
        &mut self,
        address: ambre_core::Validated<ambre_core::ContentHash>,
        shown: crate::message::PictureShown,
    ) {
        self.state.floating.take_media(address, shown);
        self.needs_full = true;
    }

    /// Store the picture the pasted page `html` holds, its corner on the
    /// active cell. The answer of the Logic thread selects it.
    pub(super) fn paste_picture(&mut self, html: String) {
        let at = PictureSpot {
            cell: self.state.active_cell(),
            inset: Point::default(),
        };
        let _ = self.send_floating(FloatingWrite::PastePicture { at, html });
    }

    /// Store the pictures the user dropped on the sheet, under the pointer. A
    /// drop on a header takes the active cell.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn take_dropped(&mut self) {
        if self.dropped.with_untracked(Option::is_none) || self.outbox.is_busy() {
            return;
        }
        let Some(DroppedPictures { at, files }) = self.dropped.try_update(Option::take).flatten()
        else {
            return;
        };
        let active = PictureSpot {
            cell: self.state.active_cell(),
            inset: Point::default(),
        };
        let at = self.state.picture_spot(at).unwrap_or(active);
        let _ = self.send_floating(FloatingWrite::AddPictures { at, files });
    }

    /// The host build mounts no chrome, so nothing is dropped.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn take_dropped(&mut self) {}
}
