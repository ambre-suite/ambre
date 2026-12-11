//! What each pipeline reads per vertex, and the quad counts its buffers
//! start at and grow by. A run binds one picture or one video.

use ambre_core::VideoSlots;
use ambre_core::index::{Axis, Len, Pos, Span};
use ambre_core::{Count, NarrowCount, Octets, Point, Px, View};
use ambre_draw::{Color, ImageKey};
use bytemuck::{Pod, Zeroable};

use crate::render::UvBox;
use crate::space::Uv;

// ============================================================================
// Quad pipeline
// ============================================================================

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct QuadVertex {
    pub(super) pos: [f32; 2],
    pub(super) color: [f32; 4],
}

impl QuadVertex {
    /// A vertex at `pos`, filled with `color`.
    pub(super) fn new(pos: Point<Px<View>>, color: Color) -> Self {
        Self {
            pos: [pos.x.get(), pos.y.get()],
            // peniko::AlphaColor<Srgb> stores [r, g, b, a] as f32 0..=1.
            color: color.components,
        }
    }
}

/// The quads a layer's quad buffers hold before they first grow.
pub(super) const INITIAL_QUADS: Count<Quads> = Count::new(8192);

/// The quads of a batch: a rectangle, a line, a glyph or a picture, each
/// four vertices and six indices.
pub(super) enum Quads {}

impl NarrowCount for Quads {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Quads");
}

/// The bytes `quads` quads of the vertex `V` take: four vertices each.
pub(super) fn vertex_bytes<V>(quads: Count<Quads>) -> Count<Octets> {
    Count::<Octets>::new(u64::from(quads.get()) * 4 * std::mem::size_of::<V>() as u64)
}

/// The bytes the indices of `quads` quads take: six `u32` each.
pub(super) fn index_bytes(quads: Count<Quads>) -> Count<Octets> {
    Count::<Octets>::new(u64::from(quads.get()) * 6 * std::mem::size_of::<u32>() as u64)
}

/// The slots of an index buffer: where a draw starts and stops reading it.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum IndexSlots {}

impl Axis for IndexSlots {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("IndexSlot");
}

/// The len of an index list a batch holds, as a draw reads it. A batch never
/// holds four billion indices: the buffer could not be allocated first.
pub(super) fn indices_len<I>(indices: &[I]) -> Len<IndexSlots> {
    Len::new(u32::try_from(indices.len()).unwrap_or(u32::MAX))
}

// ============================================================================
// Glyph pipeline
// ============================================================================

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct GlyphVertex {
    pos: [f32; 2],
    uv: [f32; 2],
    color: [f32; 4],
}

impl GlyphVertex {
    /// A vertex at `pos` that samples the atlas at `uv`, tinted `tint`. A
    /// colour glyph has no tint: its pipeline ignores the opaque black it
    /// carries.
    pub(super) fn new(pos: Point<Px<View>>, uv: Point<Px<Uv>>, tint: Option<Color>) -> Self {
        Self {
            pos: [pos.x.get(), pos.y.get()],
            uv: [uv.x.get(), uv.y.get()],
            color: tint.map_or([0.0, 0.0, 0.0, 1.0], |c| c.components),
        }
    }
}

/// One axis-aligned glyph quad in view pixels, and the box of the atlas it
/// samples. The lengths are unwrapped into the `f32` of `GlyphVertex` alone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct GlyphQuad {
    /// The left edge.
    pub(super) x: Px<View>,
    /// The top edge.
    pub(super) y: Px<View>,
    pub(super) width: Px<View>,
    pub(super) height: Px<View>,
    /// The box of the atlas the quad samples.
    pub(super) uv: UvBox,
}

/// The glyph quads a layer's glyph buffers hold before they first grow.
pub(super) const INITIAL_GLYPHS: Count<Quads> = Count::new(4096);

// ============================================================================
// Image pipeline
// ============================================================================

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct ImageVertex {
    pos: [f32; 2],
    uv: [f32; 2],
}

impl ImageVertex {
    /// A vertex at `pos` that samples its picture at `uv`.
    pub(super) fn new(pos: Point<Px<View>>, uv: Point<Px<Uv>>) -> Self {
        Self {
            pos: [pos.x.get(), pos.y.get()],
            uv: [uv.x.get(), uv.y.get()],
        }
    }
}

/// A stretch of the image index buffer drawn with one texture bound.
///
/// Images cannot collapse into a single draw the way quads and glyphs do. Each
/// picture is its own texture, so each needs its own bind group. What a run buys
/// instead is *order*. The batch is filled in the order the walk drew.
/// Consecutive quads sharing a texture extend the run they are already in. A
/// board of ten copies of one picture costs one draw, and two overlapping
/// pictures keep the walk's own order between them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ImageRun {
    pub(super) key: Binding,
    /// Index range into the layer's image index buffer.
    pub(super) indices: Span<IndexSlots>,
}
/// The texture one run of the image batch binds. It holds a picture the caller decoded, or the
/// picture of a received video, copied at this paint (`CALL-015`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Binding {
    /// A decoded picture, by the key its caller gave it.
    Picture(ImageKey),
    /// The video of a call, by its slot.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        expect(dead_code, reason = "the page alone holds a video")
    )]
    Video(Pos<VideoSlots>),
}
