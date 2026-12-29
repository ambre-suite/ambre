//! Which pictures on screen paint their stored file, and the swap between a
//! thumbnail and its full picture (`features/ambre-spec-toile-media.md
//! section 4`).
//!
//! The view chooses at each viewport reply. A picture whose box on screen is
//! larger than its thumbnail wants the stored file (`TOILE-IO-207`). The
//! largest boxes come first, until the full pictures of the frame fill the
//! sharp frame budget (`TOILE-IO-209`). The renderer holds every picture of a
//! frame under one texture budget (`CANVAS-066`). A frame that drew more full
//! pictures than fit would evict and upload again on each paint.

use ambre_core::hash::{HashMap, HashSet};
use ambre_core::{Board, ContentHash, Count, Image, Octets, Px, Scale, Size, Validated, View};
use kurbo::Affine;

use super::render::DecodedImage;
use crate::logic::interop::SHARP_EDGE;
use crate::message::{DisplayGeom, DisplayNode};

/// The media addresses a display list names and the view cannot paint: not in
/// the store, not already asked for, each listed once.
///
/// It is the culled list that is walked, so only what survived the viewport
/// query is asked for. A board of two hundred photographs transfers the ones
/// on screen (`toile-media`).
pub fn missing_media(
    nodes: &[DisplayNode],
    images: &HashMap<Validated<ContentHash>, DecodedImage>,
    requested: &HashSet<Validated<ContentHash>>,
) -> Vec<Validated<ContentHash>> {
    let mut out: Vec<Validated<ContentHash>> = Vec::new();
    for node in nodes {
        let DisplayNode::Element(de) = node else {
            continue;
        };
        let DisplayGeom::Image(Some(hash)) = &de.geom else {
            continue;
        };
        if images.contains_key(hash) || requested.contains(hash) || out.iter().any(|h| h == hash) {
            continue;
        }
        out.push(hash.clone());
    }
    out
}

/// The textures the full pictures of one frame may hold, mip chains included
/// (`TOILE-IO-209`, `ambre-spec-budgets.md section 6`). Two thirds of the
/// texture budget of the renderer: the last third holds the thumbnails.
pub const SHARP_FRAME_BUDGET: Count<Octets> = Count::<Octets>::new(16 * 1024 * 1024);

/// How many physical pixels a logical pixel may fill. A view lays out in
/// logical pixels and never learns the density of its screen (`CANVAS-044`).
/// So a picture is sharpened as if the screen were dense.
const DENSITY_ALLOWANCE: f64 = 2.0;

/// The decoded pictures of a view, by address.
type Store = HashMap<Validated<ContentHash>, DecodedImage>;

/// The full pictures of one view: the thumbnails they displaced, and the
/// requests in flight.
#[derive(Default)]
pub struct SharpPictures {
    /// The thumbnail of each picture whose full picture paints now. The store
    /// the walk reads holds the full picture in its place.
    thumbs: Store,
    /// The addresses the last viewport reply wanted sharp.
    wanted: HashSet<Validated<ContentHash>>,
    /// The addresses asked for at full resolution and not answered. One the
    /// board cannot serve is never answered, and stays here: it is not asked
    /// again (`TOILE-IO-211`).
    requested: HashSet<Validated<ContentHash>>,
}

/// What one settle changed, and what it asks for.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Settled {
    /// The addresses to ask for at full resolution, each once.
    pub ask: Vec<Validated<ContentHash>>,
    /// Whether a full picture gave way to its thumbnail, so the frame paints
    /// again.
    pub repaint: Repaint,
}

ambre_core::define_flag! {
    /// Whether a settle changed what the frame paints.
    pub enum Repaint {
        Unchanged,
        Due,
    }
}

impl SharpPictures {
    /// Choose the pictures of `nodes` to sharpen at `zoom`, then give each
    /// full picture no longer chosen back its thumbnail in `images`
    /// (`TOILE-IO-210`). Answers the chosen addresses still to ask for.
    pub fn settle(
        &mut self,
        nodes: &[DisplayNode],
        zoom: Scale<Board, View>,
        images: &mut Store,
    ) -> Settled {
        let chosen = choose(nodes, zoom, images, &self.thumbs);
        self.wanted = chosen.iter().cloned().collect();
        let leaving: Vec<Validated<ContentHash>> = self
            .thumbs
            .keys()
            .filter(|address| !self.wanted.contains(*address))
            .cloned()
            .collect();
        let repaint = if leaving.is_empty() {
            Repaint::Unchanged
        } else {
            Repaint::Due
        };
        for address in leaving {
            if let Some(thumb) = self.thumbs.remove(&address) {
                images.insert(address, thumb);
            }
        }
        let ask = chosen
            .into_iter()
            .filter(|address| {
                !self.thumbs.contains_key(address) && !self.requested.contains(address)
            })
            .collect();
        Settled { ask, repaint }
    }

    /// Record the addresses whose request left, so none is asked twice
    /// (`TOILE-IO-211`).
    pub fn asked(&mut self, addresses: &[Validated<ContentHash>]) {
        self.requested.extend(addresses.iter().cloned());
    }

    /// A full picture arrived. It paints in place of the thumbnail when the
    /// frame still wants it, and is dropped otherwise. The board keeps a copy,
    /// so a later ask costs no download (`TOILE-IO-212`). Answers whether the
    /// frame paints again.
    pub fn full_arrived(
        &mut self,
        address: Validated<ContentHash>,
        full: DecodedImage,
        images: &mut Store,
    ) -> bool {
        self.requested.remove(&address);
        if !self.wanted.contains(&address) {
            return false;
        }
        if let Some(thumb) = images.insert(address.clone(), full)
            && !self.thumbs.contains_key(&address)
        {
            self.thumbs.insert(address, thumb);
        }
        true
    }

    /// A thumbnail arrived. It waits aside while the full picture paints, and
    /// paints otherwise.
    pub fn thumbnail_arrived(
        &mut self,
        address: Validated<ContentHash>,
        thumb: DecodedImage,
        images: &mut Store,
    ) {
        match self.thumbs.get_mut(&address) {
            Some(aside) => *aside = thumb,
            None => {
                images.insert(address, thumb);
            }
        }
    }
}

/// The pictures of `nodes` to sharpen at `zoom`, largest box first, within
/// [`SHARP_FRAME_BUDGET`] (`TOILE-IO-207`, `TOILE-IO-209`).
///
/// A picture is measured by its thumbnail: `thumbs` holds those displaced by a
/// full picture, `images` the others. A picture with no thumbnail is not
/// chosen, and neither is one no larger than its thumbnail edge: its
/// thumbnail is the whole picture.
pub fn choose(
    nodes: &[DisplayNode],
    zoom: Scale<Board, View>,
    images: &Store,
    thumbs: &Store,
) -> Vec<Validated<ContentHash>> {
    // Each candidate once, at the largest box it is drawn in.
    let mut candidates: Vec<(Validated<ContentHash>, f64, Count<Octets>)> = Vec::new();
    for node in nodes {
        let DisplayNode::Element(element) = node else {
            continue;
        };
        let DisplayGeom::Image(Some(address)) = &element.geom else {
            continue;
        };
        let Some(thumb) = thumbs.get(address).or_else(|| images.get(address)) else {
            continue;
        };
        let longest = thumb.size.width.max(thumb.size.height);
        if longest < ambre_convert::images::THUMB_EDGE {
            continue;
        }
        let scale = zoom.get() * linear_scale(element.transform);
        let (width, height) = (
            element.bounds.width() * scale,
            element.bounds.height() * scale,
        );
        if width.max(height) * DENSITY_ALLOWANCE <= f64::from(longest.get()) {
            continue;
        }
        let area = width * height;
        match candidates.iter_mut().find(|(held, ..)| held == address) {
            Some(held) => held.1 = held.1.max(area),
            None => candidates.push((address.clone(), area, texture_cost(thumb.size))),
        }
    }
    candidates.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut spent = Count::<Octets>::new(0);
    candidates
        .into_iter()
        .filter_map(|(address, _, cost)| {
            let after = spent.plus(cost);
            (after <= SHARP_FRAME_BUDGET).then(|| {
                spent = after;
                address
            })
        })
        .collect()
}

/// The factor `transform` scales a length by. A rotation keeps lengths, so
/// the root of the determinant reads the scale whatever the turn.
fn linear_scale(transform: Affine) -> f64 {
    transform.determinant().abs().sqrt()
}

/// What the full picture of a thumbnail of `thumb` costs as a texture. It is
/// the thumbnail scaled up to [`SHARP_EDGE`], at four bytes a pixel. Its mip
/// chain adds a third more. A chain halves each side down to one pixel, so it holds
/// less than a third and the floor never falls short. A stored file smaller
/// than the edge costs less still.
fn texture_cost(thumb: Size<Px<Image>>) -> Count<Octets> {
    let (width, height) = (f64::from(thumb.width.get()), f64::from(thumb.height.get()));
    let scale = f64::from(SHARP_EDGE.get()) / width.max(height).max(1.0);
    let pixels = (width * scale).ceil() * (height * scale).ceil();
    // The product of two sides under the sharp edge, with its chain, is under
    // 6 MiB, and fits a `u64`.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "two sides under the sharp edge"
    )]
    let bytes = (pixels * 4.0 * 4.0 / 3.0).floor() as u64;
    Count::<Octets>::new(bytes)
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "sharp_tests.rs"]
mod tests;
