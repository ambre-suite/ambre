use super::*;
use ambre_core::{Image, Px, Size};

fn size(width: u32, height: u32) -> Size<Px<Image>> {
    Size::new(Px::new(width), Px::new(height))
}

fn chain_of(px: Vec<u8>, width: u32, height: u32) -> Vec<MipLevel> {
    build_chain(&Payload::new(px), size(width, height))
}

/// The chain descends to 1x1 and every step halves (`CANVAS-065`). Without
/// the full descent a picture zoomed far out samples the smallest level it
/// has, which is the crawl the chain exists to remove.
#[test]
fn the_chain_halves_down_to_one_texel() {
    let px = vec![128u8; 8 * 8 * 4];
    let chain = chain_of(px, 8, 8);
    let dims: Vec<(u32, u32)> = chain
        .iter()
        .map(|l| (l.size.width.get(), l.size.height.get()))
        .collect();
    assert_eq!(dims, vec![(4, 4), (2, 2), (1, 1)]);
    // The chain omits level 0, so it holds one level less than wgpu counts.
    assert_eq!(chain.len() as u32 + 1, level_count(size(8, 8)).get());
}

/// A picture is sampled through its chain: linear inside a level and
/// between two (`CANVAS-065`).
///
/// A `Nearest` mipmap filter steps visibly between levels, and a sampler
/// with no minifying filter reads the full-size texels alone.
#[test]
fn a_picture_is_sampled_trilinearly() {
    let s = sampler();
    assert_eq!(s.min_filter, wgpu::FilterMode::Linear);
    assert_eq!(s.mag_filter, wgpu::FilterMode::Linear);
    assert_eq!(s.mipmap_filter, wgpu::MipmapFilterMode::Linear);
    assert!(s.lod_max_clamp >= 32.0, "every level stays reachable");
    assert_eq!(s.address_mode_u, wgpu::AddressMode::ClampToEdge);
    assert_eq!(s.address_mode_v, wgpu::AddressMode::ClampToEdge);
}

/// A non-square image keeps halving on the axis that still can
/// (`CANVAS-065`). A chain that stopped at the first axis to reach 1 would
/// leave the long axis aliasing.
#[test]
fn a_flat_image_keeps_halving_its_long_axis() {
    let px = vec![0u8; 8 * 2 * 4];
    let chain = chain_of(px, 8, 2);
    let dims: Vec<(u32, u32)> = chain
        .iter()
        .map(|l| (l.size.width.get(), l.size.height.get()))
        .collect();
    assert_eq!(dims, vec![(4, 1), (2, 1), (1, 1)]);
    assert_eq!(chain.len() as u32 + 1, level_count(size(8, 2)).get());
}

/// A reduced texel is the mean of the four it replaces, per channel. This is
/// the whole point of the chain: a checkerboard must become its average
/// grey rather than one of its two colours. A nearest reduction, or no
/// chain at all, leaves one of the two colours on screen.
#[test]
fn a_reduced_texel_is_the_mean_of_its_block() {
    // 2x2: black, white, white, black, fully opaque.
    let px: Vec<u8> = vec![
        0, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0, 0, 0, 255,
    ];
    let chain = chain_of(px, 2, 2);
    assert_eq!(chain.len(), 1);
    assert_eq!(chain[0].pixels.as_bytes(), [128, 128, 128, 255]);
}

/// An odd dimension carries its last row rather than reading past it
/// (`CANVAS-065`). The reduction clamps, so a 3-wide image yields a 1-wide
/// level made of real texels and no out-of-bounds index.
#[test]
fn an_odd_dimension_clamps_instead_of_overrunning() {
    let px = vec![200u8; 3 * 4];
    let chain = chain_of(px, 3, 1);
    let dims: Vec<(u32, u32)> = chain
        .iter()
        .map(|l| (l.size.width.get(), l.size.height.get()))
        .collect();
    assert_eq!(dims, vec![(1, 1)]);
    assert_eq!(chain[0].pixels.as_bytes(), [200, 200, 200, 200]);
}

/// A source shorter than its declared size yields no chain. The upload path
/// therefore declines it instead of building levels out of whatever follows
/// in memory.
#[test]
fn a_malformed_source_yields_no_levels() {
    assert!(chain_of(vec![0, 1, 2], 2, 2).is_empty());
    assert!(chain_of(Vec::new(), 0, 0).is_empty());
}

/// A 1x1 image has one level and nothing below it, so the chain is empty and
/// the sampler falls back to level 0.
#[test]
fn a_single_texel_image_has_no_chain() {
    assert_eq!(level_count(size(1, 1)).get(), 1);
    assert!(chain_of(vec![1, 2, 3, 4], 1, 1).is_empty());
}
