//! The pictures of a copy and of a paste on another board
//! (`toile-clipboard`).
//!
//! The address of a picture is keyed by its board, so another one cannot read
//! what it names. A copy therefore carries the file of each picture too, once
//! it is fetched. Another board stores it as its own before the paste lands.

use ambre_bus::CopyTicket;
use ambre_bus::rest::{Request, RestEvent};
use ambre_client_core::{OwedFiles, TakenFile};
use ambre_core::crdt::CrdtName;
use ambre_core::hash::HashSet;
use ambre_core::index::Len;
use ambre_core::{ContentHash, MediaBytes, Payload, Seq, Validated};
use kurbo::{Point, Vec2};
use loro::LoroValue;

use super::ToileState;
use super::import::write_entry;
use super::names::{ElementKey, FieldValues, MediaKey, Root};
use crate::logic::command::{
    ClipElement, ClipFile, ClipPicture, ClipValue, ClipboardPayload, ToileError, ToileEvent,
    ToileOutcome, ToileRequest,
};
use crate::logic::interop::{Limits, clean_thumbnail, pasted_picture};

/// The most pictures one paste stores (`ambre-spec-budgets.md section 6`).
/// Each one is a request to the relay, and any page writes what a paste reads.
const PASTED_PICTURES_MAX: Len<ClipPicture> = Len::<ClipPicture>::new(256);

impl ambre_core::index::Axis for ClipPicture {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ClipPicture");
}

/// A copy answered with no file yet. It lives outside the board, which may
/// close before the files come (`TOILE-334`).
pub struct BoardCopy {
    ticket: Option<CopyTicket>,
    payload: ClipboardPayload,
    owed: OwedFiles,
}

impl BoardCopy {
    /// The address of the next file to fetch, `None` once each was.
    #[must_use]
    pub fn next_file(&self) -> Option<&Validated<ContentHash>> {
        self.owed.next_file()
    }

    /// Take the file [`Self::next_file`] names, `None` when it did not come.
    /// The file that passes the bound of a copy stays out, and so does each
    /// one after it (`TOILE-335`).
    pub fn take_file(&mut self, file: Option<Payload<MediaBytes>>) {
        let (address, file) = match self.owed.take(file) {
            TakenFile::Missing => return,
            TakenFile::Whole(address, file) => (address, ClipFile::Whole(file)),
            TakenFile::TooLarge(left) => {
                for picture in &mut self.payload.pictures {
                    if left.contains(&picture.hash) {
                        picture.file = ClipFile::TooLarge;
                    }
                }
                return;
            }
        };
        let mut pictures = self.payload.pictures.iter_mut();
        if let Some(picture) = pictures.find(|picture| picture.hash == address) {
            picture.file = file;
        }
    }

    /// The answer of the copy, with what became of its files. `None` when
    /// each still waits: the first answer stands.
    #[must_use]
    pub fn completed(self) -> Option<ToileEvent> {
        self.payload
            .pictures
            .iter()
            .any(|picture| picture.file != ClipFile::Waiting)
            .then_some(ToileEvent::Clipboard(self.ticket, self.payload))
    }
}

/// A paste whose pictures wait for their address on this board.
pub(super) struct PendingPaste {
    payload: ClipboardPayload,
    offset: Vec2,
    /// The uploads on their way, each with the address its picture had on
    /// the board it was copied from.
    uploads: Vec<(Seq<Request>, Validated<ContentHash>)>,
    /// Why a picture keeps its thumbnail, told once the paste lands.
    lost: Option<ToileError>,
}

/// The picture address `element` names, to read or to rename.
fn address_mut(element: &mut ClipElement) -> Option<&mut ClipValue> {
    let mut fields = element.fields.iter_mut();
    fields.find_map(|(key, value)| (*key == ElementKey::Hash).then_some(value))
}

/// The address `value` holds, `None` when it reads as none.
fn address_in(value: &ClipValue) -> Option<Validated<ContentHash>> {
    match value {
        ClipValue::Str(address) => Validated::<ContentHash>::parse(address.as_str()).ok(),
        _ => None,
    }
}

impl ToileState {
    /// Read the selection into a self-contained, id-free payload. Non-mutating:
    /// the UI stashes the result and may mirror it to the OS clipboard. The
    /// answer leaves at once, and once more when the files of its pictures are
    /// fetched (`TOILE-334`).
    pub(super) fn copy_elements(
        &mut self,
        ids: &[ambre_core::id::Id<ambre_core::id::Element>],
        ticket: Option<CopyTicket>,
    ) -> ToileOutcome {
        let (mut payload, _) = self.build_clipboard(ids);
        for element in &mut payload.elements {
            if let Some(hash) = address_mut(element).and_then(|value| address_in(value))
                && !payload.pictures.iter().any(|known| known.hash == hash)
            {
                payload.pictures.extend(self.clip_picture(hash));
            }
        }
        if let Some(owed) = OwedFiles::of(payload.pictures.iter().map(|p| p.hash.clone())) {
            self.copied = Some(BoardCopy {
                ticket,
                owed,
                payload: payload.clone(),
            });
        }
        ToileOutcome::display_only(vec![ToileEvent::Clipboard(ticket, payload)])
    }

    /// The copy that waits for its files, once, for the Logic dispatcher.
    pub fn take_copied_pictures(&mut self) -> Option<BoardCopy> {
        self.copied.take()
    }

    /// The media entry `hash` names, as a copy carries it (`TOILE-332`).
    pub(super) fn clip_picture(&self, hash: Validated<ContentHash>) -> Option<ClipPicture> {
        let loro::ValueOrContainer::Container(loro::Container::Map(entry)) =
            self.doc.get_map(Root::Media.as_str()).get(hash.as_str())?
        else {
            return None;
        };
        let LoroValue::Map(fields) = entry.get_value() else {
            return None;
        };
        let fields = FieldValues::<MediaKey>::new(&fields);
        let side = |key| match fields.get(key)? {
            LoroValue::I64(side) => u32::try_from(*side).ok().map(ambre_core::Px::new),
            _ => None,
        };
        let size = ambre_core::Size::new(side(MediaKey::W)?, side(MediaKey::H)?);
        let (LoroValue::String(mime), LoroValue::Binary(thumb)) =
            (fields.get(MediaKey::Mime)?, fields.get(MediaKey::Thumb)?)
        else {
            return None;
        };
        Some(ClipPicture {
            size,
            mime: ambre_core::MediaType::from(mime.as_str()),
            thumb: ambre_core::Payload::<ambre_core::ThumbnailPng>::new(thumb.to_vec()),
            file: ClipFile::Waiting,
            hash,
        })
    }

    /// Write the entry of each pasted picture this board lacks, without
    /// committing. A page may write the payload, so each value is held to the
    /// bounds of an import, and the thumbnail is encoded again (`TOILE-337`).
    pub(super) fn seed_clip_pictures(&self, pictures: &[ClipPicture]) {
        let media = self.doc.get_map(Root::Media.as_str());
        for picture in pictures {
            let known = matches!(picture.mime.as_str(), "image/png" | "image/jpeg");
            if media.get(picture.hash.as_str()).is_some()
                || !known
                || Limits::default().check_image_dims(picture.size).is_err()
            {
                continue;
            }
            if let Some(thumb) = clean_thumbnail(&picture.thumb) {
                write_entry(&media, &picture.hash, picture.size, &picture.mime, &thumb);
            }
        }
    }

    /// Insert a clipboard payload so that its box lands at `at`, as one undo
    /// item. It lands at once when this board holds each picture. The files of
    /// the others are stored first, and nothing is written until then
    /// (`TOILE-336`).
    pub(super) fn paste_elements(
        &mut self,
        mut payload: ClipboardPayload,
        at: Point,
    ) -> ToileOutcome {
        let offset = at - payload.origin.origin();
        if let Some(refused) = Self::paste_too_large(&payload) {
            return refused;
        }
        let media = self.doc.get_map(Root::Media.as_str());
        let named: HashSet<_> = payload
            .elements
            .iter_mut()
            .filter_map(|element| address_in(address_mut(element)?))
            .collect();
        payload.pictures.retain(|picture| {
            named.contains(&picture.hash) && media.get(picture.hash.as_str()).is_none()
        });
        payload.pictures.truncate(PASTED_PICTURES_MAX.to_usize());
        let mut uploads = Vec::new();
        let mut lost = None;
        let mut requests = Vec::new();
        for picture in &mut payload.pictures {
            // A page may write these bytes: they are held to what a file the
            // user chose is held to (`TOILE-337`).
            let file = match std::mem::replace(&mut picture.file, ClipFile::Waiting) {
                ClipFile::Whole(file) => pasted_picture(&file.into_role(), &Limits::default()),
                ClipFile::Waiting => None,
                ClipFile::TooLarge => {
                    lost = Some(ToileError::PictureTooLarge);
                    continue;
                }
            };
            let Some(stored) = file else {
                lost = Some(ToileError::PictureNotCopied);
                continue;
            };
            let id = ambre_bus::next_request();
            uploads.push((id, picture.hash.clone()));
            (picture.size, picture.mime) = (stored.size, stored.mime);
            requests.push(ToileRequest::UploadMedia {
                id,
                data: stored.file,
            });
        }
        if uploads.is_empty() {
            let mut outcome = self.insert_clipboard(&payload, offset, &[]);
            outcome.display.extend(lost.map(ToileEvent::Error));
            return outcome;
        }
        self.pending_pastes.push(PendingPaste {
            payload,
            offset,
            uploads,
            lost,
        });
        ToileOutcome {
            requests,
            ..ToileOutcome::display_only(Vec::new())
        }
    }

    /// The answer to the upload of a pasted picture, `None` for another
    /// request. The paste lands once each of its uploads answered. A picture
    /// that was not stored keeps the address it came with, and shows its
    /// thumbnail (`TOILE-338`).
    pub(super) fn paste_answered(
        &mut self,
        id: Seq<Request>,
        answer: Option<&RestEvent>,
    ) -> Option<ToileOutcome> {
        let (place, upload) =
            self.pending_pastes
                .iter()
                .enumerate()
                .find_map(|(place, paste)| {
                    let upload = paste.uploads.iter().position(|(sent, _)| *sent == id)?;
                    Some((place, upload))
                })?;
        let paste = self.pending_pastes.get_mut(place)?;
        let (_, copied) = paste.uploads.swap_remove(upload);
        if let Some(RestEvent::MediaUploaded { content_hash, .. }) = answer {
            let addresses = paste.payload.elements.iter_mut().filter_map(address_mut);
            for address in addresses {
                if address_in(address).as_ref() == Some(&copied) {
                    *address = ClipValue::Str(content_hash.as_str().to_owned());
                }
            }
            let mut pictures = paste.payload.pictures.iter_mut();
            if let Some(picture) = pictures.find(|picture| picture.hash == copied) {
                picture.hash = content_hash.clone();
            }
        } else {
            paste.lost = Some(ToileError::PictureNotStored);
        }
        if !paste.uploads.is_empty() {
            return Some(ToileOutcome::display_only(Vec::new()));
        }
        let PendingPaste {
            payload,
            offset,
            lost,
            ..
        } = self.pending_pastes.remove(place);
        // No command carries this write, so a running import lands here
        // (`TOILE-IO-028`).
        let mut display = self.finish_running_import();
        let mut outcome = self.insert_clipboard(&payload, offset, &[]);
        self.forget_touched();
        display.append(&mut outcome.display);
        display.extend(lost.map(ToileEvent::Error));
        outcome.display = display;
        Some(self.announce_write(outcome))
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "clip_pictures_tests.rs"]
mod tests;
