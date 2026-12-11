//! The small GPU steps the renderer repeats. Each makes a clear colour, grows
//! a buffer to fit, binds a blit, or copies the offscreen by an offset.

use ambre_core::{Count, Device, Octets, Px, Size, Texel};
use ambre_draw::Color;

// ============================================================================
// Helpers
// ============================================================================

/// The clear colour of a pass, in the same components a vertex carries, so a
/// cleared pixel and a filled one agree (`CANVAS-060`).
pub(super) fn clear_color(c: Color) -> wgpu::Color {
    // peniko::AlphaColor<Srgb> stores [r, g, b, a] as f32 0..=1.
    let [r, g, b, a] = c.components.map(f64::from);
    wgpu::Color { r, g, b, a }
}

/// Recreate `buf` if `needed_bytes` exceeds its current size.
/// Allocates at 2x the needed size to amortize future resizes.
pub(super) fn grow_buffer_if_needed(
    device: &wgpu::Device,
    buf: &mut wgpu::Buffer,
    needed_bytes: Count<Octets>,
    usage: wgpu::BufferUsages,
    name: &'static str,
    label_prefix: &str,
) {
    if needed_bytes.get() > buf.size() {
        let new_size = needed_bytes.plus(needed_bytes).get().next_power_of_two();
        *buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(&format!("{label_prefix}_{name}")),
            size: new_size,
            usage,
            mapped_at_creation: false,
        });
    }
}

pub(super) fn make_blit_bg(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    view: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
    label: &str,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

/// Encode a `copy_texture_to_texture` that shifts `src` by `(dx, dy)`
/// pixels into `dst`. Negative deltas shift content left/up; positive shift
/// right/down. The strip exposed by the shift is *not* cleared -- the caller
/// must render fresh geometry over it in the subsequent cells pass.
///
/// WebGL2 forbids same-texture src/dst, hence the ping-pong pair: `src` and
/// `dst` must be distinct GPU textures.
pub(super) fn copy_offscreen_with_offset(
    encoder: &mut wgpu::CommandEncoder,
    src: &wgpu::Texture,
    dst: &wgpu::Texture,
    size: Size<Px<Texel>>,
    dx: Px<Device>,
    dy: Px<Device>,
) {
    // wgpu takes the bare edges.
    let (width, height) = (size.width.get(), size.height.get());
    // Compute the overlapping region: source rect that has a valid mapping
    // into the destination. Out-of-range deltas leave nothing to copy.
    let dx_abs = dx.unsigned_abs();
    let dy_abs = dy.unsigned_abs();
    if dx_abs >= width || dy_abs >= height {
        return;
    }
    let copy_w = width - dx_abs;
    let copy_h = height - dy_abs;

    let (src_x, dst_x) = if dx >= Px::<Device>::ZERO {
        // Content shifts right: take src starting at x=0, place at dst x=dx.
        (0u32, dx_abs)
    } else {
        // Content shifts left: take src starting at x=dx_abs, place at dst x=0.
        (dx_abs, 0u32)
    };
    let (src_y, dst_y) = if dy >= Px::<Device>::ZERO {
        (0u32, dy_abs)
    } else {
        (dy_abs, 0u32)
    };

    encoder.copy_texture_to_texture(
        wgpu::TexelCopyTextureInfo {
            texture: src,
            mip_level: 0,
            origin: wgpu::Origin3d {
                x: src_x,
                y: src_y,
                z: 0,
            },
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyTextureInfo {
            texture: dst,
            mip_level: 0,
            origin: wgpu::Origin3d {
                x: dst_x,
                y: dst_y,
                z: 0,
            },
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::Extent3d {
            width: copy_w,
            height: copy_h,
            depth_or_array_layers: 1,
        },
    );
}
