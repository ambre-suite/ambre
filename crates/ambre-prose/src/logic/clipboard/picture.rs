//! A picture on the clipboard: the bytes a copy writes, and the paste that
//! puts the picture back (`features/ambre-spec-prose-clipboard.md`).
//!
//! The address of a picture is keyed by its document, so another one cannot
//! read what it names. A copy therefore carries the bytes of the picture too,
//! once they are fetched, and another document stores them as its own.

use super::blocks::clip_text;
use super::html_write;
use super::payload::own;
use crate::logic::ProseState;
use crate::logic::document::{self, picture};
use crate::logic::outcome::{ProseOutcome, block_id, tree_id};
use crate::message::{
    BlockId, DisplaySize, DocChar, ImageAlign, MediaRequest, ProseCommand, ProseEvent, ProseRefusal,
};
use ambre_bus::rest::{Request, RestEvent};
use ambre_core::id::{Document, Id};
use ambre_core::index::Pos;
use ambre_core::{AltText, Caption, ContentHash, MediaBytes, Payload, Seq, Validated};
use loro::cursor::Cursor;
use loro::{TreeID, TreeParentId};
use serde::{Deserialize, Serialize};

/// What opens the bytes of a copied picture. A build that reads no picture
/// finds no payload of its own there, and pastes the text.
const MAGIC: ambre_core::FixedBytes<ambre_core::FormatMagic> =
    ambre_core::FixedBytes::from_array(*b"APP1");

/// What the copy of a picture carries in this application's own bytes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct PicturePayload {
    magic: ambre_core::FixedBytes<ambre_core::FormatMagic>,
    /// The document whose key made the address.
    document: Option<Id<Document>>,
    address: Validated<ContentHash>,
    alt: Validated<AltText>,
    caption: Validated<Caption>,
    size: DisplaySize,
    align: ImageAlign,
    /// The stored file, empty until it is fetched.
    file: Payload<MediaBytes>,
}

/// A copy answered with no file yet. It lives outside the document, which may
/// close before the file comes (`PROSE-UI-522`).
pub struct PictureCopy {
    ticket: ambre_bus::CopyTicket,
    payload: PicturePayload,
}

impl PictureCopy {
    /// The address of the file this copy waits for.
    #[must_use]
    pub fn address(&self) -> &Validated<ContentHash> {
        &self.payload.address
    }

    /// The answer of the copy, its file with it.
    #[must_use]
    pub fn landed(mut self, file: Payload<MediaBytes>) -> ProseEvent {
        self.payload.file = file;
        self.payload.answer(self.ticket)
    }
}

impl PicturePayload {
    /// What the clipboard takes. The text and the HTML hold the caption, or
    /// the alternative text without one.
    fn answer(&self, ticket: ambre_bus::CopyTicket) -> ProseEvent {
        let text = if self.caption.as_str().is_empty() {
            self.alt.as_str()
        } else {
            self.caption.as_str()
        };
        let bytes = postcard::to_allocvec(self).unwrap_or_else(|e| {
            tracing::warn!("Prose: a picture could not be encoded: {e}");
            Vec::new()
        });
        ProseEvent::Clipboard {
            ticket,
            text: text.to_owned(),
            html: html_write::write(&[clip_text(text)]),
            payload: Payload::<ambre_core::ClipboardBytes>::new(bytes),
        }
    }
}

/// A place in a text that follows the edits around it.
type Held = (TreeID, Cursor);

/// A picture of another document, waiting for its address in this one.
pub(in crate::logic) struct PendingPaste {
    at: Held,
    /// The other end of the text the picture replaces.
    over: Option<Held>,
    payload: PicturePayload,
    shown: ambre_convert::Conversion,
}

/// The picture `bytes` hold, when a copy of a picture wrote them.
pub(super) fn own_picture(
    bytes: Option<&ambre_core::Payload<ambre_core::ClipboardBytes>>,
) -> Option<PicturePayload> {
    own::<PicturePayload>(bytes).filter(|payload| payload.magic == MAGIC)
}

impl ProseState {
    /// The payload of the picture `block`. It writes nothing. The answer
    /// leaves at once, and once more when the file is fetched.
    ///
    /// A picture a peer removed meanwhile answers an empty payload beside the
    /// refusal, since the host refuses each paste until a copy is answered.
    pub(in crate::logic) fn copy_picture(
        &mut self,
        ticket: ambre_bus::CopyTicket,
        block: BlockId,
    ) -> ProseOutcome {
        let copied = self
            .image_record(&tree_id(block))
            .and_then(|record| Some((record.address.clone()?, record)));
        let Some((address, record)) = copied else {
            let mut refused = Self::err_no_block(&tree_id(block));
            refused.display.push(ProseEvent::Clipboard {
                ticket,
                text: String::new(),
                html: String::new(),
                payload: Payload::default(),
            });
            return refused;
        };
        let payload = PicturePayload {
            magic: MAGIC,
            document: self.document,
            address,
            alt: record.alt,
            caption: record.caption,
            size: record.size,
            align: record.align,
            file: Payload::default(),
        };
        let answer = payload.answer(ticket);
        self.copied = Some(PictureCopy { ticket, payload });
        ProseOutcome::display_only(vec![answer])
    }

    /// The copy that waits for its file, once, for the Logic dispatcher.
    pub fn take_copied_picture(&mut self) -> Option<PictureCopy> {
        self.copied.take()
    }

    /// Paste a copied picture at `at`, over the text up to `over`. In its own
    /// document it lands at once. In another one it is stored first, and
    /// nothing is written until then (`PROSE-UI-521`).
    pub(super) fn paste_picture(
        &mut self,
        at: (TreeID, Pos<DocChar>),
        over: Option<(TreeID, Pos<DocChar>)>,
        payload: PicturePayload,
    ) -> ProseOutcome {
        if payload.document == self.document {
            return self.land_picture(at, over, &payload);
        }
        if payload.file.is_empty() {
            return ProseOutcome::refused(ProseRefusal::PictureOfAnotherDocument);
        }
        let tree = document::blocks(&self.doc);
        if document::is_aside(&tree, &at.0) {
            return Self::err_nesting();
        }
        if picture::clamp_display(payload.size).is_err() {
            return ProseOutcome::refused(ProseRefusal::PictureWithoutArea);
        }
        let Some(held) = self.cursor_at(&at.0, at.1) else {
            return Self::err_no_block(&at.0);
        };
        let over = match over {
            None => None,
            Some((id, pos)) => match self.cursor_at(&id, pos) {
                Some(cursor) => Some((id, cursor)),
                None => return Self::err_no_block(&id),
            },
        };
        // A page may write these bytes: they are held to what a file the
        // author chose is held to (`PROSE-FEAT-314`, `PROSE-FEAT-326`).
        let Ok(file) = picture::stripped(&payload.file) else {
            return ProseOutcome::refused(ProseRefusal::PictureUnreadable);
        };
        let Ok(shown) = picture::decode(file.clone()) else {
            return ProseOutcome::refused(ProseRefusal::PictureUnreadable);
        };
        let id = ambre_bus::next_request();
        self.pasting.insert(
            id,
            PendingPaste {
                at: (at.0, held),
                over,
                payload,
                shown,
            },
        );
        self.media_outbox
            .push(MediaRequest::Upload { id, data: file });
        ProseOutcome::nothing()
    }

    /// The answer to the upload of a pasted picture, `None` for another
    /// request. A failed one writes nothing, and the author is told.
    pub(in crate::logic) fn paste_answered(
        &mut self,
        id: Seq<Request>,
        answer: Option<&RestEvent>,
    ) -> Option<ProseOutcome> {
        let PendingPaste {
            at,
            over,
            mut payload,
            shown,
        } = self.pasting.remove(&id)?;
        let mut outcome = match answer {
            Some(RestEvent::MediaUploaded { content_hash, .. }) => {
                payload.address = content_hash.clone();
                let place = |(id, cursor): Held| Some((id, self.place_of(block_id(id), &cursor)?));
                match (place(at), over.map(place)) {
                    (Some(at), None) => self.land_picture(at, None, &payload),
                    (Some(at), Some(Some(over))) => self.land_picture(at, Some(over), &payload),
                    _ => ProseOutcome::refused(ProseRefusal::PasteTargetGone),
                }
            }
            _ => ProseOutcome::refused(ProseRefusal::PictureNotStored),
        };
        if outcome.update.is_some() {
            self.ask_decode(&payload.address, shown);
            outcome.display.push(self.picture_state(&payload.address));
            self.report_history(&mut outcome);
        }
        Some(outcome.named(ProseCommand::PASTE_NAME))
    }

    /// Write the picture, after the text up to `over` went, as one undo item.
    fn land_picture(
        &mut self,
        at: (TreeID, Pos<DocChar>),
        over: Option<(TreeID, Pos<DocChar>)>,
        payload: &PicturePayload,
    ) -> ProseOutcome {
        match over {
            Some(over) => self.replace(at, over, |state, at| state.write_picture(at, payload)),
            None => self.write_picture(at, payload),
        }
    }

    /// Write a picture whose address this document can read. A picture is a
    /// child of the root, so it lands after the root block that holds `at`. At
    /// the start of a text of the root it lands before it, where a cut from
    /// there took it. The bytes may come from a crafted page, so each value is
    /// checked again.
    fn write_picture(
        &mut self,
        at: (TreeID, Pos<DocChar>),
        payload: &PicturePayload,
    ) -> ProseOutcome {
        let Some(body) = self.body_of(&at.0) else {
            return Self::err_no_block(&at.0);
        };
        let tree = document::blocks(&self.doc);
        let Ok(size) = picture::clamp_display(payload.size) else {
            return ProseOutcome::refused(ProseRefusal::PictureWithoutArea);
        };
        let mut root = at.0;
        while let Some(TreeParentId::Node(parent)) = tree.parent(root) {
            root = parent;
        }
        let before = root == at.0 && at.1 == Pos::<DocChar>::ZERO && body.len_unicode() > 0;
        let written = self.write_imported_image(
            None,
            Some(root),
            &payload.address,
            (&payload.alt, &payload.caption),
            size,
            payload.align,
        );
        match written {
            Ok(id) if before => match tree.mov_before(id, root) {
                Ok(()) => self.commit_with(Vec::new()),
                Err(e) => Self::err_write(e),
            },
            Ok(_) => self.commit_with(Vec::new()),
            Err(refused) => refused,
        }
    }
}

/// The unit tests of the `picture` module.
#[cfg(test)]
#[path = "picture_tests.rs"]
mod tests;
