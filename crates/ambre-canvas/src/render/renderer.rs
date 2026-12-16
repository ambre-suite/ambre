// ambre-canvas/src/render/renderer.rs
// ============================================================================
// QuadRenderer owns the four wgpu pipelines (quad, glyph, color glyph, blit)
// and the GlyphAtlas. It also owns the ping-pong offscreen pair for the
// persistent cells layer, and the per-frame dirty-rect flush. Also the
// offscreen target and the repaint plan enums. The `include_str!("*.wgsl")`
// calls resolve against this dir.
// ============================================================================

use super::media::{ImageTextures, VideoTexture};
use super::*;
use crate::SurfaceSize;
use ambre_core::Point;
use ambre_core::index::Pos;
use ambre_core::{Count, Css, Device, Octets, Px, Scale, Size, Texel, VideoSlots, View};
use ambre_draw::{Color, Line, Rect};
use std::collections::HashMap;

// ============================================================================
// Offscreen target
// ============================================================================

pub(super) struct OffscreenTarget {
    texture: wgpu::Texture,
    pub(super) view: wgpu::TextureView,
}

impl OffscreenTarget {
    pub(super) fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        size: Size<Px<Texel>>,
        label: &str,
    ) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: (size.width.max(Px::new(1))).get(),
                height: (size.height.max(Px::new(1))).get(),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        Self { texture, view }
    }
}

// ============================================================================
// ContentRepaint
// ============================================================================

/// How to repaint the CONTENT (persistent) layer this frame.
///
/// `Scroll` shifts the previous frame's offscreen via `copy_texture_to_texture`
/// then renders the freshly pushed content geometry on top (typically the strip
/// entering the viewport). `Reuse` skips all content work and re-blits the
/// existing offscreen unchanged -- the orchestrator must NOT have called
/// `begin_layer(Layer::Content)` in this case.
///
/// The shift is in the pixel space `P`. A view plans it in view pixels, and
/// [`SurfaceSize::on_device`] scales it to the device pixels of the buffer.
#[derive(Clone, Copy, Debug)]
pub enum ContentRepaint<P = Px<View>> {
    Full,
    Scroll { dx: P, dy: P },
    Reuse,
}

/// How to repaint one layer this frame: the plan's choice for the OVERLAY
/// (transient, swapchain) layer, and the frame's choice for each layer.
///
/// `Redraw` uploads the freshly pushed geometry to the GPU.
/// `Reuse` skips the upload and re-issues the draw call using the previously
/// uploaded GPU buffer -- used on idle frames where nothing visible changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerRepaint {
    Redraw,
    Reuse,
}

// ============================================================================
// QuadRenderer
// ============================================================================

/// Owns all wgpu pipelines (quad, glyph, blit), the GlyphAtlas, ping-pong
/// offscreen pair for the persistent cells layer, and per-layer CPU+GPU
/// batches.
pub struct QuadRenderer {
    // -- Pipelines --
    pub(super) quad_pipeline: wgpu::RenderPipeline,
    pub(super) glyph_pipeline: wgpu::RenderPipeline,
    /// Full-color glyph pipeline (color emoji): samples the RGBA color atlas
    /// and outputs the texel directly, ignoring the vertex tint.
    pub(super) color_glyph_pipeline: wgpu::RenderPipeline,
    pub(super) image_pipeline: wgpu::RenderPipeline,
    pub(super) blit_pipeline: wgpu::RenderPipeline,

    // -- Shared uniform (viewport size) --
    pub(super) uniform_buf: wgpu::Buffer,
    pub(super) uniform_bg: wgpu::BindGroup,

    // -- Glyph atlas + its bind groups (mask + color) --
    pub(super) atlas_bind_group: wgpu::BindGroup,
    pub(super) color_atlas_bind_group: wgpu::BindGroup,
    /// Kept so the color bind group can be rebuilt when the lazily-allocated
    /// color atlas texture grows from its placeholder to full size.
    pub(super) atlas_bgl: wgpu::BindGroupLayout,
    pub(super) atlas_sampler: wgpu::Sampler,
    pub atlas: GlyphAtlas,

    // -- Uploaded image textures, keyed by the caller's `ImageKey` --
    pub(super) image_sampler: wgpu::Sampler,
    pub(super) images: ImageTextures,
    // -- The texture of each received video, by its slot, copied at each paint --
    pub(super) videos: HashMap<Pos<VideoSlots>, VideoTexture>,
    /// Whether the frame being built drew a video, which the page times.
    pub(super) videos_drawn: VideosDrawn,

    // -- Per-layer batches --
    pub(super) cells: LayerBatches,
    pub(super) overlay: LayerBatches,
    pub(super) active_layer: Layer,

    // -- Ping-pong offscreen pair for the cells layer --
    // The format, the layout and the sampler serve `resize_offscreens` alone,
    // so they exist only where the wasm host has a surface to size.
    #[cfg(target_arch = "wasm32")]
    pub(super) offscreen_format: wgpu::TextureFormat,
    pub(super) offscreens: [OffscreenTarget; 2],
    pub(super) blit_bind_groups: [wgpu::BindGroup; 2],
    #[cfg(target_arch = "wasm32")]
    pub(super) blit_bgl: wgpu::BindGroupLayout,
    #[cfg(target_arch = "wasm32")]
    pub(super) blit_sampler: wgpu::Sampler,
    /// The offscreen that holds the latest valid CELLS pixels.
    /// After a Full/Scroll repaint, we render into the OTHER one and flip.
    pub(super) current_offscreen: Offscreen,

    // -- Viewport state --
    /// The logical size every push is written in. The projection maps it onto
    /// the whole buffer, which is where the density applies (`CANVAS-032`).
    pub(super) viewport: Size<Px<View>>,
    /// The buffer in device pixels, which an offscreen copy counts in.
    pub(super) physical: Size<Px<Texel>>,
    /// Device pixels per logical pixel, which a glyph is rasterized at.
    pub(super) density: Scale<Css, Device>,
}

/// One of the two ping-pong offscreens of the cells layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Offscreen {
    /// The first of the pair, which a resize makes current.
    First,
    /// The second of the pair.
    Second,
}

impl Offscreen {
    /// The other offscreen of the pair.
    fn other(self) -> Self {
        match self {
            Self::First => Self::Second,
            Self::Second => Self::First,
        }
    }
}

/// Whether the frame being built drew the picture of a received video.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VideosDrawn {
    /// No video this frame.
    #[default]
    None,
    /// At least one video this frame, so the page times its paint.
    Some,
}

/// The corners of an axis-aligned glyph quad, `[tl, tr, br, bl]`. `None`
/// for a quad with no area. The sums are made in view pixels, so each corner
/// rounds as the vertex buffer always read it.
fn quad_corners(quad: GlyphQuad) -> Option<[Point<Px<View>>; 4]> {
    let GlyphQuad {
        x,
        y,
        width,
        height,
        ..
    } = quad;
    if width <= Px::<View>::ZERO || height <= Px::<View>::ZERO {
        return None;
    }
    let (x1, y1) = (x + width, y + height);
    Some([
        Point::new(x, y),
        Point::new(x1, y),
        Point::new(x1, y1),
        Point::new(x, y1),
    ])
}

/// The four vertices of a glyph quad at `corners`, `[tl, tr, br, bl]`,
/// sampling the atlas box `uv` in the same order, tinted `color`.
fn glyph_vertices(
    corners: [Point<Px<View>>; 4],
    uv: UvBox,
    color: Option<Color>,
) -> [GlyphVertex; 4] {
    let [tl, tr, br, bl] = corners;
    let [uv_tl, uv_tr, uv_br, uv_bl] = uv.corners();
    [
        GlyphVertex::new(tl, uv_tl, color),
        GlyphVertex::new(tr, uv_tr, color),
        GlyphVertex::new(br, uv_br, color),
        GlyphVertex::new(bl, uv_bl, color),
    ]
}

impl QuadRenderer {
    /// One of the two ping-pong offscreens.
    fn offscreen(&self, which: Offscreen) -> &OffscreenTarget {
        let [first, second] = &self.offscreens;
        match which {
            Offscreen::First => first,
            Offscreen::Second => second,
        }
    }

    /// Resize the ping-pong offscreens to the buffer. Call it whenever the
    /// canvas size changes. Both offscreens get a fresh allocation and lose
    /// their content, so the next frame must use `ContentRepaint::Full`. Only
    /// the wasm host has a surface to size.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn resize_offscreens(&mut self, device: &wgpu::Device, size: SurfaceSize) {
        let physical = size.physical();
        self.offscreens = [
            OffscreenTarget::new(device, self.offscreen_format, physical, "cells_offscreen_a"),
            OffscreenTarget::new(device, self.offscreen_format, physical, "cells_offscreen_b"),
        ];
        self.blit_bind_groups = [
            make_blit_bg(
                device,
                &self.blit_bgl,
                &self.offscreens[0].view,
                &self.blit_sampler,
                "blit_bg_a",
            ),
            make_blit_bg(
                device,
                &self.blit_bgl,
                &self.offscreens[1].view,
                &self.blit_sampler,
                "blit_bg_b",
            ),
        ];
        self.current_offscreen = Offscreen::First;
    }

    /// Per-frame init: ticks the atlas and updates the cached viewport size.
    /// Does NOT touch per-layer CPU batches. Call `begin_layer` to clear and
    /// arm a layer for rebuild this frame. A layer nobody begins keeps its last
    /// uploaded GPU state, and the pass can redraw it from cache (idle frames).
    pub fn begin_frame(&mut self, size: SurfaceSize) {
        self.atlas.begin_frame();
        // Advance the eviction clock so "least recently drawn" means a frame
        // count and not an arbitrary order. An image the walk stops drawing is
        // the first to go when the VRAM budget binds.
        self.images.clock = self.images.clock.next();
        self.videos_drawn = VideosDrawn::None;
        // A video the page no longer holds frees its texture.
        #[cfg(target_arch = "wasm32")]
        self.videos.retain(|slot, _| crate::video::holds(*slot));
        self.viewport = size.view();
        self.physical = size.physical();
        self.density = size.density();
    }

    /// Device pixels per logical pixel for the frame being built.
    pub(crate) fn density(&self) -> Scale<Css, Device> {
        self.density
    }

    /// Mark `layer` as rebuilding this frame. That clears its CPU batch and
    /// sets it as the active push target. It also arms `upload_if_rebuilding`,
    /// so the next `flush_dirty_rect` transfers the new geometry to the GPU.
    pub fn begin_layer(&mut self, layer: Layer) {
        self.batches_mut(layer).begin_rebuild();
        self.active_layer = layer;
    }

    fn batches_mut(&mut self, layer: Layer) -> &mut LayerBatches {
        match layer {
            Layer::Content => &mut self.cells,
            Layer::Overlay => &mut self.overlay,
        }
    }

    fn active_batches_mut(&mut self) -> &mut LayerBatches {
        let l = self.active_layer;
        self.batches_mut(l)
    }

    // -- Quad geometry --------------------------------------------------------

    pub fn push_quad(&mut self, rect: Rect, color: Color) {
        if rect.width() <= 0.0 || rect.height() <= 0.0 {
            return;
        }
        let c = color.components;
        let x0 = rect.x0 as f32;
        let y0 = rect.y0 as f32;
        let x1 = rect.x1 as f32;
        let y1 = rect.y1 as f32;
        let b = self.active_batches_mut();
        let base = b.quad_vertices.len() as u32;
        b.quad_vertices.extend_from_slice(&[
            QuadVertex {
                pos: [x0, y0],
                color: c,
            },
            QuadVertex {
                pos: [x1, y0],
                color: c,
            },
            QuadVertex {
                pos: [x1, y1],
                color: c,
            },
            QuadVertex {
                pos: [x0, y1],
                color: c,
            },
        ]);
        b.quad_indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    pub fn push_line(&mut self, line: Line, color: Color, width: Px<View>) {
        let (x0, y0) = (line.p0.x as f32, line.p0.y as f32);
        let (x1, y1) = (line.p1.x as f32, line.p1.y as f32);
        let dx = x1 - x0;
        let dy = y1 - y0;
        let len = dx.hypot(dy);
        if len < 0.001 {
            return;
        }
        let hw = width.get() * 0.5;
        let nx = -dy / len * hw;
        let ny = dx / len * hw;
        let c = color.components;
        let b = self.active_batches_mut();
        let base = b.quad_vertices.len() as u32;
        b.quad_vertices.extend_from_slice(&[
            QuadVertex {
                pos: [x0 + nx, y0 + ny],
                color: c,
            },
            QuadVertex {
                pos: [x0 - nx, y0 - ny],
                color: c,
            },
            QuadVertex {
                pos: [x1 - nx, y1 - ny],
                color: c,
            },
            QuadVertex {
                pos: [x1 + nx, y1 + ny],
                color: c,
            },
        ]);
        b.quad_indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// Append a pre-tessellated triangle mesh to the active layer's quad batch.
    ///
    /// `vertices` are screen-space positions and `indices` reference them
    /// locally (0-based). This function rebases them onto the current batch.
    /// Used by `WgpuSurface::{fill_path, stroke_path}` after lyon
    /// tessellation. Path meshes share the solid-color quad pipeline (same
    /// `QuadVertex`, same `TriangleList` topology), so they need no pipeline of
    /// their own.
    pub fn push_mesh(&mut self, vertices: &[Point<Px<View>>], indices: &[u32], color: Color) {
        if vertices.is_empty() || indices.is_empty() {
            return;
        }
        let b = self.active_batches_mut();
        // A mesh that would take the batch past the buffer bound is dropped:
        // the base of its indices then always fits a `u32` (`CANVAS-109`).
        let vertex_bytes = Count::<Octets>::of(
            std::mem::size_of_val(b.quad_vertices.as_slice()).saturating_add(
                vertices
                    .len()
                    .saturating_mul(std::mem::size_of::<QuadVertex>()),
            ),
        );
        let index_bytes = Count::<Octets>::of(
            std::mem::size_of_val(b.quad_indices.as_slice())
                .saturating_add(std::mem::size_of_val(indices)),
        );
        if vertex_bytes > super::gpu::BUFFER_MAX_BYTES || index_bytes > super::gpu::BUFFER_MAX_BYTES
        {
            return;
        }
        let base = b.quad_vertices.len() as u32;
        b.quad_vertices
            .extend(vertices.iter().map(|&pos| QuadVertex::new(pos, color)));
        b.quad_indices
            .extend(indices.iter().map(|&i| base.saturating_add(i)));
    }

    // -- Glyph geometry -------------------------------------------------------
    pub(super) fn push_glyph(&mut self, quad: GlyphQuad, color: Color) {
        if let Some(corners) = quad_corners(quad) {
            self.push_glyph_quad(corners, quad.uv, color);
        }
    }

    /// Append a color-glyph quad (color emoji) to the active layer's color
    /// batch. Same geometry as `push_glyph`; the color pipeline samples the
    /// RGBA atlas and ignores the tint.
    pub(super) fn push_color_glyph(&mut self, quad: GlyphQuad) {
        if let Some(corners) = quad_corners(quad) {
            self.push_color_glyph_quad(corners, quad.uv);
        }
    }

    /// Append a coverage-mask glyph quad from four explicit corner positions
    /// (screen space, CCW from the top-left in glyph-local orientation), for a
    /// **rotated** glyph run. The caller has already mapped the quad corners
    /// through the run transform. The glyph bitmap therefore rotates with the
    /// text rather than staying upright (`toile-tools`). `corners` are
    /// `[tl, tr, br, bl]`, matching the corners of `uv` in that order.
    pub fn push_glyph_quad(&mut self, corners: [Point<Px<View>>; 4], uv: UvBox, color: Color) {
        let b = self.active_batches_mut();
        let base = b.glyph_vertices.len() as u32;
        b.glyph_vertices
            .extend_from_slice(&glyph_vertices(corners, uv, Some(color)));
        b.glyph_indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// Rotated-quad counterpart of `push_color_glyph` (color emoji): same corner
    /// convention as [`push_glyph_quad`]; the color pipeline ignores the tint.
    ///
    /// [`push_glyph_quad`]: Self::push_glyph_quad
    pub fn push_color_glyph_quad(&mut self, corners: [Point<Px<View>>; 4], uv: UvBox) {
        let b = self.active_batches_mut();
        let base = b.color_glyph_vertices.len() as u32;
        b.color_glyph_vertices
            .extend_from_slice(&glyph_vertices(corners, uv, None));
        b.color_glyph_indices.extend_from_slice(&[
            base,
            base + 1,
            base + 2,
            base,
            base + 2,
            base + 3,
        ]);
    }

    // -- Frame flush ----------------------------------------------------------

    /// Encode the three-pass dirty-rect rendering for this frame, as `plan` asks.
    ///
    /// `plan.content`:
    /// - `Full`   : clear the destination offscreen to `backdrop`, render the
    ///   freshly pushed cells geometry.
    /// - `Scroll` : `copy_texture_to_texture` from the current offscreen to
    ///   the other with the requested pixel offset, then render
    ///   the cells geometry over the exposed strip.
    /// - `Reuse`  : skip both. The pass re-blits the existing offscreen.
    ///   The orchestrator must NOT have called
    ///   `begin_layer(Layer::Content)` this frame.
    ///
    /// `plan.overlay`:
    /// - `Redraw` : upload the freshly pushed overlay geometry and re-issue
    ///   the draw call.
    /// - `Reuse`  : reuse the previously uploaded GPU buffer (idle frames).
    ///
    /// The blit pass always runs because the swapchain texture is a fresh,
    /// undefined-content surface each frame.
    pub fn flush_dirty_rect(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        swapchain_view: &wgpu::TextureView,
        plan: &crate::view::RepaintPlan<Px<Device>>,
    ) {
        let (cells, overlay) = (plan.content, plan.overlay);
        let backdrop = clear_color(plan.backdrop);
        // -- 0. Uniform + atlas + conditional batch uploads. ------------------
        let vp: [f32; 4] = [
            self.viewport.width.get(),
            self.viewport.height.get(),
            0.0,
            0.0,
        ];
        queue.write_buffer(&self.uniform_buf, 0, bytemuck::cast_slice(&vp));
        // Grow the lazily-allocated color atlas on the first color glyph and
        // rebuild its bind group over the new texture view.
        if self.atlas.ensure_color_atlas(device) {
            self.color_atlas_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("color_atlas_bg"),
                layout: &self.atlas_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&self.atlas.color_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.atlas_sampler),
                    },
                ],
            });
        }
        self.atlas.flush_uploads(queue);
        // Only uploads when this frame called the matching `begin_rebuild`.
        self.cells.upload_if_rebuilding(device, queue, "cells");
        if matches!(overlay, LayerRepaint::Redraw) {
            self.overlay.upload_if_rebuilding(device, queue, "overlay");
        }

        // -- 1. Cells layer: shift + render to the destination offscreen. -----
        let cells_dirty = !matches!(cells, ContentRepaint::Reuse);
        let dst_idx = if cells_dirty {
            self.current_offscreen.other()
        } else {
            self.current_offscreen
        };

        if let ContentRepaint::Scroll { dx, dy } = cells {
            let src = &self.offscreen(self.current_offscreen).texture;
            let dst = &self.offscreen(dst_idx).texture;
            copy_offscreen_with_offset(encoder, src, dst, self.physical, dx, dy);
        }

        if cells_dirty {
            let load_op = match cells {
                ContentRepaint::Full => wgpu::LoadOp::Clear(backdrop),
                ContentRepaint::Scroll { .. } => wgpu::LoadOp::Load,
                ContentRepaint::Reuse => wgpu::LoadOp::Load,
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("cells_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.offscreen(dst_idx).view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: load_op,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            let q_count = self.cells.drawn_quad_indices;
            let g_count = self.cells.drawn_glyph_indices;
            let cg_count = self.cells.drawn_color_glyph_indices;
            let has_images = !self.cells.drawn_image_runs.is_empty();
            let drawn = |n: Len<IndexSlots>| !n.is_zero();
            if drawn(q_count) || drawn(g_count) || drawn(cg_count) || has_images {
                pass.set_bind_group(0, &self.uniform_bg, &[]);
                if drawn(q_count) {
                    pass.set_pipeline(&self.quad_pipeline);
                    pass.set_vertex_buffer(0, self.cells.quad_vb.slice(..));
                    pass.set_index_buffer(self.cells.quad_ib.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..q_count.get(), 0, 0..1);
                }
                // Pictures sit between the shapes and the text, one draw per
                // run. That is a paint order, not a z-order. A shape the walk
                // drew after a picture still lands under it, the same way text
                // already lands over both. The board's real order is the
                // `paint-order rewrite` of `ambre-roadmap.md` E6.
                for run in &self.cells.drawn_image_runs {
                    // An entry evicted since the upload leaves its run undrawn
                    // rather than binding another picture's texture.
                    if let Some(bg) = self.bound(run.key) {
                        pass.set_pipeline(&self.image_pipeline);
                        pass.set_bind_group(1, bg, &[]);
                        pass.set_vertex_buffer(0, self.cells.image_vb.slice(..));
                        pass.set_index_buffer(
                            self.cells.image_ib.slice(..),
                            wgpu::IndexFormat::Uint32,
                        );
                        pass.draw_indexed(run.indices.start.get()..run.indices.end.get(), 0, 0..1);
                    }
                }
                if drawn(g_count) {
                    pass.set_pipeline(&self.glyph_pipeline);
                    pass.set_bind_group(1, &self.atlas_bind_group, &[]);
                    pass.set_vertex_buffer(0, self.cells.glyph_vb.slice(..));
                    pass.set_index_buffer(self.cells.glyph_ib.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..g_count.get(), 0, 0..1);
                }
                if drawn(cg_count) {
                    pass.set_pipeline(&self.color_glyph_pipeline);
                    pass.set_bind_group(1, &self.color_atlas_bind_group, &[]);
                    pass.set_vertex_buffer(0, self.cells.color_glyph_vb.slice(..));
                    pass.set_index_buffer(
                        self.cells.color_glyph_ib.slice(..),
                        wgpu::IndexFormat::Uint32,
                    );
                    pass.draw_indexed(0..cg_count.get(), 0, 0..1);
                }
            }
            self.current_offscreen = dst_idx;
        }

        // -- 2. Blit the persistent cells offscreen to the swapchain. ---------
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("blit_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: swapchain_view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(backdrop),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.blit_pipeline);
            let [first, second] = &self.blit_bind_groups;
            let blit = match self.current_offscreen {
                Offscreen::First => first,
                Offscreen::Second => second,
            };
            pass.set_bind_group(0, blit, &[]);
            pass.draw(0..3, 0..1);
        }

        // -- 3. Overlay layer: render on top of the swapchain. ----------------
        let overlay_q = self.overlay.drawn_quad_indices;
        let overlay_g = self.overlay.drawn_glyph_indices;
        let overlay_cg = self.overlay.drawn_color_glyph_indices;
        let overlay_img = !self.overlay.drawn_image_runs.is_empty();
        let drawn = |n: Len<IndexSlots>| !n.is_zero();
        if drawn(overlay_q) || drawn(overlay_g) || drawn(overlay_cg) || overlay_img {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("overlay_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: swapchain_view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_bind_group(0, &self.uniform_bg, &[]);
            // The quads pushed before the first picture paint under the pictures, and the
            // others over them, in the order of the calls.
            let under = self
                .overlay
                .drawn_quads_under_images
                .unwrap_or(overlay_q)
                .min(overlay_q);
            if drawn(under) {
                pass.set_pipeline(&self.quad_pipeline);
                pass.set_vertex_buffer(0, self.overlay.quad_vb.slice(..));
                pass.set_index_buffer(self.overlay.quad_ib.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..under.get(), 0, 0..1);
            }
            for run in &self.overlay.drawn_image_runs {
                if let Some(bg) = self.bound(run.key) {
                    pass.set_pipeline(&self.image_pipeline);
                    pass.set_bind_group(1, bg, &[]);
                    pass.set_vertex_buffer(0, self.overlay.image_vb.slice(..));
                    pass.set_index_buffer(
                        self.overlay.image_ib.slice(..),
                        wgpu::IndexFormat::Uint32,
                    );
                    pass.draw_indexed(run.indices.start.get()..run.indices.end.get(), 0, 0..1);
                }
            }
            if under < overlay_q {
                pass.set_pipeline(&self.quad_pipeline);
                pass.set_vertex_buffer(0, self.overlay.quad_vb.slice(..));
                pass.set_index_buffer(self.overlay.quad_ib.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(under.get()..overlay_q.get(), 0, 0..1);
            }
            if drawn(overlay_g) {
                pass.set_pipeline(&self.glyph_pipeline);
                pass.set_bind_group(1, &self.atlas_bind_group, &[]);
                pass.set_vertex_buffer(0, self.overlay.glyph_vb.slice(..));
                pass.set_index_buffer(self.overlay.glyph_ib.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..overlay_g.get(), 0, 0..1);
            }
            if drawn(overlay_cg) {
                pass.set_pipeline(&self.color_glyph_pipeline);
                pass.set_bind_group(1, &self.color_atlas_bind_group, &[]);
                pass.set_vertex_buffer(0, self.overlay.color_glyph_vb.slice(..));
                pass.set_index_buffer(
                    self.overlay.color_glyph_ib.slice(..),
                    wgpu::IndexFormat::Uint32,
                );
                pass.draw_indexed(0..overlay_cg.get(), 0, 0..1);
            }
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "renderer_image_cache_tests.rs"]
mod image_cache_tests;

/// The unit tests of this module.
#[cfg(test)]
#[path = "renderer_image_run_tests.rs"]
mod image_run_tests;
