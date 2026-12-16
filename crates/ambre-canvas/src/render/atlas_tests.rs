use super::*;

/// The upload of `bytes` into a `w` by `h` box at `(x, y)`.
fn upload(x: u32, y: u32, w: u32, h: u32, bytes: Vec<u8>) -> Upload {
    Upload {
        rect: TexelRect {
            x: Px::new(x),
            y: Px::new(y),
            size: Size::new(Px::new(w), Px::new(h)),
        },
        bytes,
    }
}

/// A square mask glyph of side `side`, filled with `fill`.
fn mask(side: u32, fill: u8) -> Raster {
    Raster {
        size: Size::new(Px::new(side), Px::new(side)),
        left: Px::new(1),
        top: Px::new(2),
        atlas: AtlasKind::Mask,
        data: vec![fill; (side * side) as usize],
    }
}

fn key(glyph: u16) -> GlyphKey {
    GlyphKey::new(
        FontId::of_blob(7),
        GlyphId::new(glyph),
        Px::<GlyphRaster>::new(16.0),
    )
}

/// The pixel origin of a slot in an atlas of side `size`.
fn origin(slot: AtlasSlot, size: u32) -> (u32, u32) {
    let at = |uv: f32| (uv * size as f32).round() as u32;
    (at(slot.uv.min.x.get()), at(slot.uv.min.y.get()))
}

/// Rasterize the glyph `ch` of a shipped face at `size` device pixels.
/// A hinted outline puts its horizontal edges on pixel rows
/// (`CANVAS-099`). The H of the body face has a flat top and a flat foot.
/// The first and the last row of each stem are then as dark as its middle.
/// Unhinted at 11 pt, the cap height falls inside a row, and the top row
/// of each stem is half as dark.
#[test]
fn a_hinted_glyph_puts_its_horizontal_edges_on_pixel_rows() {
    // 11 pt at densities 1, 1.25 and 2, in device pixels.
    for size in [14.667, 18.333, 29.333] {
        let h = raster_of("NotoSans-Regular.ttf", 'H', size);
        let (w, rows) = (h.size.width.get() as usize, h.size.height.get() as usize);
        let at = |x: usize, y: usize| u32::from(h.data[y * w + x]);
        let middle = rows / 4;
        let stem = (0..w).max_by_key(|&x| at(x, middle)).expect("a stem");
        let solid = at(stem, middle);
        for (row, name) in [(0, "top"), (rows - 1, "foot")] {
            assert!(
                at(stem, row) * 10 >= solid * 9,
                "{name} row {} against {solid} at {size}",
                at(stem, row)
            );
        }
    }
}

fn raster_of(file: &str, ch: char, size: f32) -> Raster {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../ambre-app/fonts/");
    let bytes = std::fs::read(format!("{dir}{file}")).expect("a shipped face");
    let font = swash::FontRef::from_index(&bytes, 0).expect("a parsable face");
    let glyph = GlyphId::new(font.charmap().map(ch));
    let mut scale_cx = swash::scale::ScaleContext::new();
    rasterize(
        &mut scale_cx,
        font,
        Px::<GlyphRaster>::new(size),
        &[],
        glyph,
    )
    .expect("a raster")
}

/// A glyph rasterized for a density of 2 has twice the texels of the
/// logical one (`CANVAS-033`).
///
/// A raster at the logical size, stretched over a dense screen, would
/// draw blurred.
#[test]
fn a_dense_raster_has_the_physical_resolution() {
    let logical = raster_of("NotoSans-Regular.ttf", 'H', 14.0);
    let dense = raster_of("NotoSans-Regular.ttf", 'H', 28.0);
    let (lw, lh) = (logical.size.width.get(), logical.size.height.get());
    let (dw, dh) = (dense.size.width.get(), dense.size.height.get());
    assert!(lh > 0 && logical.atlas == AtlasKind::Mask);
    assert!(dh.abs_diff(2 * lh) <= 1, "{dh} vs {lh}");
    assert!(dw.abs_diff(2 * lw) <= 1, "{dw} vs {lw}");
}

/// A glyph past the raster cap is rasterized at the cap, and its slot
/// carries the ratio to draw it at. Swash never allocates a mask of the
/// size asked, and a size that is not finite gives no glyph (`CANVAS-087`).
#[test]
fn a_glyph_past_the_raster_cap_is_made_at_the_cap_and_drawn_scaled() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../ambre-app/fonts/");
    let bytes = std::fs::read(format!("{dir}NotoSans-Regular.ttf")).expect("a shipped face");
    let font = swash::FontRef::from_index(&bytes, 0).expect("a parsable face");
    let glyph = GlyphId::new(font.charmap().map('H'));
    let mut scale_cx = swash::scale::ScaleContext::new();
    let mut cache = GlyphCache::new(ATLAS_SIZE);
    cache.begin_frame();
    let mut slot_at = |size: f32| {
        glyph_slot(
            &mut cache,
            &mut scale_cx,
            FontId::of_blob(7),
            || Some(font),
            Px::<GlyphRaster>::new(size),
            &[],
            glyph,
        )
    };
    let at_cap = slot_at(RASTER_CAP.get()).expect("a glyph at the cap");
    assert_eq!(at_cap.texel_scale, 1.0);
    for size in [ATLAS_SIZE.get() as f32 + 1.0, 1.0e6] {
        let past = slot_at(size).expect("a glyph past the cap");
        assert_eq!(past.size, at_cap.size, "{size}");
        assert_eq!(past.uv.min, at_cap.uv.min, "one bitmap, {size}");
        assert_eq!(past.texel_scale, size / RASTER_CAP.get(), "{size}");
    }
    assert!(slot_at(f32::INFINITY).is_none());
    assert!(slot_at(f32::NAN).is_none());
    let past = Px::<GlyphRaster>::new(RASTER_CAP.get() + 1.0);
    assert!(rasterize(&mut scale_cx, font, past, &[], glyph).is_none());
}

/// An emoji rasterizes to colour and a letter to a mask, which is what
/// routes each to its own atlas (`CANVAS-019`).
#[test]
fn an_emoji_rasterizes_to_colour_and_a_letter_to_a_mask() {
    let emoji = raster_of("NotoColorEmoji.ttf", '\u{1F44D}', 28.0);
    let texels = |r: &Raster| (r.size.width.get() * r.size.height.get()) as usize;
    assert!(emoji.atlas == AtlasKind::Color && emoji.size.height.get() > 0);
    assert_eq!(emoji.data.len(), texels(&emoji) * 4, "RGBA");
    let letter = raster_of("NotoSans-Regular.ttf", 'a', 28.0);
    assert_eq!(letter.data.len(), texels(&letter), "R8");
}

/// A glyph goes right of the last one, with one pixel of padding. When
/// the row is full, a shelf opens below the row's tallest glyph. A glyph
/// taller than what is left does not fit.
#[test]
fn a_shelf_opens_below_when_a_row_is_full() {
    let mut packer = ShelfPacker::new(Px::new(10));
    let mut allocate = |w: u32, h: u32| {
        packer
            .allocate(Size::new(Px::new(w), Px::new(h)))
            .map(|at| (at.x.get(), at.y.get()))
    };
    assert_eq!(allocate(4, 3), Some((0, 0)));
    assert_eq!(allocate(4, 2), Some((5, 0)));
    assert_eq!(allocate(4, 5), Some((0, 4)));
    assert_eq!(allocate(3, 7), None);
    packer.reset();
    assert_eq!(
        packer.allocate(Size::new(Px::new(4), Px::new(3))),
        Some(Point::new(Px::ZERO, Px::ZERO))
    );
}

/// A packed glyph is found again with the slot it was given. Its bitmap
/// is queued once, and the queue empties when the uploads are taken.
#[test]
fn a_packed_glyph_is_found_and_uploaded_once() {
    let mut cache = GlyphCache::new(Px::new(64));
    cache.begin_frame();
    let slot = cache.insert(key(1), mask(4, 9)).expect("the glyph fits");
    assert_eq!(slot.size, Size::new(Px::new(4), Px::new(4)));
    assert_eq!(
        (slot.bearing_left, slot.bearing_top),
        (Px::new(1), Px::new(2))
    );
    let quarter = Px::<Uv>::new(4.0 / 64.0);
    assert_eq!(slot.uv.max, Point::new(quarter, quarter));
    let again = cache.lookup(&key(1)).expect("the glyph is cached");
    assert_eq!(again.uv, slot.uv);
    assert!(cache.lookup(&key(2)).is_none());
    let (masks, colors) = cache.take_uploads();
    assert_eq!(masks, vec![upload(0, 0, 4, 4, vec![9; 16])]);
    assert!(colors.is_empty());
    assert_eq!(cache.take_uploads(), (Vec::new(), Vec::new()));
}

/// A full atlas drops the glyph for this frame and moves nothing. The
/// next frame repacks the glyphs drawn lately, the most recent first, and
/// drops the ones not drawn for more than two frames (`CANVAS-021`).
#[test]
fn an_overflow_repacks_the_hot_glyphs_at_the_next_frame() {
    let mut cache = GlyphCache::new(Px::new(16));
    cache.begin_frame();
    cache.insert(key(1), mask(4, 1)).expect("cold fits");
    for _ in 0..3 {
        cache.begin_frame();
    }
    cache.insert(key(2), mask(4, 2)).expect("warm fits");
    cache.begin_frame();
    let hot = cache.insert(key(3), mask(4, 3)).expect("hot fits");
    cache.take_uploads();

    assert!(
        cache.insert(key(4), mask(16, 4)).is_none(),
        "the atlas is full"
    );
    // Drawn again this frame: the hot glyph keeps its place until the next.
    let unmoved = cache.lookup(&key(3)).expect("still cached");
    assert_eq!(unmoved.uv.min, hot.uv.min, "nothing moves mid-frame");
    assert_eq!(cache.take_uploads(), (Vec::new(), Vec::new()));

    cache.begin_frame();
    assert!(cache.lookup(&key(1)).is_none(), "the cold glyph is dropped");
    let hot = cache.lookup(&key(3)).expect("the hot glyph survives");
    let warm = cache.lookup(&key(2)).expect("the warm glyph survives");
    assert_eq!(origin(hot, 16), (0, 0), "the most recent goes first");
    assert_eq!(origin(warm, 16), (5, 0));
    let (masks, _) = cache.take_uploads();
    let bytes: Vec<u8> = masks.iter().map(|upload| upload.bytes[0]).collect();
    assert_eq!(bytes, [3, 2], "both are uploaded again, from their bitmaps");
    assert_eq!(cache.size, Px::new(16), "the atlas repacks and never grows");
}

/// Covers `CANVAS-054`: a glyph that survives a repack draws what it drew.
/// Its bitmap, size and bearings are the ones it was rasterized with.
#[test]
fn a_repack_moves_a_surviving_glyph_and_changes_nothing_it_draws() {
    let mut cache = GlyphCache::new(Px::new(16));
    cache.begin_frame();
    cache.insert(key(1), mask(4, 1)).expect("cold fits");
    cache.begin_frame();
    cache.begin_frame();
    cache.begin_frame();
    let mut glyph = mask(5, 0);
    glyph.data = (0..25).collect();
    let before = cache.insert(key(2), glyph).expect("hot fits");
    cache.take_uploads();
    assert!(
        cache.insert(key(3), mask(16, 3)).is_none(),
        "the atlas is full"
    );
    cache.begin_frame();
    let after = cache.lookup(&key(2)).expect("the hot glyph survives");
    assert_ne!(after.uv.min, before.uv.min, "the repack moved it");
    let size = |s: AtlasSlot| (s.size, s.bearing_left, s.bearing_top);
    assert_eq!(size(after), size(before));
    let (masks, _) = cache.take_uploads();
    let (x, y) = origin(after, 16);
    let expected: Vec<u8> = (0..25).collect();
    assert_eq!(
        masks,
        vec![upload(x, y, 5, 5, expected)],
        "its own bitmap, at its new place"
    );
}

/// Covers `CANVAS-020`: a session drawing no colour glyph never asks for
/// the full colour atlas. The first colour glyph asks for it once.
#[test]
fn the_color_atlas_is_grown_only_for_a_color_glyph() {
    let mut cache = GlyphCache::new(Px::new(64));
    for glyph in 0..20 {
        cache.begin_frame();
        cache.insert(key(glyph), mask(4, 1));
    }
    assert!(!cache.color_atlas_due(), "no colour glyph, no colour atlas");
    let emoji = Raster {
        atlas: AtlasKind::Color,
        data: vec![5; 4 * 4 * 4],
        ..mask(4, 0)
    };
    assert!(cache.insert(key(99), emoji).is_none());
    assert!(
        cache.color_atlas_due(),
        "the first colour glyph asks for it"
    );
    cache.color_ready = true;
    assert!(!cache.color_atlas_due(), "grown once");
}

/// An invisible glyph takes no space and queues nothing, and a
/// compaction keeps it.
#[test]
fn an_invisible_glyph_takes_no_space() {
    let mut cache = GlyphCache::new(Px::new(8));
    cache.begin_frame();
    let blank = Raster {
        data: Vec::new(),
        ..mask(0, 0)
    };
    let slot = cache.insert(key(1), blank).expect("a blank slot");
    assert_eq!((slot.size, slot.uv), (Size::default(), UvBox::default()));
    assert_eq!(cache.take_uploads(), (Vec::new(), Vec::new()));
    assert!(
        cache.insert(key(2), mask(8, 1)).is_none(),
        "the atlas is full"
    );
    cache.begin_frame();
    assert!(cache.lookup(&key(1)).is_some(), "the blank slot survives");
}

/// A colour glyph seen before the colour atlas is grown is dropped and
/// asks for it. Once grown, it packs into the colour atlas alone.
#[test]
fn a_color_glyph_waits_for_the_color_atlas() {
    let mut cache = GlyphCache::new(Px::new(32));
    cache.begin_frame();
    let emoji = || Raster {
        atlas: AtlasKind::Color,
        data: vec![5; 4 * 4 * 4],
        ..mask(4, 0)
    };
    assert!(cache.insert(key(1), emoji()).is_none());
    assert!(cache.color_wanted, "the first sighting asks for the atlas");
    cache.color_ready = true;
    let slot = cache.insert(key(1), emoji()).expect("the atlas is grown");
    assert_eq!(slot.atlas, AtlasKind::Color);
    assert_eq!(origin(slot, 32), (0, 0));
    let mask_slot = cache.insert(key(2), mask(4, 1)).expect("a mask fits");
    assert_eq!(origin(mask_slot, 32), (0, 0), "each atlas packs alone");
    let (masks, colors) = cache.take_uploads();
    assert_eq!((masks.len(), colors.len()), (1, 1));
    assert_eq!(colors[0].bytes.len(), 64, "four bytes a pixel");
}

/// `CANVAS-108`, audit `W458`: a glyph wider or taller than the atlas is
/// cached as an empty slot. It queues no upload past the edge of the texture,
/// and the next frame finds it cached and tries no compaction for it.
#[test]
fn a_glyph_larger_than_the_atlas_queues_no_upload() {
    let mut cache = GlyphCache::new(Px::new(16));
    cache.begin_frame();
    let wide = Raster {
        size: Size::new(Px::new(40), Px::new(4)),
        left: Px::new(0),
        top: Px::new(0),
        atlas: AtlasKind::Mask,
        data: vec![1; 160],
    };
    let slot = cache.insert(key(1), wide).expect("an empty slot");
    assert_eq!(slot.size, Size::default());
    assert!(cache.take_uploads().0.is_empty(), "no upload past the edge");
    assert!(cache.lookup(&key(1)).is_some(), "cached for the next frame");
    let tall = Raster {
        size: Size::new(Px::new(4), Px::new(40)),
        ..mask(4, 1)
    };
    let slot = cache
        .insert(
            key(2),
            Raster {
                data: vec![1; 160],
                ..tall
            },
        )
        .expect("empty");
    assert_eq!(slot.size, Size::default());
    assert!(cache.take_uploads().0.is_empty());
    let mut packer = ShelfPacker::new(Px::new(16));
    assert!(
        packer
            .allocate(Size::new(Px::new(17), Px::new(1)))
            .is_none()
    );
}
