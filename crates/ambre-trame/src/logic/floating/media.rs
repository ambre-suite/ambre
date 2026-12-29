//! The pictures over the cells: their files, through the media flow, and
//! their decoded samples, for the ones the view shows.
//!
//! A picture stores the address of its file. The bytes travel through the
//! Sync worker. This module mints a request, the Logic dispatcher lowers it,
//! and the answer comes back by its id. Nothing here makes a network call or
//! names a key.

use std::sync::Arc;

use ambre_bus::RestEvent;
use ambre_bus::{MediaRequest, Request};
use ambre_client_core::FileBytes;
use ambre_convert::picture::{self, MediaFailure, PictureCache, PictureShown, Want};
use ambre_convert::{Conversion, ConvertError, Converted, PastedPicture};
use ambre_core::id::{Id, Sheet};
use ambre_core::{ContentHash, Doc, Image, MediaBytes, Payload, Point, Px, Seq, Size, Validated};

use super::record::{Body, Corner, FloatingRecord, PictureRecord};
use crate::TrameEvent;
use crate::logic::document::SheetIndex;
use crate::logic::formula::identity::AxisEdit;
use crate::logic::hash::HashMap;
use crate::logic::interop::FileJob;
use crate::logic::{TrameOutcome, TrameState};
use crate::message::{
    CornerTie, FLOATING_SIDES, FloatingPlace, PictureSpot, StackEnd, TrameRefusal,
};

/// The longest side a new picture takes on the sheet. A photograph then
/// leaves its sheet in view, and the user draws it larger by a corner.
const NEW_PICTURE_SIDE: Px<Doc> = Px::<Doc>::new(480.0);

/// How far each picture of one gesture stands from the one before it.
const STEP: Px<Doc> = Px::<Doc>::new(24.0);

/// One picture of a gesture, until every one of them is stored.
pub(super) struct Stored {
    /// The upload that stores it, `None` once it answered.
    pub(super) request: Option<Seq<Request>>,
    /// `None` until the upload answers, and for good when it failed.
    address: Option<Validated<ContentHash>>,
    size: Size<Px<Doc>>,
}

/// Where the first picture of a gesture stands. The corner names the lines of
/// its cell. So it holds while the files travel, whatever the user edits and
/// whatever sheet they open.
#[derive(Clone)]
pub(in crate::logic) struct NewPlace {
    sheet: Id<Sheet>,
    corner: Corner,
}

/// The pictures of one gesture. Nothing is written until every upload
/// answered, so they land together, in one step of the history.
pub(super) struct Storing {
    place: NewPlace,
    pub(super) pictures: Vec<Stored>,
}

/// The media flow of one workbook.
#[derive(Default)]
pub(in crate::logic) struct PictureFlow {
    cache: PictureCache,
    /// The address each download brings the file of.
    fetching: HashMap<Seq<Request>, Validated<ContentHash>>,
    /// The address each decode answers for.
    decoding: HashMap<Seq<Request>, Validated<ContentHash>>,
    pub(super) storing: Vec<Storing>,
    /// The exports that wait for their files.
    pub(super) exports: Vec<super::transfer::Fetching>,
    /// The imports that wait for their addresses.
    pub(super) imports: Vec<super::transfer::Importing>,
    pub(super) requests: Vec<MediaRequest>,
    decodes: Vec<(Seq<Request>, Conversion)>,
}

/// The size a picture of `native` pixels takes on the sheet: its own, or the
/// largest one of its shape that [`NEW_PICTURE_SIDE`] holds.
fn new_size(native: Size<Px<Image>>) -> Size<Px<Doc>> {
    let (width, height) = (
        f64::from(native.width.get()),
        f64::from(native.height.get()),
    );
    let most = f64::from(NEW_PICTURE_SIDE.get());
    let scale = (most / width.max(height).max(1.0)).min(1.0);
    let least = f64::from(*FLOATING_SIDES.start());
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a side under the bound of a new picture"
    )]
    let side = |side: f64| Px::<Doc>::new((side * scale).round().max(least) as f32);
    Size::new(side(width), side(height))
}

fn refused(refusal: TrameRefusal) -> TrameEvent {
    TrameEvent::Error { refusal }
}

impl TrameState {
    /// The media requests this workbook owes the Sync worker, drained. The
    /// Logic dispatcher lowers each one with the id of the document.
    pub fn take_media_requests(&mut self) -> Vec<MediaRequest> {
        std::mem::take(&mut self.pictures.requests)
    }

    /// The decodes this workbook owes the converter thread, drained.
    pub fn take_decode_requests(&mut self) -> Vec<(Seq<Request>, Conversion)> {
        std::mem::take(&mut self.pictures.decodes)
    }

    /// The place `at` of the active sheet, held by the lines of its cell.
    pub(super) fn new_place(&self, at: PictureSpot) -> NewPlace {
        let place = FloatingPlace {
            cell: at.cell,
            inset: at.inset,
            size: Size::new(NEW_PICTURE_SIDE, NEW_PICTURE_SIDE),
        };
        NewPlace {
            sheet: self.active_sheet.clone(),
            corner: self.corner_of(&place),
        }
    }

    /// Carry the places of the pictures still on their way across `edit` of the
    /// active sheet, as the corners the document holds are carried.
    pub(in crate::logic) fn reanchor_new_pictures(&mut self, edit: AxisEdit, new: &SheetIndex) {
        let mut storing = std::mem::take(&mut self.pictures.storing);
        for NewPlace { sheet, corner } in storing.iter_mut().map(|one| &mut one.place) {
            if *sheet == self.active_sheet
                && let Some(after) = self.carried_corner(corner, edit, new)
            {
                *corner = after;
            }
        }
        self.pictures.storing = storing;
    }

    /// Check each file, strip its metadata and store it. The pictures stand
    /// at `place` once every address came back. A file this build does not read
    /// is left out, and the user hears of it once.
    pub(in crate::logic) fn store_pictures(
        &mut self,
        place: &NewPlace,
        files: Vec<Payload<FileBytes>>,
    ) -> TrameOutcome {
        let mut pictures = Vec::with_capacity(files.len());
        let mut unread = None;
        for file in files {
            let file: Payload<MediaBytes> = file.into_role();
            let read = picture::native_size(&file)
                .and_then(|native| Ok((new_size(native), picture::stripped(&file)?)));
            let Ok((size, data)) = read else {
                unread = Some(refused(TrameRefusal::PictureUnreadable));
                continue;
            };
            let id = ambre_bus::next_request();
            self.pictures
                .requests
                .push(MediaRequest::Upload { id, data });
            pictures.push(Stored {
                request: Some(id),
                address: None,
                size,
            });
        }
        if !pictures.is_empty() {
            self.pictures.storing.push(Storing {
                place: place.clone(),
                pictures,
            });
        }
        TrameOutcome::display_only(unread.into_iter().collect())
    }

    /// Owe the converter thread the read of a pasted page that holds a
    /// picture and no text. The host hands a lone picture of the clipboard as
    /// such a page (`UI-THREAD-090`).
    pub(in crate::logic) fn ask_pasted_picture(
        &mut self,
        place: NewPlace,
        html: String,
    ) -> TrameOutcome {
        self.file_jobs.ask(
            ambre_bus::next_request(),
            Conversion::ReadHtml { html },
            FileJob::ReadPicture { place },
        );
        TrameOutcome::display_only(Vec::new())
    }

    /// Store the picture of a pasted page. A page that holds none says so.
    pub(in crate::logic) fn land_pasted_picture(
        &mut self,
        answer: Result<Converted, ConvertError>,
        place: NewPlace,
    ) -> TrameOutcome {
        let items = match answer {
            Ok(Converted::Pasted(items)) => items,
            _ => {
                return TrameOutcome::display_only(vec![refused(TrameRefusal::NoPictureCopied)]);
            }
        };
        let refusal = match ambre_convert::first_picture(&items) {
            Some(PastedPicture::Whole(file)) => {
                return self.store_pictures(&place, vec![file.into_role()]);
            }
            Some(PastedPicture::TooLarge) => TrameRefusal::PictureTooLarge,
            None => TrameRefusal::NoPictureCopied,
        };
        TrameOutcome::display_only(vec![refused(refusal)])
    }

    /// Ask for each picture that came into view. One that failed for want of
    /// an answer is asked again: the network may be back.
    pub(in crate::logic) fn want_pictures(
        &mut self,
        addresses: &[Validated<ContentHash>],
    ) -> TrameOutcome {
        let mut told = Vec::new();
        for address in addresses {
            let flow = &mut self.pictures;
            if flow.cache.shown(address) == PictureShown::Failed(MediaFailure::Unavailable) {
                flow.cache.forget(address);
            }
            if flow.cache.want(address) == Want::Fetch {
                let id = ambre_bus::next_request();
                flow.fetching.insert(id, address.clone());
                flow.requests.push(MediaRequest::Download {
                    id,
                    content_hash: address.clone(),
                });
            } else if flow.cache.shown(address) != PictureShown::Waiting {
                told.push(self.picture_shown(address));
            }
        }
        TrameOutcome::display_only(told)
    }

    /// What the view shows for `address` now.
    fn picture_shown(&self, address: &Validated<ContentHash>) -> TrameEvent {
        TrameEvent::MediaShown {
            address: address.clone(),
            shown: self.pictures.cache.shown(address),
        }
    }

    /// The answer of a media request, or `None` for one this workbook did not
    /// make. `None` as the answer is a request that failed.
    pub fn handle_media_answer(
        &mut self,
        id: Seq<Request>,
        answer: Option<RestEvent>,
    ) -> Option<TrameOutcome> {
        let store = self.pictures.storing.iter().position(|storing| {
            let mut pictures = storing.pictures.iter();
            pictures.any(|picture| picture.request == Some(id))
        });
        if let Some(at) = store {
            let address = match answer {
                Some(RestEvent::MediaUploaded { content_hash, .. }) => Some(content_hash),
                _ => None,
            };
            return Some(self.stored(at, id, address));
        }
        let file = match &answer {
            Some(RestEvent::MediaDownloaded { data, .. }) => Some(data),
            _ => None,
        };
        if let Some(outcome) = self.file_fetched(id, file) {
            return Some(outcome);
        }
        if let Some(outcome) = self.file_uploaded(id, answer.as_ref()) {
            return Some(outcome);
        }
        let address = self.pictures.fetching.remove(&id)?;
        let decode = match answer {
            Some(RestEvent::MediaDownloaded { data, .. }) => picture::decode(data),
            _ => Err(MediaFailure::Unavailable),
        };
        Some(match decode {
            Ok(request) => {
                let id = ambre_bus::next_request();
                self.pictures.decoding.insert(id, address);
                self.pictures.decodes.push((id, request));
                TrameOutcome::display_only(Vec::new())
            }
            Err(failure) => self.picture_failed(&address, failure),
        })
    }

    /// The answer of a decode, or `None` for a ticket of another job.
    pub fn handle_decoded(
        &mut self,
        id: Seq<Request>,
        decoded: Result<Converted, MediaFailure>,
    ) -> Option<TrameOutcome> {
        let address = self.pictures.decoding.remove(&id)?;
        let decoded = decoded
            .and_then(|answer| picture::from_converted(answer).ok_or(MediaFailure::Undecodable));
        Some(match decoded {
            Ok(decoded) => {
                let gone = self.pictures.cache.insert(&address, Arc::new(decoded));
                let told = std::iter::once(&address).chain(&gone);
                TrameOutcome::display_only(told.map(|one| self.picture_shown(one)).collect())
            }
            Err(failure) => self.picture_failed(&address, failure),
        })
    }

    fn picture_failed(
        &mut self,
        address: &Validated<ContentHash>,
        failure: MediaFailure,
    ) -> TrameOutcome {
        self.pictures.cache.fail(address, failure);
        TrameOutcome::display_only(vec![self.picture_shown(address)])
    }

    /// The upload `id` of the gesture at `at` answered `address`. The gesture
    /// lands once each of its uploads did.
    fn stored(
        &mut self,
        at: usize,
        id: Seq<Request>,
        address: Option<Validated<ContentHash>>,
    ) -> TrameOutcome {
        let nothing = || TrameOutcome::display_only(Vec::new());
        let Some(storing) = self.pictures.storing.get_mut(at) else {
            return nothing();
        };
        for picture in &mut storing.pictures {
            if picture.request == Some(id) {
                picture.request = None;
                picture.address.clone_from(&address);
            }
        }
        if storing.pictures.iter().any(|one| one.request.is_some()) {
            return nothing();
        }
        let storing = self.pictures.storing.remove(at);
        self.land_pictures(storing)
    }

    /// Write the pictures that were stored, on the sheet of the gesture and
    /// in one step of the history. No command carries this write, so an
    /// import that still runs lands first.
    fn land_pictures(&mut self, storing: Storing) -> TrameOutcome {
        self.engine.changed.clear();
        let settled = self.settle_xlsx();
        self.seal_history();
        let mut told = Vec::new();
        let mut landed = Vec::new();
        for picture in storing.pictures {
            match picture.address {
                Some(address) => landed.push((address, picture.size)),
                None if told.is_empty() => told.push(refused(TrameRefusal::PictureNotStored)),
                None => {}
            }
        }
        let NewPlace { sheet, corner } = storing.place;
        let first = corner.inset;
        for (nth, (address, size)) in landed.into_iter().enumerate() {
            let by = Px::<Doc>::new(STEP.get() * nth as f32);
            let stepped = |point: Point<Px<Doc>>| Point::new(point.x + by, point.y + by);
            let record = FloatingRecord {
                corner: Some(Corner {
                    cell: corner.cell.clone(),
                    inset: stepped(first),
                    at: stepped(corner.at),
                }),
                size: Some(size),
                tie: CornerTie::Moves,
                stack: self.stack_end_of(&sheet, StackEnd::Front),
                description: String::new(),
                body: Body::Picture(PictureRecord {
                    address: Some(address),
                }),
            };
            if let Err(refusal) = self.put_new_floating(&sheet, &record) {
                told.push(refused(refusal));
                break;
            }
        }
        self.doc.commit();
        let update = self.flush_delta();
        self.tell_floating(&mut told);
        self.carry_settled(
            settled,
            TrameOutcome {
                display: told,
                update,
                ephemeral: None,
            },
        )
    }
}

/// The unit tests of the pictures over the cells.
#[cfg(test)]
#[path = "media_tests.rs"]
pub(crate) mod tests;
