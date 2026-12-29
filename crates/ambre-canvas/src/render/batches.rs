//! Each layer owns its own vertex and index buffers. The content pass and the
//! overlay pass then encode into one command encoder, and neither overwrites
//! the other.

use ambre_core::index::{Len, Pos, Span};
use ambre_core::{Count, Octets};

use crate::render::strata::{Reached, Strata, Stratum};
use crate::render::{
    GlyphVertex, INITIAL_GLYPHS, INITIAL_QUADS, ImageRun, ImageVertex, QuadVertex,
    grow_buffer_if_needed, index_bytes, indices_len, vertex_bytes,
};

// ============================================================================
// Layer batches
// ============================================================================

/// Identifies which set of batches receives subsequent `push_quad` / `push_glyph`
/// calls. The CELLS layer renders to a ping-pong offscreen texture and may be
/// reused across frames via dirty-rect updates. The OVERLAY layer renders
/// directly to the swapchain on top of the blitted cells texture.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layer {
    Content,
    Overlay,
}

/// Per-layer CPU batches + GPU buffers. Each layer owns its own VB/IB so the
/// two passes can be encoded into the same command encoder without overwriting
/// each other. The `drawn_*` fields record the last upload. An idle
/// frame can then re-encode draw calls using the previously uploaded GPU
/// buffers, without rebuilding the CPU side.
pub(super) struct LayerBatches {
    pub(super) quad_vertices: Vec<QuadVertex>,
    pub(super) quad_indices: Vec<u32>,
    pub(super) glyph_vertices: Vec<GlyphVertex>,
    pub(super) glyph_indices: Vec<u32>,
    /// Color-glyph batch (color emoji): same `GlyphVertex` layout, drawn by the
    /// color pipeline against the RGBA color atlas.
    pub(super) color_glyph_vertices: Vec<GlyphVertex>,
    pub(super) color_glyph_indices: Vec<u32>,
    /// Image batch: one vertex buffer for the layer, cut into `image_runs` by
    /// the texture each stretch needs bound.
    pub(super) image_vertices: Vec<ImageVertex>,
    pub(super) image_indices: Vec<u32>,
    pub(super) image_runs: Vec<ImageRun>,
    /// What the walk covers with what it draws next (`CANVAS-122`).
    pub(super) strata: Strata,
    pub(super) quad_vb: wgpu::Buffer,
    pub(super) quad_ib: wgpu::Buffer,
    pub(super) glyph_vb: wgpu::Buffer,
    pub(super) glyph_ib: wgpu::Buffer,
    pub(super) color_glyph_vb: wgpu::Buffer,
    pub(super) color_glyph_ib: wgpu::Buffer,
    pub(super) image_vb: wgpu::Buffer,
    pub(super) image_ib: wgpu::Buffer,
    /// The strata of the last upload. An idle frame draws them again from the
    /// GPU buffers.
    pub(super) drawn_strata: Vec<Stratum>,
    /// The runs of the last upload, kept whole. An idle frame re-encodes the
    /// same draws against the same buffer.
    pub(super) drawn_image_runs: Vec<ImageRun>,
    /// Armed by `begin_rebuild()`. When armed, `upload_if_rebuilding()`
    /// transfers the CPU vecs to the GPU and refreshes `drawn_*`. Otherwise
    /// the GPU buffer state is preserved across frames.
    rebuilding: RebuildLatch,
}

/// Armed when a layer's CPU batch is rebuilt, taken by its upload.
///
/// A layer the frame never begins is never armed, so a `Reuse` plan uploads
/// nothing (`CANVAS-003`). One rebuild uploads once.
#[derive(Default)]
pub(super) struct RebuildLatch(bool);

impl RebuildLatch {
    /// The batch is being rebuilt this frame.
    pub(super) fn arm(&mut self) {
        self.0 = true;
    }

    /// Whether an upload is owed, disarming the latch.
    pub(super) fn take(&mut self) -> bool {
        std::mem::take(&mut self.0)
    }
}

impl LayerBatches {
    pub(super) fn new(device: &wgpu::Device, label_prefix: &str) -> Self {
        let quad_vb = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(&format!("{label_prefix}_quad_vb")),
            size: vertex_bytes::<QuadVertex>(INITIAL_QUADS).get(),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let quad_ib = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(&format!("{label_prefix}_quad_ib")),
            size: index_bytes(INITIAL_QUADS).get(),
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let glyph_vb = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(&format!("{label_prefix}_glyph_vb")),
            size: vertex_bytes::<GlyphVertex>(INITIAL_GLYPHS).get(),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let glyph_ib = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(&format!("{label_prefix}_glyph_ib")),
            size: index_bytes(INITIAL_GLYPHS).get(),
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // Color glyphs are rare (emoji): start small, grow on demand.
        let color_glyph_vb = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(&format!("{label_prefix}_color_glyph_vb")),
            size: vertex_bytes::<GlyphVertex>(Count::new(256)).get(),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let color_glyph_ib = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(&format!("{label_prefix}_color_glyph_ib")),
            size: index_bytes(Count::new(256)).get(),
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // Images are few per frame even on a busy board: start small and grow.
        let image_vb = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(&format!("{label_prefix}_image_vb")),
            size: vertex_bytes::<ImageVertex>(Count::new(64)).get(),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let image_ib = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(&format!("{label_prefix}_image_ib")),
            size: index_bytes(Count::new(64)).get(),
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            quad_vertices: Vec::with_capacity(INITIAL_QUADS.get() as usize * 4),
            quad_indices: Vec::with_capacity(INITIAL_QUADS.get() as usize * 6),
            glyph_vertices: Vec::with_capacity(INITIAL_GLYPHS.get() as usize * 4),
            glyph_indices: Vec::with_capacity(INITIAL_GLYPHS.get() as usize * 6),
            color_glyph_vertices: Vec::new(),
            color_glyph_indices: Vec::new(),
            image_vertices: Vec::new(),
            image_indices: Vec::new(),
            image_runs: Vec::new(),
            strata: Strata::default(),
            quad_vb,
            quad_ib,
            glyph_vb,
            glyph_ib,
            color_glyph_vb,
            color_glyph_ib,
            image_vb,
            image_ib,
            drawn_strata: Vec::new(),
            drawn_image_runs: Vec::new(),
            rebuilding: RebuildLatch::default(),
        }
    }

    /// Caller signals that this layer's CPU batch will be rebuilt from
    /// scratch this frame. Clears the CPU vecs and arms `upload_if_rebuilding`.
    pub(super) fn begin_rebuild(&mut self) {
        self.quad_vertices.clear();
        self.quad_indices.clear();
        self.glyph_vertices.clear();
        self.glyph_indices.clear();
        self.color_glyph_vertices.clear();
        self.color_glyph_indices.clear();
        self.image_vertices.clear();
        self.image_indices.clear();
        self.image_runs.clear();
        self.strata.clear();
        self.rebuilding.arm();
    }

    /// Upload the CPU batches to the GPU only if `begin_rebuild` was called
    /// this frame. Otherwise the GPU buffer state and the `drawn_*` fields persist
    /// from the previous upload.
    pub(super) fn upload_if_rebuilding(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        label_prefix: &str,
    ) {
        if !self.rebuilding.take() {
            return;
        }
        let mut quad_fits = true;
        if !self.quad_indices.is_empty() {
            quad_fits = grow_buffer_if_needed(
                device,
                &mut self.quad_vb,
                Count::<Octets>::of(std::mem::size_of_val(self.quad_vertices.as_slice())),
                wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                "quad_vb",
                label_prefix,
            ) && grow_buffer_if_needed(
                device,
                &mut self.quad_ib,
                Count::<Octets>::of(std::mem::size_of_val(self.quad_indices.as_slice())),
                wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                "quad_ib",
                label_prefix,
            );
            if quad_fits {
                queue.write_buffer(&self.quad_vb, 0, bytemuck::cast_slice(&self.quad_vertices));
                queue.write_buffer(&self.quad_ib, 0, bytemuck::cast_slice(&self.quad_indices));
            }
        }
        let mut glyph_fits = true;
        if !self.glyph_indices.is_empty() {
            glyph_fits = grow_buffer_if_needed(
                device,
                &mut self.glyph_vb,
                Count::<Octets>::of(std::mem::size_of_val(self.glyph_vertices.as_slice())),
                wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                "glyph_vb",
                label_prefix,
            ) && grow_buffer_if_needed(
                device,
                &mut self.glyph_ib,
                Count::<Octets>::of(std::mem::size_of_val(self.glyph_indices.as_slice())),
                wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                "glyph_ib",
                label_prefix,
            );
            if glyph_fits {
                queue.write_buffer(
                    &self.glyph_vb,
                    0,
                    bytemuck::cast_slice(&self.glyph_vertices),
                );
                queue.write_buffer(&self.glyph_ib, 0, bytemuck::cast_slice(&self.glyph_indices));
            }
        }
        let mut color_glyph_fits = true;
        if !self.color_glyph_indices.is_empty() {
            color_glyph_fits = grow_buffer_if_needed(
                device,
                &mut self.color_glyph_vb,
                Count::<Octets>::of(std::mem::size_of_val(self.color_glyph_vertices.as_slice())),
                wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                "color_glyph_vb",
                label_prefix,
            ) && grow_buffer_if_needed(
                device,
                &mut self.color_glyph_ib,
                Count::<Octets>::of(std::mem::size_of_val(self.color_glyph_indices.as_slice())),
                wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                "color_glyph_ib",
                label_prefix,
            );
            if color_glyph_fits {
                queue.write_buffer(
                    &self.color_glyph_vb,
                    0,
                    bytemuck::cast_slice(&self.color_glyph_vertices),
                );
                queue.write_buffer(
                    &self.color_glyph_ib,
                    0,
                    bytemuck::cast_slice(&self.color_glyph_indices),
                );
            }
        }
        let mut image_fits = true;
        if !self.image_indices.is_empty() {
            image_fits = grow_buffer_if_needed(
                device,
                &mut self.image_vb,
                Count::<Octets>::of(std::mem::size_of_val(self.image_vertices.as_slice())),
                wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                "image_vb",
                label_prefix,
            ) && grow_buffer_if_needed(
                device,
                &mut self.image_ib,
                Count::<Octets>::of(std::mem::size_of_val(self.image_indices.as_slice())),
                wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                "image_ib",
                label_prefix,
            );
            if image_fits {
                queue.write_buffer(
                    &self.image_vb,
                    0,
                    bytemuck::cast_slice(&self.image_vertices),
                );
                queue.write_buffer(&self.image_ib, 0, bytemuck::cast_slice(&self.image_indices));
            }
        }
        // Refresh what the encode passes draw. A batch past the buffer bound
        // draws nothing this frame (`CANVAS-109`).
        self.drawn_image_runs.clear();
        self.drawn_image_runs.extend_from_slice(&self.image_runs);
        let reached = self.reached();
        self.drawn_strata.clear();
        self.drawn_strata
            .extend_from_slice(self.strata.all(reached));
        let nothing = Span::new(Pos::ZERO, Pos::ZERO);
        for stratum in &mut self.drawn_strata {
            if !quad_fits {
                stratum.quads_under = nothing;
                stratum.quads_over = nothing;
            }
            if !image_fits {
                stratum.runs = Span::new(Pos::ZERO, Pos::ZERO);
            }
            if !glyph_fits {
                stratum.glyphs = nothing;
            }
            if !color_glyph_fits {
                stratum.color_glyphs = nothing;
            }
        }
    }

    /// Where each batch stands now.
    fn reached(&self) -> Reached {
        Reached {
            quads: indices_len(&self.quad_indices),
            glyphs: indices_len(&self.glyph_indices),
            color_glyphs: indices_len(&self.color_glyph_indices),
            runs: Len::of(self.image_runs.len()),
        }
    }

    /// What comes next covers what stands, the letters included.
    pub(super) fn raise(&mut self) {
        let reached = self.reached();
        self.strata.raise(reached);
    }
}
