//! The browser side of the avatars. The ledger's steps fill the book of the
//! page here, and the picture the user picks leaves for the Sync worker.

use super::{AvatarLedger, AvatarStep};
use ambre_bus::RestCommand;
use ambre_chrome::{AvatarBook, HeldPicture, PictureSource};
use ambre_core::{AvatarJpeg, Payload, Validated};
use ambre_logic::app::{LogicCommand, UiEvent};

/// The ledger of the page and the book it fills.
pub(crate) struct AvatarPainter {
    ledger: AvatarLedger,
    book: AvatarBook,
    to_logic: crate::outbox::ShellOutbox,
}

impl AvatarPainter {
    /// A painter that fills `book` and asks for pictures through `to_logic`.
    pub(crate) fn new(book: AvatarBook, to_logic: crate::outbox::ShellOutbox) -> Self {
        Self {
            ledger: AvatarLedger::default(),
            book,
            to_logic,
        }
    }

    /// Apply each step `event` calls for to the book.
    pub(crate) fn paint(&mut self, event: &UiEvent) {
        for step in self.ledger.absorb(event) {
            match step {
                AvatarStep::Fetch(user_id) => {
                    self.to_logic.send(LogicCommand::Rest {
                        id: ambre_bus::next_request(),
                        cmd: RestCommand::FetchAvatar { user_id },
                    });
                }
                AvatarStep::Hold(user, fetched) => {
                    let Some(source) = object_url(&fetched.bytes) else {
                        continue;
                    };
                    let held = HeldPicture {
                        avatar: fetched.avatar,
                        source,
                    };
                    if let Some(replaced) = self.book.hold(user, held) {
                        revoke(&replaced);
                    }
                }
                AvatarStep::Drop(user) => {
                    if let Some(dropped) = self.book.drop_picture(user) {
                        revoke(&dropped);
                    }
                }
            }
        }
    }
}

/// An object URL over the bytes of a picture. The page revokes it once no
/// face shows it.
fn object_url(bytes: &Payload<AvatarJpeg>) -> Option<Validated<PictureSource>> {
    let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes.as_bytes()));
    let bag = web_sys::BlobPropertyBag::new();
    bag.set_type("image/jpeg");
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &bag).ok()?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).ok()?;
    Validated::parse(url).ok()
}

/// Free the object URL of a picture no face shows any more.
fn revoke(picture: &HeldPicture) {
    let _ = web_sys::Url::revoke_object_url(picture.source.as_str());
}

/// Open a file picker for a PNG or JPEG picture, and hand its bytes to the
/// Sync worker. The worker crops, scales and encodes it as the user's avatar
/// (`PROFILE-012`). A file the page cannot read earns a warning.
pub(crate) fn pick_picture(to_logic: crate::outbox::ShellOutbox, toasts: ambre_chrome::Toasts) {
    crate::platform::open_file_picker(
        ambre_chrome::FileAccept::Picture,
        ambre_chrome::commands::tr!(
            "This file could not be read.",
            "Ce fichier n'a pas pu \u{ea}tre lu."
        ),
        toasts,
        move |bytes| {
            to_logic.send(LogicCommand::Rest {
                id: ambre_bus::next_request(),
                cmd: RestCommand::SetAvatar {
                    file: bytes.into_role(),
                },
            });
        },
    );
}
