//! The pictures that come from files, by a drop or by the picker: stored one
//! by one, written together (`features/ambre-spec-prose-images.md section 3`).

use ambre_bus::RestEvent;
use ambre_bus::rest::Request;
use ambre_client_core::FileBytes;
use ambre_core::{AltText, ContentHash, Payload, Seq, Validated};
use loro::TreeID;

use super::ProseState;
use super::pictures::ReadPicture;
use crate::logic::document;
use crate::logic::document::picture;
use crate::logic::outcome::{ProseOutcome, tree_id};
use crate::message::{
    DisplaySize, DropPlace, MediaRequest, ProseCommand, ProseError, ProseEvent, ProseRefusal,
    RefusedAction,
};

/// One picture of a drop, in the order of its files.
struct DroppedPicture {
    /// The upload that stores it, `None` once it answered.
    request: Option<Seq<Request>>,
    /// `None` until the upload answers, and for good when it failed.
    address: Option<Validated<ContentHash>>,
    alt: Validated<AltText>,
    size: DisplaySize,
    /// The decode that runs once the block is written.
    shown: ambre_convert::Conversion,
}

/// A drop whose pictures are being stored. Nothing is written until every
/// upload answered, so they land in the order of the files, in one step.
pub(super) struct PendingDrop {
    place: Option<DropPlace>,
    pictures: Vec<DroppedPicture>,
}

/// The answer that names a picture left out of a drop.
fn left_out(refusal: ProseRefusal) -> ProseEvent {
    ProseEvent::Error(ProseError::new(
        RefusedAction::Command(ProseCommand::INSERT_IMAGE_NAME),
        refusal,
    ))
}

impl ProseState {
    /// The pictures of a drop, from their files.
    pub(super) fn insert_pictures(
        &mut self,
        place: Option<DropPlace>,
        files: Vec<Payload<FileBytes>>,
    ) -> ProseOutcome {
        let files: Vec<_> = files
            .into_iter()
            .map(|f| (f, Validated::default()))
            .collect();
        self.store_pictures(place, &files)
    }

    /// Store the picture of each file, and leave out one this build cannot
    /// read (`PROSE-FEAT-494`). The author hears of it once.
    pub(super) fn store_pictures(
        &mut self,
        place: Option<DropPlace>,
        files: &[(Payload<FileBytes>, Validated<AltText>)],
    ) -> ProseOutcome {
        // The caret may move before the uploads answer.
        let place = place.or_else(|| {
            let root = self.caret_root(&document::blocks(&self.doc))?;
            Some(DropPlace::After(crate::logic::outcome::block_id(root)))
        });
        let mut pictures = Vec::with_capacity(files.len());
        let mut unreadable = None;
        for (file, alt) in files {
            match Self::read_picture(file) {
                Ok(ReadPicture {
                    stored,
                    shown,
                    size,
                }) => {
                    let id = ambre_bus::next_request();
                    self.media_outbox
                        .push(MediaRequest::Upload { id, data: stored });
                    pictures.push(DroppedPicture {
                        request: Some(id),
                        address: None,
                        alt: alt.clone(),
                        size,
                        shown,
                    });
                }
                Err(_) => unreadable = Some(left_out(ProseRefusal::PictureUnreadable)),
            }
        }
        if !pictures.is_empty() {
            self.dropping.push(PendingDrop { place, pictures });
        }
        ProseOutcome::display_only(unreadable.into_iter().collect())
    }

    /// The answer to the upload of a dropped picture, `None` for another
    /// request. The drop lands once each of its uploads answered.
    pub(super) fn drop_answered(
        &mut self,
        id: Seq<Request>,
        answer: Option<&RestEvent>,
    ) -> Option<ProseOutcome> {
        let at = self.dropping.iter().position(|drop| {
            let mut pictures = drop.pictures.iter();
            pictures.any(|picture| picture.request == Some(id))
        })?;
        let pictures = &mut self.dropping.get_mut(at)?.pictures;
        for picture in pictures.iter_mut().filter(|p| p.request == Some(id)) {
            picture.request = None;
            if let Some(RestEvent::MediaUploaded { content_hash, .. }) = answer {
                picture.address = Some(content_hash.clone());
            }
        }
        if pictures.iter().any(|picture| picture.request.is_some()) {
            return Some(ProseOutcome::nothing());
        }
        let drop = self.dropping.remove(at);
        // No command carries this write, so a running conversion lands here
        // (`PROSE-IO-100`).
        let landed = self.land_conversion();
        let outcome = self.land_drop(drop).named(ProseCommand::INSERT_IMAGE_NAME);
        let mut outcome = self.carry_landed(landed, outcome);
        self.report_history(&mut outcome);
        Some(outcome)
    }

    /// Write the pictures that were stored, one after the other. The author
    /// hears once of those that were not (`PROSE-FEAT-318`).
    fn land_drop(&mut self, drop: PendingDrop) -> ProseOutcome {
        let mut told = Vec::new();
        let mut previous: Option<TreeID> = None;
        for DroppedPicture {
            address,
            alt,
            size,
            shown,
            ..
        } in drop.pictures
        {
            let Some(address) = address else {
                if told.is_empty() {
                    told.push(left_out(ProseRefusal::PictureNotStored));
                }
                continue;
            };
            let written = match previous {
                Some(previous) => {
                    self.write_dropped(PlaceOf::After(previous), (&address, &alt), size)
                }
                None => self.write_dropped(self.beside_of(drop.place), (&address, &alt), size),
            };
            match written {
                Ok(block) => {
                    previous = Some(block);
                    self.ask_decode(&address, shown);
                    told.push(self.picture_state(&address));
                }
                Err(refused) => told.extend(refused.display),
            }
        }
        if previous.is_none() {
            return ProseOutcome::display_only(told);
        }
        self.commit_with(told)
    }

    /// The root block a drop lands beside. A block a peer deleted since
    /// leaves the place to the block of the caret.
    fn beside_of(&self, place: Option<DropPlace>) -> PlaceOf {
        let tree = document::blocks(&self.doc);
        let live =
            place.filter(|place| document::node_of(&tree, &tree_id(place.block())).is_some());
        match live {
            Some(DropPlace::Before(block)) => PlaceOf::Before(self.root_of(tree_id(block))),
            Some(DropPlace::After(block)) => PlaceOf::After(self.root_of(tree_id(block))),
            None => self.caret_root(&tree).map_or(PlaceOf::Last, PlaceOf::After),
        }
    }

    /// Write one picture at `place`, without the commit.
    fn write_dropped(
        &mut self,
        place: PlaceOf,
        (address, alt): (&Validated<ContentHash>, &Validated<AltText>),
        size: DisplaySize,
    ) -> Result<TreeID, ProseOutcome> {
        let size = picture::clamp_display(size)
            .map_err(|_| ProseOutcome::refused(ProseRefusal::PictureWithoutArea))?;
        let after = match place {
            PlaceOf::Before(block) | PlaceOf::After(block) => Some(block),
            PlaceOf::Last => None,
        };
        let id = self.write_image(None, after, address, alt, size)?;
        if let PlaceOf::Before(block) = place {
            document::blocks(&self.doc)
                .mov_before(id, block)
                .map_err(Self::err_write)?;
        }
        Ok(id)
    }
}

/// A [`DropPlace`] as the tree holds it, beside a root block.
#[derive(Clone, Copy)]
enum PlaceOf {
    Before(TreeID),
    After(TreeID),
    /// Under a document with no root block to stand beside.
    Last,
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "dropped_tests.rs"]
mod tests;
