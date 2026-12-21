//! The characters behind each glyph of a run (`PDF-005`).
//!
//! A shaped glyph is a shape, not a character. A PDF reader copies and
//! searches characters, so the writer needs, for each glyph, the text of the
//! cluster that produced it. Parley keeps that mapping as clusters, and
//! [`run_text`] reads it back for one [`GlyphRun`].
//!
//! The mapping is many-to-many. A ligature draws several characters with one
//! glyph, and a base with its combining mark may draw one character with
//! two glyphs. So each glyph names its cluster, and two glyphs of one cluster
//! name the same one. The PDF writer turns a single-glyph cluster into a
//! `ToUnicode` entry, and a multi-glyph one into an `ActualText` span.

use ambre_core::index::{Len, Pos, Span};
use ambre_core::text_offset::Byte;
use parley::{Glyph, GlyphRun};
use serde::{Deserialize, Serialize};

use crate::ParleyBrush;

/// The text a layout was built from, as far as its glyph runs need it.
///
/// Most callers hold the whole text, and [`LayoutText::whole`] wraps it.
/// Some callers keep only a tail of it, such as a run re-shaped from one of
/// its lines on. Such a caller names the byte its tail starts at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayoutText<'a> {
    /// The text, or the tail of it from `first` on.
    text: &'a str,
    /// The byte of the layout's text that `text` starts at.
    first: Pos<Byte>,
}

impl<'a> LayoutText<'a> {
    /// The whole text a layout was built from.
    #[must_use]
    pub const fn whole(text: &'a str) -> Self {
        Self {
            text,
            first: Pos::new(0),
        }
    }

    /// The layout's text from byte `first` on, held as `text`.
    #[must_use]
    pub const fn from_byte(text: &'a str, first: Pos<Byte>) -> Self {
        Self { text, first }
    }

    /// No text: the run draws its shapes and no characters.
    #[must_use]
    pub const fn none() -> Self {
        Self::whole("")
    }

    /// The characters of the layout's bytes `bytes`, `None` when they fall
    /// outside the text held or inside a character.
    fn get(self, bytes: Span<Byte>) -> Option<&'a str> {
        let first = self.first.to_usize();
        let start = bytes.start.to_usize().checked_sub(first)?;
        let end = bytes.end.to_usize().checked_sub(first)?;
        self.text.get(start..end)
    }
}

/// The source text of one glyph run, and the cluster each glyph draws.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RunText {
    /// The slice of the layout's text that the run draws, in logical order.
    pub text: String,
    /// One cluster per glyph, in the order the run draws its glyphs.
    pub clusters: Vec<GlyphCluster>,
}

/// The bytes of [`RunText::text`] that one glyph draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct GlyphCluster {
    /// The first byte of the cluster.
    pub start: Pos<Byte>,
    /// The bytes the cluster holds.
    pub len: Len<Byte>,
}

impl GlyphCluster {
    /// The bytes the cluster holds, from its start.
    pub fn span(self) -> Span<Byte> {
        Span::from_len(self.start, self.len)
    }
}

/// Whether a cluster draws a glyph of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Draws {
    /// A ligature component, or a mark merged into its base.
    Nothing,
    /// One glyph or more.
    Glyphs,
}

/// One cluster of a shaped run, in logical order.
#[derive(Debug, Clone, Copy)]
struct Shaped {
    /// The bytes of the layout's text the cluster stands for.
    bytes: Span<Byte>,
    /// Whether the cluster draws a glyph.
    draws: Draws,
}

/// The text a glyph run draws, read from `source`, the text its layout was
/// built from.
///
/// Each glyph gets the text range of its cluster. A cluster with no glyph is
/// a ligature component, or a mark the shaper merged into its base. Its
/// characters join the cluster that drew them, the one before it in logical
/// order.
///
/// Returns `None` when `source` is not the layout's text: a cluster range
/// falls past its end or inside a character. The run then draws shapes alone,
/// as it did before the mapping existed. It never panics.
pub fn run_text(run: &GlyphRun<'_, ParleyBrush>, source: LayoutText<'_>) -> Option<RunText> {
    let mapped = mapped_glyphs(run);
    let SliceText { text, low } = slice_text(&mapped, source)?;
    let clusters = mapped
        .iter()
        .map(|(_, bytes)| relative(*bytes, low))
        .collect();
    Some(RunText { text, clusters })
}

/// The cluster a glyph draws, as bytes of the text that starts at `low`.
pub(crate) fn relative(bytes: Span<Byte>, low: Pos<Byte>) -> GlyphCluster {
    GlyphCluster {
        start: Pos::from_usize(bytes.start.to_usize().saturating_sub(low.to_usize())),
        len: bytes.len(),
    }
}

/// The text a run of glyphs draws.
pub(crate) struct SliceText {
    /// The characters, read from the source.
    pub(crate) text: String,
    /// The byte of the layout's text that `text` starts at.
    pub(crate) low: Pos<Byte>,
}

/// The text the glyphs of `mapped` draw, read from `source`.
///
/// `None` when a cluster range falls past the end of `source` or inside a
/// character. `source` is then not the text the layout was built from.
pub(crate) fn slice_text(
    mapped: &[(Glyph, Span<Byte>)],
    source: LayoutText<'_>,
) -> Option<SliceText> {
    let low = mapped.iter().map(|(_, b)| b.start).min()?;
    let high = mapped.iter().map(|(_, b)| b.end).max()?;
    // Every span must cut `source` at character boundaries, or the text is
    // not the one the layout was built from.
    if mapped.iter().any(|(_, b)| source.get(*b).is_none()) {
        return None;
    }
    let text = source.get(Span::new(low, high))?.to_owned();
    Some(SliceText { text, low })
}

/// The glyphs of a glyph run in the order it draws them, each with the bytes
/// of the layout's text its cluster stands for. Empty for a run with no
/// glyph, or one whose glyphs the shaped run does not hold.
///
/// One walk of the shaped run serves both the glyphs and their clusters.
/// The walk parley does to hand out [`GlyphRun::glyphs`] is spent only to
/// tell apart two slices of one style.
pub(crate) fn mapped_glyphs(run: &GlyphRun<'_, ParleyBrush>) -> Vec<(Glyph, Span<Byte>)> {
    let shaped = run.run();
    // Parley's cluster iterator tells no length, so a collect would grow the
    // list by doubling. The run knows its cluster count.
    let mut logical: Vec<Shaped> = Vec::with_capacity(shaped.len());
    logical.extend(shaped.clusters().map(|cluster| Shaped {
        bytes: Span::from_usize_range(cluster.text_range()),
        draws: if cluster.glyphs().next().is_some() {
            Draws::Glyphs
        } else {
            Draws::Nothing
        },
    }));
    own_glyphless_clusters(&mut logical);
    // Visual order is logical order, reversed for a right-to-left run: the
    // order `GlyphRun::glyphs` walks its clusters in. A cluster draws one
    // glyph most of the time, so the logical count sizes the list.
    let mut visual: Vec<(Glyph, Span<Byte>)> = Vec::with_capacity(logical.len());
    let mut place = |(cluster, owner): (parley::Cluster<'_, ParleyBrush>, &Shaped)| {
        visual.extend(cluster.glyphs().map(|glyph| (glyph, owner.bytes)));
    };
    if shaped.is_rtl() {
        shaped
            .visual_clusters()
            .zip(logical.iter().rev())
            .for_each(&mut place);
    } else {
        shaped.visual_clusters().zip(&logical).for_each(&mut place);
    }
    slice_of(run, visual)
}

/// The glyphs of `run` among `visual`, the glyphs of its shaped run in
/// visual order. Empty when no slice of `visual` draws them.
///
/// A glyph run is a slice of its shaped run: the longest stretch of glyphs of
/// one style. The slice's first glyph is private to parley. When one stretch
/// alone holds the run's style, it is the slice. Otherwise the glyphs tell
/// the slice, and the first match serves. Two stretches that draw the same
/// glyphs differ in characters only where two spellings share a glyph.
fn slice_of(
    run: &GlyphRun<'_, ParleyBrush>,
    mut visual: Vec<(Glyph, Span<Byte>)>,
) -> Vec<(Glyph, Span<Byte>)> {
    let Some(style) = run.glyphs().next().map(|g| g.style_index()) else {
        return Vec::new();
    };
    let mut stretches = visual
        .chunk_by(|(a, _), (b, _)| a.style_index() == b.style_index())
        .scan(0, |at, stretch| {
            let start = *at;
            *at += stretch.len();
            Some(start..*at)
        })
        .filter(|range| {
            visual
                .get(range.start)
                .is_some_and(|(g, _)| g.style_index() == style)
        });
    let only = stretches.next();
    let range = match (only, stretches.next()) {
        (Some(only), None) => only,
        (None, _) => return Vec::new(),
        (Some(_), Some(_)) => {
            let drawn: Vec<Glyph> = run.glyphs().collect();
            let first = (0..=visual.len().saturating_sub(drawn.len())).find(|&at| {
                visual
                    .get(at..at + drawn.len())
                    .is_some_and(|slice| slice.iter().map(|(g, _)| g).eq(drawn.iter()))
            });
            match first {
                Some(first) => first..first + drawn.len(),
                None => return Vec::new(),
            }
        }
    };
    visual.truncate(range.end);
    visual.drain(..range.start);
    visual
}

/// Make each glyphless cluster of `logical` join its owner. `logical` holds
/// the clusters in logical order. An owner's bytes grow to hold those of the
/// glyphless clusters it owns.
///
/// The owner is the last cluster before it that draws a glyph. A glyphless
/// cluster at the head of the run has none, so it joins the first cluster
/// after it that draws one. Adjacent spans stay contiguous, so a merge is a
/// union. A glyphless cluster keeps its own bytes: it draws nothing.
fn own_glyphless_clusters(logical: &mut [Shaped]) {
    let mut owner: Option<usize> = None;
    let mut orphan_start: Option<Pos<Byte>> = None;
    for index in 0..logical.len() {
        let Some(&Shaped { bytes, draws }) = logical.get(index) else {
            continue;
        };
        if draws == Draws::Glyphs {
            if let (Some(start), Some(own)) = (orphan_start.take(), logical.get_mut(index)) {
                own.bytes.start = own.bytes.start.min(start);
            }
            owner = Some(index);
            continue;
        }
        match owner.and_then(|at| logical.get_mut(at)) {
            Some(own) => {
                own.bytes.start = own.bytes.start.min(bytes.start);
                own.bytes.end = own.bytes.end.max(bytes.end);
            }
            None => {
                orphan_start = Some(orphan_start.map_or(bytes.start, |s| s.min(bytes.start)));
            }
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "cluster_tests.rs"]
mod tests;
