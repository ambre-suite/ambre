//! The pictures and the videos the renderer draws. A picture is uploaded
//! once and held under a VRAM budget, which evicts the least recently drawn.
//! A video is copied into a texture of its own on each paint.

use super::renderer::{QuadRenderer, VideosDrawn};
use super::*;
use ambre_core::index::{Len, Pos};
use ambre_core::{Count, Octets, Point, Seq, SeqKind};
use ambre_core::{Image, Px, Size, View};
use ambre_draw::ImageSource;
use std::collections::HashMap;

/// How much VRAM the uploaded pictures may hold together, mip chains included.
///
/// The wgpu row of `ambre-spec-budgets.md section 6` caps textures and buffers
/// at 20 MB, and the two glyph atlases already claim up to 20. Pictures
/// therefore carry their own ceiling rather than sharing an unstated remainder.
/// At four bytes a texel a full budget is roughly six 1024x1024 photographs, and
/// the chain adds a third to each.
pub(super) const IMAGE_VRAM_BUDGET: Count<Octets> = Count::<Octets>::new(24 * 1024 * 1024);

/// One cached picture: what a draw binds, and what holding it costs.
pub(super) struct CacheEntry<T> {
    pub(super) payload: T,
    pub(super) bytes: Count<Octets>,
    /// The size of the upload. A key reused at a different size is content that
    /// changed behind its identity, so the cache replaces the entry rather than
    /// stretching it (`ImageSource::key`).
    pub(super) size: Size<Px<Image>>,
    /// The frame of the last draw that bound it, for eviction.
    pub(super) last_used: Seq<ImageFrames>,
}

/// The frames the picture cache ages its entries by: the clock each frame
/// steps, and the frame an entry was last drawn on.
pub(super) enum ImageFrames {}

impl SeqKind for ImageFrames {
    type IssueRight = ();
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ImageFrame");
}

/// The uploaded pictures, bounded by `IMAGE_VRAM_BUDGET` and evicted
/// least-recently-drawn first.
///
/// This is a *texture* cache, not the decoded-pixel cache `CANVAS-007` calls
/// for: that one is CPU-side, shared across applications, and still unbuilt.
/// The two are not interchangeable -- pixels feed an upload, and what is bound
/// per draw is what lives here.
///
/// It is generic over what it holds, so a test can drive its policy on the host
/// tier. That policy is what counts as a hit, and what the cache drops when the
/// budget binds. The host tier has no GPU adapter to mint a bind group
/// (`ambre-spec-testing.md section 2`).
pub(super) struct ImageCache<T> {
    pub(super) map: HashMap<ImageKey, CacheEntry<T>>,
    pub(super) bytes: Count<Octets>,
    budget: Count<Octets>,
    /// Monotonic per-frame counter, stamped onto an entry at each draw.
    pub(super) clock: Seq<ImageFrames>,
}

impl<T> ImageCache<T> {
    pub(super) fn new(budget: Count<Octets>) -> Self {
        Self {
            map: HashMap::new(),
            bytes: Count::<Octets>::new(0),
            budget,
            clock: Seq::ZERO,
        }
    }

    /// The payload for `key`, if these exact pixels are already resident. Stamps
    /// the entry so eviction sees it as recently used.
    pub(super) fn get(&mut self, key: ImageKey, size: Size<Px<Image>>) -> Option<&T> {
        let clock = self.clock;
        let entry = self.map.get_mut(&key)?;
        if entry.size != size {
            return None;
        }
        entry.last_used = clock;
        Some(&entry.payload)
    }

    /// The payload for a run the encoder is writing. Unlike `get` this asks no
    /// question about size. The walk recorded the run against the entry as
    /// uploaded, and an entry evicted in between simply is not there.
    pub(super) fn bound(&self, key: ImageKey) -> Option<&T> {
        self.map.get(&key).map(|e| &e.payload)
    }

    /// Insert an upload, evicting the least recently drawn entries until the
    /// budget holds again. The cache stores an image larger than the whole
    /// budget anyway. Refusing it would paint nothing at all, and the next
    /// insert evicts it.
    pub(super) fn insert(&mut self, key: ImageKey, entry: CacheEntry<T>) {
        if let Some(old) = self.map.remove(&key) {
            self.bytes = self.bytes.minus(old.bytes);
        }
        self.bytes = self.bytes.plus(entry.bytes);
        self.map.insert(key, entry);
        while self.bytes > self.budget && self.map.len() > 1 {
            let victim = self
                .map
                .iter()
                .min_by_key(|(_, v)| v.last_used)
                .map(|(k, _)| *k);
            match victim {
                Some(k) => {
                    if let Some(v) = self.map.remove(&k) {
                        self.bytes = self.bytes.minus(v.bytes);
                    }
                }
                None => break,
            }
        }
    }
}

pub(super) type ImageTextures = ImageCache<wgpu::BindGroup>;

/// The texture of one received video, as large as the largest picture of its tile within the
/// budget (`CALL-015`, `CALL-178`).
pub(super) struct VideoTexture {
    /// The texture a paint copies the picture into. Only the copy reads it.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        expect(dead_code, reason = "a host holds no video")
    )]
    texture: wgpu::Texture,
    /// What the image pipeline binds to draw it.
    bind_group: wgpu::BindGroup,
    /// The size of the texture. A picture that fits in it lands in its top-left corner.
    #[cfg_attr(
        not(target_arch = "wasm32"),
        expect(dead_code, reason = "a host holds no video")
    )]
    size: Size<Px<Image>>,
}

/// Record one quad's index range against the texture it needs bound.
///
/// The run in flight grows when it already binds this texture and the new range
/// continues it. Anything else opens a run. That is what makes ten copies of one
/// picture a single draw, while keeping two different pictures in the order the
/// walk drew them. A merge that ignored order would let the later picture land
/// under the earlier one.
pub(super) fn extend_runs(runs: &mut Vec<ImageRun>, key: Binding, indices: Span<IndexSlots>) {
    match runs.last_mut() {
        Some(run) if run.key == key && run.indices.end == indices.start => {
            run.indices.end = indices.end;
        }
        _ => runs.push(ImageRun { key, indices }),
    }
}

impl QuadRenderer {
    // -- Images ---------------------------------------------------------------

    /// Append one textured quad for `image`, uploading its texture the first
    /// time this key arrives (`CANVAS-065`).
    ///
    /// `corners` are `[tl, tr, br, bl]` in screen space, already mapped through
    /// the active transform. A rotated element therefore rotates its picture
    /// with it, rather than stretching an upright one into the box. `uv` is the
    /// part of the texture they sample.
    ///
    /// A source whose buffer is shorter than its declared size draws nothing.
    /// The caller decoded it, so a short buffer is the caller's bug. Uploading
    /// whatever follows in memory would put arbitrary bytes on screen.
    pub fn push_image(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        image: &ImageSource<'_>,
        corners: [Point<Px<View>>; 4],
        uv: UvBox,
    ) {
        if image.size.width == Px::ZERO || image.size.height == Px::ZERO {
            return;
        }
        if self.images.get(image.key, image.size).is_none() {
            let Some(uploaded) = self.upload_image(device, queue, image) else {
                return;
            };
            self.images.insert(image.key, uploaded);
        }
        self.push_textured(Binding::Picture(image.key), corners, uv);
    }

    /// Whether the frame being built drew a video.
    pub fn videos_drawn(&self) -> VideosDrawn {
        self.videos_drawn
    }

    /// Copy the current picture of `element`, the video of `slot`, into the texture of the slot,
    /// then append one textured quad for it (`CALL-015`). The copy runs inside the device, so no
    /// picture crosses WebAssembly memory.
    ///
    /// A peer sets the size of what it sends. A picture past the side of the device or past the
    /// budget draws nothing. The texture of a tile only grows, within the budget. So a size that
    /// changes each frame makes no texture each frame (`CALL-178`, audit `W716`).
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn push_video(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        slot: Pos<VideoSlots>,
        picture: (&web_sys::HtmlVideoElement, Size<Px<Image>>),
        corners: [Point<Px<View>>; 4],
        uv: UvBox,
    ) {
        let (element, size) = picture;
        if !crate::video::fits(size, device.limits().max_texture_dimension_2d) {
            return;
        }
        // Every resource call of the picture runs in these scopes, the making of its texture
        // and its bind group as well as the copy. A refused one costs this picture alone, and
        // the default handler of wgpu never sees it: under WebGL2 it would panic the page.
        let out_of_memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let held = self.videos.get(&slot).map(|v| v.size);
        let texture_size = crate::video::texture_for(held, size);
        if held != Some(texture_size) {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("video_texture"),
                size: wgpu::Extent3d {
                    width: texture_size.width.get(),
                    height: texture_size.height.get(),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                // WebGPU copies an external picture into a texture it may render to alone.
                usage: wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_DST
                    | wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("video_bg"),
                layout: &self.atlas_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.image_sampler),
                    },
                ],
            });
            self.videos.insert(
                slot,
                VideoTexture {
                    texture,
                    bind_group,
                    size: texture_size,
                },
            );
        }
        let Some(video) = self.videos.get(&slot) else {
            drop(validation.pop());
            drop(out_of_memory.pop());
            return;
        };
        // The browser decodes a remote video on a thread of its own. Its picture changes size
        // whenever the sender or the SFU changes its layer. The copy reads the size of the
        // element a second time, and it may already name the next picture. Validation then
        // refuses the copy, and the scope takes that error, so this frame draws the texture
        // without the picture. The next frame reads the new size.
        queue.copy_external_image_to_texture(
            &wgpu::CopyExternalImageSourceInfo {
                source: wgpu::ExternalImageSource::HTMLVideoElement(element.clone()),
                origin: wgpu::Origin2d::ZERO,
                flip_y: false,
            },
            wgpu::CopyExternalImageDestInfo {
                texture: &video.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
                color_space: wgpu::PredefinedColorSpace::Srgb,
                premultiplied_alpha: false,
            },
            wgpu::Extent3d {
                width: size.width.get(),
                height: size.height.get(),
                depth_or_array_layers: 1,
            },
        );
        // The pops take effect at once. A refused call only skips one picture, so the page
        // never reads the error back.
        drop(validation.pop());
        drop(out_of_memory.pop());
        self.videos_drawn = VideosDrawn::Some;
        let uv = crate::video::within(uv, size, texture_size);
        self.push_textured(Binding::Video(slot), corners, uv);
    }

    /// The bind group a run of the image batch draws with, while its texture is resident.
    pub(super) fn bound(&self, binding: Binding) -> Option<&wgpu::BindGroup> {
        match binding {
            Binding::Picture(key) => self.images.bound(key),
            Binding::Video(slot) => self.videos.get(&slot).map(|v| &v.bind_group),
        }
    }

    /// Append one textured quad at `corners`, drawn with the part `uv` of the texture `key`
    /// binds.
    fn push_textured(&mut self, key: Binding, corners: [Point<Px<View>>; 4], uv: UvBox) {
        let b = match self.active_layer {
            Layer::Content => &mut self.cells,
            Layer::Overlay => {
                // The quads pushed so far paint under the pictures, and the
                // later ones over them.
                let quads = indices_len(&self.overlay.quad_indices);
                self.overlay.strata.cover_pictures_from(quads);
                &mut self.overlay
            }
        };
        let base = b.image_vertices.len() as u32;
        for (pos, uv) in corners.into_iter().zip(uv.corners()) {
            b.image_vertices.push(ImageVertex::new(pos, uv));
        }
        let quad = [base, base + 1, base + 2, base, base + 2, base + 3];
        let indices = Span::from_len(
            Pos::ZERO + indices_len(&b.image_indices),
            indices_len(&quad),
        );
        b.image_indices.extend_from_slice(&quad);
        if b.strata.runs_before() == Len::of(b.image_runs.len()) {
            b.image_runs.push(ImageRun { key, indices });
        } else {
            extend_runs(&mut b.image_runs, key, indices);
        }
    }

    /// Upload one picture and its CPU-built mip chain, and mint the bind group
    /// the image pipeline binds per run. `None` when the buffer is shorter than
    /// the declared size, which uploads nothing.
    fn upload_image(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        image: &ImageSource<'_>,
    ) -> Option<CacheEntry<wgpu::BindGroup>> {
        let level0 = mipmap::level0_size(image.size);
        let level0_pixels = image
            .pixels
            .as_bytes()
            .get(..level0.saturating_len().to_usize())?;
        let chain = mipmap::build_chain(image.pixels, image.size);
        let levels = mipmap::level_count(image.size);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("image_texture"),
            size: wgpu::Extent3d {
                width: image.size.width.get(),
                height: image.size.height.get(),
                depth_or_array_layers: 1,
            },
            mip_level_count: levels.get(),
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let write = |level: u32, pixels: &[u8], w: u32, h: u32| {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: level,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * 4),
                    rows_per_image: Some(h),
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
        };
        write(
            0,
            level0_pixels,
            image.size.width.get(),
            image.size.height.get(),
        );
        let mut bytes = level0;
        for (i, level) in chain.iter().enumerate() {
            write(
                i as u32 + 1,
                level.pixels.as_bytes(),
                level.size.width.get(),
                level.size.height.get(),
            );
            bytes = bytes.plus(level.pixels.len());
        }
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("image_bg"),
            layout: &self.atlas_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.image_sampler),
                },
            ],
        });
        Some(CacheEntry {
            payload: bind_group,
            bytes,
            size: image.size,
            last_used: self.images.clock,
        })
    }
}
