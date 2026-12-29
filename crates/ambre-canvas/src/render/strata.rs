//! The strata of a layer (`CANVAS-122`). A pass draws the shapes, then the
//! pictures, then the letters, so letters would show through what a walk draws
//! over them. A walk that covers something raises the layer first: the pass
//! draws one stratum whole before the next.

use ambre_core::index::{Axis, Len, Pos, Span};

use super::IndexSlots;

/// The runs of pictures of a layer: which of them a stratum draws.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum ImageRuns {}

impl Axis for ImageRuns {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ImageRun");
}

/// Where each batch of a layer stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Reached {
    pub(super) quads: Len<IndexSlots>,
    pub(super) glyphs: Len<IndexSlots>,
    pub(super) color_glyphs: Len<IndexSlots>,
    pub(super) runs: Len<ImageRuns>,
}

/// What one stratum draws of each batch, in the order the pass draws it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Stratum {
    pub(super) quads_under: Span<IndexSlots>,
    pub(super) runs: Span<ImageRuns>,
    /// The quads the walk drew over the first picture of the stratum.
    pub(super) quads_over: Span<IndexSlots>,
    pub(super) glyphs: Span<IndexSlots>,
    pub(super) color_glyphs: Span<IndexSlots>,
}

/// The strata of the layer being built.
#[derive(Default)]
pub(super) struct Strata {
    closed: Vec<Stratum>,
    from: Reached,
    /// The quads before the first picture of the open stratum.
    pictures_at: Option<Len<IndexSlots>>,
}

impl Strata {
    /// Forget every stratum: the layer is built again.
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    /// The quads drawn from here on cover the pictures of this stratum.
    pub(super) fn cover_pictures_from(&mut self, quads: Len<IndexSlots>) {
        self.pictures_at.get_or_insert(quads);
    }

    /// The runs before the open stratum: a picture joins none of them.
    pub(super) const fn runs_before(&self) -> Len<ImageRuns> {
        self.from.runs
    }

    /// Close the stratum at `now`. One that holds nothing leaves no trace.
    pub(super) fn raise(&mut self, now: Reached) {
        if now == self.from {
            return;
        }
        let from = self.from;
        let span = |start: Len<IndexSlots>, end: Len<IndexSlots>| {
            Span::new(Pos::ZERO + start, Pos::ZERO + end)
        };
        let over = self.pictures_at.take().unwrap_or(now.quads);
        self.closed.push(Stratum {
            quads_under: span(from.quads, over),
            runs: Span::new(Pos::ZERO + from.runs, Pos::ZERO + now.runs),
            quads_over: span(over, now.quads),
            glyphs: span(from.glyphs, now.glyphs),
            color_glyphs: span(from.color_glyphs, now.color_glyphs),
        });
        self.from = now;
    }

    /// Every stratum of a layer that ends at `now`.
    pub(super) fn all(&mut self, now: Reached) -> &[Stratum] {
        self.raise(now);
        &self.closed
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "strata_tests.rs"]
mod tests;
