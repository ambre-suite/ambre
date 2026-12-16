use super::*;
use crate::space::GlyphRaster;

fn ratio(r: f64) -> Scale<Css, Device> {
    Scale::<Css, Device>::new(r).expect("a positive density")
}

/// The area a mesh covers, summed over its triangles, after checking
/// every index names a vertex.
fn area(mesh: &Mesh) -> f64 {
    assert_eq!(mesh.indices.len() % 3, 0, "whole triangles");
    mesh.indices
        .chunks(3)
        .map(|tri| {
            let p = |i: u32| {
                let v = mesh.vertices[i as usize];
                [v.x.get(), v.y.get()]
            };
            let (a, b, c) = (p(tri[0]), p(tri[1]), p(tri[2]));
            let cross = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
            f64::from(cross.abs()) / 2.0
        })
        .sum()
}

/// Records each glyph a run hands over, with the tint that routes it.
#[derive(Default)]
struct Batches {
    quads: Vec<(GlyphQuad, Option<Color>)>,
    corners: Vec<Option<Color>>,
}

impl GlyphSink for Batches {
    fn glyph(&mut self, quad: GlyphQuad, tint: Option<Color>) {
        self.quads.push((quad, tint));
    }
    fn glyph_corners(
        &mut self,
        _: [ambre_core::Point<Px<View>>; 4],
        _: &AtlasSlot,
        tint: Option<Color>,
    ) {
        self.corners.push(tint);
    }
}

/// A 10x10 slot standing on the baseline, a mask glyph or a colour one.
fn glyph(atlas: AtlasKind) -> AtlasSlot {
    AtlasSlot {
        atlas,
        ..slot(0, 10, 10, 10)
    }
}

/// A run mixing a letter and an emoji paints both, each through its own
/// atlas (`CANVAS-019`).
///
/// The letter is tinted from the alpha atlas; the emoji is drawn untinted
/// from the colour one, flat or rotated.
#[test]
fn a_mask_glyph_and_a_colour_glyph_land_in_their_own_batch() {
    let red = Color::from_rgb8(200, 0, 0);
    let at = |linear| GlyphPlacement {
        origin: Point::new(0.0, 10.0),
        linear,
        density: Scale::<Css, Device>::ONE,
        clip: None,
        color: red,
    };
    let mut batches = Batches::default();
    emit_glyph(&mut batches, &glyph(AtlasKind::Mask), &at(None));
    emit_glyph(&mut batches, &glyph(AtlasKind::Color), &at(None));
    let tints: Vec<_> = batches.quads.iter().map(|q| q.1).collect();
    assert_eq!(tints, vec![Some(red), None]);

    let turned = Some(Affine::rotate(0.5));
    emit_glyph(&mut batches, &glyph(AtlasKind::Mask), &at(turned));
    emit_glyph(&mut batches, &glyph(AtlasKind::Color), &at(turned));
    assert_eq!(batches.corners, vec![Some(red), None]);
}

/// A glyph straddling the clip is trimmed to it, and one outside is
/// dropped.
#[test]
fn a_glyph_is_trimmed_to_the_clip() {
    let at = |x| GlyphPlacement {
        origin: Point::new(x, 10.0),
        linear: None,
        density: Scale::<Css, Device>::ONE,
        clip: Some(Rect::new(0.0, 0.0, 15.0, 20.0)),
        color: Color::BLACK,
    };
    let mut batches = Batches::default();
    emit_glyph(&mut batches, &glyph(AtlasKind::Mask), &at(10.0));
    emit_glyph(&mut batches, &glyph(AtlasKind::Mask), &at(20.0));
    assert_eq!(batches.quads.len(), 1, "the glyph past the clip is dropped");
    let quad = batches.quads[0].0;
    assert_eq!(
        [quad.x, quad.y, quad.width, quad.height].map(Px::<View>::get),
        [10.0, 0.0, 5.0, 10.0]
    );
}

/// A closed triangle with a base of 10 and a height of 10.
fn triangle() -> BezPath {
    let mut path = BezPath::new();
    path.move_to((0.0, 0.0));
    path.line_to((10.0, 0.0));
    path.line_to((5.0, 10.0));
    path.close_path();
    path
}

/// A fill covers the path's area, in screen pixels. The transform is
/// applied, so a scale of 3 covers nine times the area.
#[test]
fn a_fill_covers_the_path_in_screen_space() {
    let mesh = fill_mesh(&triangle(), Affine::IDENTITY, Px::new(0.1)).expect("a mesh");
    assert!((area(&mesh) - 50.0).abs() < 1e-3, "{}", area(&mesh));
    let scaled = fill_mesh(&triangle(), Affine::scale(3.0), Px::new(0.1)).expect("a mesh");
    assert!((area(&scaled) - 450.0).abs() < 1e-2, "{}", area(&scaled));
}

/// An open line strokes to a band of its length by its width. A butt
/// cap adds nothing, and the transform scales the width with the length.
#[test]
fn a_stroke_covers_its_length_by_its_width() {
    let mut path = BezPath::new();
    path.move_to((0.0, 0.0));
    path.line_to((20.0, 0.0));
    let stroke = Stroke::new(2.0).with_caps(kurbo::Cap::Butt);
    let mesh = stroke_mesh(&path, &stroke, Affine::IDENTITY, Px::new(0.1)).expect("a mesh");
    assert!((area(&mesh) - 40.0).abs() < 1e-3, "{}", area(&mesh));
    let scaled = stroke_mesh(&path, &stroke, Affine::scale(2.0), Px::new(0.1)).expect("a mesh");
    assert!((area(&scaled) - 160.0).abs() < 1e-2, "{}", area(&scaled));
}

fn slot(left: i32, top: i32, w: u32, h: u32) -> AtlasSlot {
    AtlasSlot {
        uv: UvBox::WHOLE,
        size: ambre_core::Size::new(Px::new(w), Px::new(h)),
        bearing_left: Px::new(left),
        bearing_top: Px::new(top),
        atlas: AtlasKind::Mask,
        texel_scale: 1.0,
    }
}

/// A glyph is rasterized at the screen's resolution, and drawn back over
/// its logical box (`CANVAS-033`). A raster at the logical size would be
/// stretched over twice its texels on a dense screen.
#[test]
fn a_glyph_is_rasterized_at_the_physical_size() {
    assert_eq!(
        raster_of_layout(Px::<crate::space::Parley>::new(14.0), 1.0, ratio(2.0)),
        Px::<GlyphRaster>::new(28.0)
    );
    // A bitmap of 20 x 30 device pixels at density 2.
    assert_eq!(
        glyph_box(&slot(2, 24, 20, 30), ratio(2.0)),
        GlyphBox {
            left_bearing: Px::<View>::new(1.0),
            top_bearing: Px::<View>::new(12.0),
            width: Px::<View>::new(10.0),
            height: Px::<View>::new(15.0),
        }
    );
    assert_eq!(
        glyph_box(&slot(2, 24, 20, 30), Scale::<Css, Device>::ONE),
        GlyphBox {
            left_bearing: Px::<View>::new(2.0),
            top_bearing: Px::<View>::new(24.0),
            width: Px::<View>::new(20.0),
            height: Px::<View>::new(30.0),
        }
    );
}

/// The glyph quads a placement hands over, in the order it hands them.
#[derive(Default)]
struct Placed {
    upright: Vec<GlyphQuad>,
    rotated: usize,
}

impl GlyphSink for Placed {
    fn glyph(&mut self, quad: GlyphQuad, _tint: Option<Color>) {
        self.upright.push(quad);
    }

    fn glyph_corners(
        &mut self,
        _corners: [ambre_core::Point<Px<View>>; 4],
        _slot: &AtlasSlot,
        _tint: Option<Color>,
    ) {
        self.rotated += 1;
    }
}

/// An upright glyph bitmap lands on whole device pixels, whatever the
/// pen position and the density (`CANVAS-098`). Drawn between two pixels,
/// the linear sampler would spread each stem over both.
#[test]
fn an_upright_glyph_lands_on_whole_device_pixels() {
    let on_grid = |v: Px<View>, density: f64| {
        let device = f64::from(v.get()) * density;
        (device - device.round()).abs() < 1e-3
    };
    for density in [1.0, 1.25, 1.5, 2.0] {
        for origin in [(10.3, 20.7), (169.5, 163.25), (0.1, 0.9), (333.33, 47.6)] {
            let mut placed = Placed::default();
            let at = GlyphPlacement {
                origin: Point::new(origin.0, origin.1),
                linear: None,
                density: ratio(density),
                clip: None,
                color: Color::BLACK,
            };
            emit_glyph(&mut placed, &slot(1, 11, 9, 11), &at);
            assert_eq!(placed.rotated, 0, "an upright run draws no rotated quad");
            let [quad] = placed.upright[..] else {
                panic!("one quad for one glyph, got {}", placed.upright.len());
            };
            for (edge, name) in [
                (quad.x, "left"),
                (quad.y, "top"),
                (quad.x + quad.width, "right"),
                (quad.y + quad.height, "bottom"),
            ] {
                assert!(
                    on_grid(edge, density),
                    "{name} edge {edge:?} at density {density} from {origin:?}"
                );
            }
            // The snap moves the bitmap by half a device pixel at most.
            let pen_x = origin.0 + 1.0 / density;
            let moved = (f64::from(quad.x.get()) - pen_x).abs() * density;
            assert!(moved <= 0.5 + 1e-3, "moved {moved} device px");
        }
    }
}

/// A glyph made at the raster cap is drawn over the box of the size
/// asked: each texel covers its scale in device pixels (`CANVAS-087`).
#[test]
fn a_glyph_made_at_the_cap_is_drawn_at_the_size_asked() {
    let capped = AtlasSlot {
        texel_scale: 3.0,
        ..slot(2, 24, 20, 30)
    };
    assert_eq!(
        glyph_box(&capped, ratio(2.0)),
        GlyphBox {
            left_bearing: Px::<View>::new(3.0),
            top_bearing: Px::<View>::new(36.0),
            width: Px::<View>::new(30.0),
            height: Px::<View>::new(45.0),
        }
    );
}

/// The raster a density change asks for is a different raster
/// (`CANVAS-034`). The atlas keys by it, so no glyph made for the old
/// screen is drawn on the new one.
#[test]
fn a_density_change_asks_for_a_new_raster() {
    use super::super::atlas::{FontId, GlyphKey};
    let key = |density| {
        let size = raster_of_layout(Px::<crate::space::Parley>::new(14.0), 1.0, ratio(density));
        GlyphKey::new(FontId::of_blob(7), GlyphId::new(42), size)
    };
    assert_ne!(key(1.0), key(2.0));
    assert_ne!(key(1.25), key(1.5));
    assert_eq!(key(2.0), key(2.0));
}

/// A run drawn under a zoom is rasterized at the size it covers
/// (`CANVAS-074`). A rotated quad is then mapped by the rotation alone, or
/// the zoom would apply twice.
#[test]
fn a_zoomed_glyph_is_rasterized_at_its_screen_size() {
    assert_eq!(
        raster_of_layout(
            Px::<crate::space::Parley>::new(14.0),
            2.0,
            Scale::<Css, Device>::ONE
        ),
        Px::<GlyphRaster>::new(28.0)
    );
    assert_eq!(
        raster_of_layout(Px::<crate::space::Parley>::new(14.0), 2.0, ratio(2.0)),
        Px::<GlyphRaster>::new(56.0)
    );

    let (scale, unit) =
        split_linear(Affine::translate((5.0, 7.0)) * Affine::scale(3.0) * Affine::rotate(0.5))
            .expect("a plane-preserving transform");
    assert!((scale - 3.0).abs() < 1e-12, "{scale}");
    let want = Affine::rotate(0.5).as_coeffs();
    for (got, want) in unit.as_coeffs().iter().zip(want) {
        assert!((got - want).abs() < 1e-12, "{unit:?}");
    }
    assert_eq!(split_linear(Affine::scale(0.0)), None);
}

/// The active transform scales tessellated positions into screen space.
#[test]
fn transform_maps_vertices_to_screen() {
    let t = Affine::translate((100.0, 50.0)) * Affine::scale(2.0);
    let v = screen_vertex(lpoint(3.0, 4.0), t);
    assert_eq!(v, ambre_core::Point::new(Px::new(106.0), Px::new(58.0)));
}

/// `CANVAS-108`, audit `W480`: a path past its bounds never reaches the
/// tessellator. So a coordinate that is not finite stops it. A screen box
/// past the extent bound stops it, and more elements than the bound. A path
/// of a board does reach it.
#[test]
fn a_path_past_its_bounds_is_never_tessellated() {
    let line = |x: f64| {
        let mut path = kurbo::BezPath::new();
        path.move_to((0.0, 0.0));
        path.line_to((x, 10.0));
        path
    };
    let t = kurbo::Affine::IDENTITY;
    assert!(super::drawable(&line(500.0), t));
    assert!(!super::drawable(&line(f64::NAN), t));
    assert!(!super::drawable(&line(1e30), t));
    assert!(!super::drawable(&line(10.0), kurbo::Affine::scale(1e12)));
    let mut long = kurbo::BezPath::new();
    long.move_to((0.0, 0.0));
    for at in 0..70_000 {
        long.line_to((f64::from(at % 100), 1.0));
    }
    assert!(!super::drawable(&long, t));
}
