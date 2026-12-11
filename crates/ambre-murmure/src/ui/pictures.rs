//! The decoded images a view previews, and the clock that plays them (the
//! Murmure attachments spec).
//!
//! The Logic thread decodes each image off the render thread
//! (`MURMURE-135`). The view keeps the frames here, bounded, and a paint
//! only picks the frame its clock reaches (`MURMURE-136`). A paint under
//! reduced motion picks the first, and nothing off screen is painted, so
//! nothing off screen plays (`MURMURE-130`, `MURMURE-131`).

use ambre_core::Validated;
use ambre_core::index::Axis;
use ambre_core::index::Pos;
use std::collections::HashMap;

use crate::message::Picture;
use ambre_bus::{ContentHash, MediaType};
use ambre_core::{Count, KnownMediaType, Octets, Seq, SeqKind};
use ambre_draw::ImageKey;

use crate::Region;
use ambre_core::{Instant, Ms, PageLoad, TimeSpan};

/// The bytes the page holds decoded (`ambre-spec-budgets.md section 6`).
/// Past it, the pictures painted longest ago go, never one on screen.
pub const PICTURES_MAX_SIZE: Count<Octets> = Count::<Octets>::new(16 * 1024 * 1024);

/// The types the Logic thread decodes for a preview. Any other file shows
/// as its chip alone.
const PREVIEWS: [KnownMediaType; 3] = [
    KnownMediaType::Png,
    KnownMediaType::Jpeg,
    KnownMediaType::Gif,
];

/// Whether a file of `media_type` shows a preview.
pub fn previews(media_type: &MediaType) -> bool {
    KnownMediaType::of(media_type).is_some_and(|known| PREVIEWS.contains(&known))
}

/// A paint of the shelf's pictures, which orders the pictures by their last
/// one.
enum PaintNumber {}

impl SeqKind for PaintNumber {
    type IssueRight = ();
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("PaintNumber");
}

/// A frame of a decoded picture, counted from zero in play order.
#[derive(PartialEq, Eq)]
pub enum AnimationFrame {}

impl Axis for AnimationFrame {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Frame");
}

enum Held {
    /// Asked of the Logic thread, not answered yet.
    Asked,
    /// Decoded, and the paint that last drew it.
    Shown {
        picture: Picture,
        painted: Seq<PaintNumber>,
    },
    /// Neither fetched nor decoded: its chip stands alone.
    Failed,
}

/// The paint each screen last started: what it drew is on screen.
#[derive(Default)]
struct Screens {
    channel: Seq<PaintNumber>,
    thread: Seq<PaintNumber>,
}

impl Screens {
    /// Whether the last paint of a screen is `paint`.
    fn last_painted(&self, paint: Seq<PaintNumber>) -> bool {
        self.channel == paint || self.thread == paint
    }
}

/// The pictures of the page, by the file they decode.
pub struct Pictures {
    held: HashMap<Validated<ContentHash>, Held>,
    bytes: Count<Octets>,
    cap: Count<Octets>,
    /// The latest paint, which orders the pictures by their last one.
    paint: Seq<PaintNumber>,
    screens: Screens,
}

impl Default for Pictures {
    fn default() -> Self {
        Self::new(PICTURES_MAX_SIZE)
    }
}

impl Pictures {
    /// A shelf that holds `cap` bytes, past the pictures on screen.
    pub fn new(cap: Count<Octets>) -> Self {
        Self {
            held: HashMap::new(),
            bytes: Count::<Octets>::new(0),
            cap,
            paint: Seq::ZERO,
            screens: Screens::default(),
        }
    }

    /// A new paint of `screen` starts: what it draws is on screen, in place
    /// of what its last paint drew.
    pub fn begin_paint(&mut self, screen: Region) {
        self.paint = self.paint.next();
        match screen {
            Region::Channel => self.screens.channel = self.paint,
            Region::Thread => self.screens.thread = self.paint,
        }
    }

    /// `media_ref` is drawn by this paint. Returns `true` when it is to be
    /// asked of the Logic thread: never asked, or dropped since.
    pub fn want(&mut self, media_ref: &Validated<ContentHash>) -> bool {
        match self.held.get_mut(media_ref) {
            Some(Held::Shown { painted, .. }) => {
                *painted = self.paint;
                false
            }
            Some(Held::Asked | Held::Failed) => false,
            None => {
                self.held.insert(media_ref.clone(), Held::Asked);
                true
            }
        }
    }

    /// The Logic thread's answer for `media_ref`. `None` leaves its chip
    /// alone. Returns `false` for a picture this shelf never asked.
    pub fn land(&mut self, media_ref: Validated<ContentHash>, picture: Option<Picture>) -> bool {
        if !matches!(self.held.get(&media_ref), Some(Held::Asked)) {
            return false;
        }
        let held = match picture {
            Some(picture) => {
                self.bytes = self.bytes.plus(picture.bytes());
                Held::Shown {
                    picture,
                    painted: self.paint,
                }
            }
            None => Held::Failed,
        };
        self.held.insert(media_ref, held);
        self.evict();
        true
    }

    /// The decoded picture of `media_ref`, if it is held.
    pub fn get(&self, media_ref: &Validated<ContentHash>) -> Option<&Picture> {
        match self.held.get(media_ref) {
            Some(Held::Shown { picture, .. }) => Some(picture),
            _ => None,
        }
    }

    /// Whether `media_ref` could not be shown.
    pub fn failed(&self, media_ref: &Validated<ContentHash>) -> bool {
        matches!(self.held.get(media_ref), Some(Held::Failed))
    }

    /// The bytes the shelf holds decoded.
    pub fn bytes(&self) -> Count<Octets> {
        self.bytes
    }

    /// Drop the pictures painted longest ago until the shelf fits its cap.
    /// A picture the last paint of a screen drew stays, past the cap if it
    /// must. It is on screen, and dropping it would fetch it again.
    fn evict(&mut self) {
        while self.bytes > self.cap {
            let coldest = self
                .held
                .iter()
                .filter_map(|(media_ref, held)| match held {
                    Held::Shown { painted, .. } if !self.screens.last_painted(*painted) => {
                        Some((*painted, media_ref))
                    }
                    _ => None,
                })
                .min_by_key(|(painted, _)| *painted)
                .map(|(_, media_ref)| media_ref.clone());
            let Some(coldest) = coldest else { return };
            if let Some(Held::Shown { picture, .. }) = self.held.remove(&coldest) {
                self.bytes = self.bytes.minus(picture.bytes());
            }
        }
    }
}

/// The motion the user asks of the page: the full one, or reduced, where
/// each animated picture holds its first frame (`MURMURE-130`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Motion {
    #[default]
    Full,
    Reduced,
}

/// The frame of `picture` its clock reaches at `now`, and when the next
/// one is due. A still picture, or a paint under reduced motion, shows the
/// first frame, and none is due (`MURMURE-130`).
pub fn frame_at(
    picture: &Picture,
    now: Instant<PageLoad>,
    motion: Motion,
) -> (Pos<AnimationFrame>, Option<Instant<PageLoad>>) {
    let total: u64 = picture.frames.iter().map(|f| f.delay.get()).sum();
    if motion == Motion::Reduced || picture.frames.len() < 2 || total == 0 {
        return (Pos::<AnimationFrame>::ZERO, None);
    }
    let at = now.get().max(0.0) as u64 % total;
    let mut until = 0;
    for (i, frame) in picture.frames.iter().enumerate() {
        until += frame.delay.get();
        if at < until {
            let due = TimeSpan::<Ms>::new(until - at).to_fractional();
            return (Pos::<AnimationFrame>::from_usize(i), Some(now.after(due)));
        }
    }
    (Pos::<AnimationFrame>::ZERO, None)
}

/// The frame `index` of `picture`, `None` past its last.
pub fn frame(
    picture: &Picture,
    index: Pos<AnimationFrame>,
) -> Option<&crate::message::PictureFrame> {
    picture.frames.get(index.to_index()?)
}

/// The key of frame `index` of `media_ref`: one texture per frame, so a
/// frame played again is drawn from what the renderer already holds.
pub fn frame_key(media_ref: &Validated<ContentHash>, index: Pos<AnimationFrame>) -> ImageKey {
    let base = ImageKey::from_address(media_ref).get();
    ImageKey::new(base ^ u64::from(index.get()).rotate_right(16))
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "pictures_tests.rs"]
mod tests;
