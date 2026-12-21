//! The stored file of a picture on screen, fetched from the relay and decoded
//! at the sharp edge (`features/ambre-spec-toile-media.md section 3`).
//!
//! The thumbnail answers a request at once, from the document. The stored
//! file answers later. The Sync worker fetches and opens it, and the
//! converter thread decodes it. The cache of the board keeps the pixels, so a
//! picture that comes back on screen costs no second download
//! (`TOILE-IO-212`).

use std::collections::VecDeque;

use ambre_core::crdt::CrdtName as _;

use ambre_bus::RestEvent;
use ambre_core::hash::HashMap;
use ambre_core::{ContentHash, Image, MediaBytes, Payload, Px, Seq, Size, Validated};

use super::{Root, ToileState};
use crate::logic::command::{Request, ToileOutcome, ToileRequest};
use crate::logic::interop::{
    Limits, MediaCache, MediaCacheCapacity, RequestOutcome, SHARP_EDGE, SHARP_SLOTS,
};
use crate::message::{MediaResolution, ToileEvent};
use crate::ui::render::DecodedImage;

/// The full-resolution pictures of one board: the cache of their pixels, and
/// the fetches and the decodes in flight.
pub(crate) struct SharpPictures {
    /// The decoded pixels, by address. A slot in flight is never evicted
    /// (`TOILE-IO-007`), and a failed slot is never asked again
    /// (`TOILE-IO-211`).
    cache: MediaCache<DecodedImage>,
    /// The downloads the Sync worker owes, by request id.
    fetching: HashMap<Seq<Request>, Validated<ContentHash>>,
    /// The decodes the converter thread owes, by ticket.
    decoding: HashMap<Seq<Request>, Validated<ContentHash>>,
    /// The addresses asked for while every slot was in flight, oldest first.
    /// Each is asked again as a slot frees, so the view never asks twice.
    waiting: VecDeque<Validated<ContentHash>>,
}

impl Default for SharpPictures {
    fn default() -> Self {
        Self {
            cache: MediaCache::new(MediaCacheCapacity::new(SHARP_SLOTS)),
            fetching: HashMap::default(),
            decoding: HashMap::default(),
            waiting: VecDeque::new(),
        }
    }
}

impl ToileState {
    /// Answer a request for pictures at full resolution (`TOILE-IO-208`).
    ///
    /// A picture the cache holds answers its pixels now (`TOILE-IO-212`). A
    /// new one orders a download and answers nothing yet, so the view keeps
    /// the thumbnail it paints (`TOILE-IO-035`). An address the document does
    /// not carry orders nothing (`TOILE-IO-103`).
    pub(super) fn request_full(&mut self, hashes: &[Validated<ContentHash>]) -> ToileOutcome {
        let mut out = ToileOutcome::display_only(Vec::new());
        let media = self.doc.get_map(Root::Media.as_str());
        for hash in hashes {
            if media.get(hash.as_str()).is_some() {
                self.ask_full(hash, &mut out);
            }
        }
        out
    }

    /// Ask the cache for one address, and order what its answer needs.
    fn ask_full(&mut self, hash: &Validated<ContentHash>, out: &mut ToileOutcome) {
        match self.sharp.cache.request(hash) {
            RequestOutcome::Fetch => {
                let id = ambre_bus::next_request();
                self.sharp.fetching.insert(id, hash.clone());
                out.requests.push(ToileRequest::DownloadMedia {
                    id,
                    content_hash: hash.clone(),
                });
            }
            RequestOutcome::CacheHit(_) => {
                // A slot in flight answers when its decode lands, and a failed
                // one never does: only a resolved slot answers here.
                if let Some(held) = self.sharp.cache.pixels(hash) {
                    out.display.push(full_answer(hash, held));
                }
            }
            RequestOutcome::Busy => {
                if !self.sharp.waiting.contains(hash) {
                    self.sharp.waiting.push_back(hash.clone());
                }
            }
        }
    }

    /// Whether `id` is a download this board ordered for the screen.
    pub(super) fn owes_full_fetch(&self, id: Seq<Request>) -> bool {
        self.sharp.fetching.contains_key(&id)
    }

    /// Whether `id` is a decode this board ordered for the screen.
    pub(super) fn owes_full_decode(&self, id: Seq<Request>) -> bool {
        self.sharp.decoding.contains_key(&id)
    }

    /// The answer of a download ordered for the screen: the file leaves for
    /// the converter thread (`TOILE-IO-208`, `ARCH-097`). A file this board
    /// does not decode, or any answer but the file, fails the slot
    /// (`TOILE-IO-211`).
    pub(super) fn full_fetched(&mut self, id: Seq<Request>, evt: RestEvent) -> ToileOutcome {
        let mut out = ToileOutcome::display_only(Vec::new());
        let Some(hash) = self.sharp.fetching.remove(&id) else {
            return out;
        };
        let request = match evt {
            RestEvent::MediaDownloaded { data, .. } => sharp_decode(data),
            _ => None,
        };
        match request {
            Some(request) => {
                let ticket = ambre_bus::next_request();
                self.sharp.decoding.insert(ticket, hash);
                out.requests.push(ToileRequest::DecodePicture {
                    id: ticket,
                    request,
                });
            }
            None => self.full_failed(&hash, &mut out),
        }
        out
    }

    /// A download ordered for the screen that the Sync worker could not serve:
    /// the picture keeps its thumbnail (`TOILE-IO-211`).
    pub(super) fn full_fetch_failed(&mut self, id: Seq<Request>) -> ToileOutcome {
        let mut out = ToileOutcome::display_only(Vec::new());
        if let Some(hash) = self.sharp.fetching.remove(&id) {
            self.full_failed(&hash, &mut out);
        }
        out
    }

    /// The answer of a decode ordered for the screen. The pixels go to the
    /// cache and to the view. A module that did not load, or a file it
    /// refused, fails the slot (`TOILE-IO-211`).
    pub(super) fn full_decoded(
        &mut self,
        id: Seq<Request>,
        decoded: Result<ambre_convert::images::Pixels, ambre_convert::JobFailure>,
    ) -> ToileOutcome {
        let mut out = ToileOutcome::display_only(Vec::new());
        let Some(hash) = self.sharp.decoding.remove(&id) else {
            return out;
        };
        match decoded {
            Ok(pixels) => {
                let held = DecodedImage {
                    pixels: pixels.rgba,
                    size: pixels.size,
                };
                out.display.push(full_answer(&hash, &held));
                self.sharp.cache.resolve(&hash, held);
                self.ask_waiting(&mut out);
            }
            Err(_) => self.full_failed(&hash, &mut out),
        }
        out
    }

    /// Fail one slot for good, then hand its place to an address that waits.
    fn full_failed(&mut self, hash: &Validated<ContentHash>, out: &mut ToileOutcome) {
        self.sharp.cache.fail(hash);
        self.ask_waiting(out);
    }

    /// Ask again for the addresses that found every slot in flight, while a
    /// slot is free.
    fn ask_waiting(&mut self, out: &mut ToileOutcome) {
        while !self.sharp.cache.is_busy() {
            let Some(hash) = self.sharp.waiting.pop_front() else {
                return;
            };
            self.ask_full(&hash, out);
        }
    }
}

/// The answer that carries a full picture to the view. The cache keeps its
/// own copy, so the next ask needs no download (`TOILE-IO-212`).
fn full_answer(hash: &Validated<ContentHash>, held: &DecodedImage) -> ToileEvent {
    ToileEvent::MediaDecoded {
        hash: hash.clone(),
        size: held.size,
        pixels: held.pixels.clone(),
        resolution: MediaResolution::Full,
    }
}

/// The decode the images module runs for a stored file shown on screen. The
/// header is held to the import bound first. The samples are scaled to at
/// most [`SHARP_EDGE`] a side, turned as the thumbnail was. `None` for a file
/// that is neither a JPEG nor a PNG, the two kinds a board stores. `None`
/// too for a header past the bound or broken.
fn sharp_decode(data: Payload<MediaBytes>) -> Option<ambre_convert::Conversion> {
    use ambre_convert::jpeg::{JpegDecode, JpegTurn};
    use ambre_convert::raster::PngDecode;
    let bound = Limits::default().max_image;
    let within = |size: Size<Px<Image>>| {
        (size.width <= bound.width && size.height <= bound.height).then(|| sharp_size(size))
    };
    if let Some(stored) = ambre_convert::jpeg::stored_size(&data) {
        return Some(ambre_convert::Conversion::DecodeJpeg(JpegDecode {
            size: within(stored)?,
            data: data.into_role(),
            bound,
            turn: JpegTurn::Stored,
        }));
    }
    let stored = ambre_convert::raster::png_size(&data)?;
    Some(ambre_convert::Conversion::DecodePng(PngDecode {
        size: within(stored)?,
        data: data.into_role(),
        bound,
        turn: JpegTurn::Stored,
    }))
}

/// The size `size` takes within [`SHARP_EDGE`], its ratio kept. A picture
/// already within the edge keeps its size: a decode never inflates.
pub(crate) fn sharp_size(size: Size<Px<Image>>) -> Size<Px<Image>> {
    let (width, height) = (size.width.get(), size.height.get());
    let edge = SHARP_EDGE.get();
    if width.max(height) <= edge {
        return size;
    }
    let scale = f64::from(edge) / f64::from(width.max(height));
    // A side scaled under the sharp edge fits a `u32`.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a side scaled under the sharp edge"
    )]
    let fit = |side: u32| Px::new(((f64::from(side) * scale).round() as u32).clamp(1, edge));
    Size::new(fit(width), fit(height))
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "sharp_tests.rs"]
mod tests;
