//! A picture on the clipboard: the bytes a copy writes, and the paste that
//! puts the picture back (`features/ambre-spec-prose-clipboard.md`).
//!
//! The bytes hold the address of the picture, not its pixels. That address is
//! keyed by the document, so they name the document too, and another one
//! refuses them.

use super::blocks::clip_text;
use super::html_write;
use super::payload::own;
use crate::logic::ProseState;
use crate::logic::document::{self, picture};
use crate::logic::outcome::{ProseOutcome, tree_id};
use crate::message::{BlockId, DisplaySize, DocChar, ImageAlign, ProseEvent, ProseRefusal};
use ambre_core::id::{Document, Id};
use ambre_core::index::Pos;
use ambre_core::{AltText, Caption, ContentHash, Validated};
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
}

/// The picture `bytes` hold, when a copy of a picture wrote them.
pub(super) fn own_picture(
    bytes: Option<&ambre_core::Payload<ambre_core::ClipboardBytes>>,
) -> Option<PicturePayload> {
    own::<PicturePayload>(bytes).filter(|payload| payload.magic == MAGIC)
}

impl ProseState {
    /// The payload of the picture `block`. It writes nothing. The text and the
    /// HTML hold its caption, or its alternative text without one.
    ///
    /// A picture a peer removed meanwhile answers an empty payload beside the
    /// refusal, since the host refuses each paste until a copy is answered.
    pub(in crate::logic) fn copy_picture(
        &self,
        ticket: ambre_bus::CopyTicket,
        block: BlockId,
    ) -> ProseOutcome {
        let copied = self
            .image_record(&tree_id(block))
            .and_then(|record| Some((record.address.clone()?, record)));
        let mut outcome = match copied {
            Some(_) => ProseOutcome::nothing(),
            None => Self::err_no_block(&tree_id(block)),
        };
        let (mut text, mut bytes) = (String::new(), Vec::new());
        if let Some((address, record)) = copied {
            text = if record.caption.as_str().is_empty() {
                record.alt.as_str().to_owned()
            } else {
                record.caption.as_str().to_owned()
            };
            let payload = PicturePayload {
                magic: MAGIC,
                document: self.document,
                address,
                alt: record.alt,
                caption: record.caption,
                size: record.size,
                align: record.align,
            };
            match postcard::to_allocvec(&payload) {
                Ok(encoded) => bytes = encoded,
                Err(e) => tracing::warn!("Prose: a picture could not be encoded: {e}"),
            }
        }
        let html = html_write::write(&[clip_text(&text)]);
        outcome.display.push(ProseEvent::Clipboard {
            ticket,
            text,
            html,
            payload: ambre_core::Payload::<ambre_core::ClipboardBytes>::new(bytes),
        });
        outcome
    }

    /// Put a copied picture back, as one undo item. A picture is a child of
    /// the root, so it lands after the root block that holds `at`. At the
    /// start of a text of the root it lands before it, where a cut from there
    /// took it. The bytes may come from a crafted page, so each value is
    /// checked again.
    pub(super) fn paste_picture(
        &mut self,
        at: (TreeID, Pos<DocChar>),
        payload: PicturePayload,
    ) -> ProseOutcome {
        let Some(body) = self.body_of(&at.0) else {
            return Self::err_no_block(&at.0);
        };
        if payload.document != self.document {
            return ProseOutcome::refused(ProseRefusal::PictureOfAnotherDocument);
        }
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
