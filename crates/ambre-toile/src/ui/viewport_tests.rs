use super::*;

fn approx(a: Point, b: Point) -> bool {
    (a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6
}

#[test]
fn round_trip_is_identity() {
    let vt = ViewportTransform {
        center: Point::new(120.0, -45.0),
        zoom: ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(2.5),
        size: Size::new(1000.0, 600.0),
    };
    let w2s = vt.world_to_screen();
    let s2w = vt.screen_to_world();
    for p in [
        Point::new(0.0, 0.0),
        Point::new(300.0, 200.0),
        Point::new(-50.0, 999.0),
    ] {
        let back = s2w * (w2s * p);
        assert!(approx(back, p), "round-trip failed for {p:?} -> {back:?}");
    }
}

#[test]
fn center_maps_to_screen_center() {
    let vt = ViewportTransform {
        center: Point::new(10.0, 20.0),
        zoom: ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(3.0),
        size: Size::new(800.0, 400.0),
    };
    let s = vt.world_to_screen() * vt.center;
    assert!(approx(s, Point::new(400.0, 200.0)));
}

#[test]
fn zoom_about_keeps_anchor_world_point_fixed() {
    let mut vt = ViewportTransform::new(Size::new(1200.0, 800.0));
    let anchor = Point::new(300.0, 250.0);
    let world_before = vt.screen_to_world() * anchor;
    vt.zoom_about(anchor, 1.8);
    let world_after = vt.screen_to_world() * anchor;
    assert!(
        approx(world_before, world_after),
        "anchor world point moved: {world_before:?} -> {world_after:?}"
    );
    assert!((vt.zoom.get() - 1.8).abs() < 1e-9);
}

#[test]
fn zoom_clamps_to_range() {
    let mut vt = ViewportTransform::new(Size::new(1000.0, 1000.0));
    for _ in 0..100 {
        vt.zoom_about(Point::new(500.0, 500.0), 2.0);
    }
    assert!((vt.zoom.get() - MAX_ZOOM.get()).abs() < 1e-9);
    for _ in 0..200 {
        vt.zoom_about(Point::new(500.0, 500.0), 0.5);
    }
    assert!((vt.zoom.get() - MIN_ZOOM.get()).abs() < 1e-9);
}

#[test]
fn zoom_by_center_keeps_center_world_point_fixed() {
    let mut vt = ViewportTransform::new(Size::new(1000.0, 800.0));
    vt.center = Point::new(42.0, -13.0);
    let center_before = vt.center;
    vt.step_zoom(ambre_core::ZoomStep::In);
    // The world point under the screen center is the camera center itself; it
    // must not move when zooming about the center.
    assert!(approx(vt.center, center_before));
    assert!(
        (vt.zoom.get() - 1.1).abs() < 1e-9,
        "the next stop of the ladder"
    );
}

#[test]
fn reset_zoom_returns_to_100_percent() {
    let mut vt = ViewportTransform::new(Size::new(1000.0, 800.0));
    vt.zoom = ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(4.7);
    vt.center = Point::new(10.0, 20.0);
    vt.step_zoom(ambre_core::ZoomStep::Reset);
    assert!((vt.zoom.get() - 1.0).abs() < 1e-9);
    // Center is preserved (the chip resets scale, not position).
    assert!(approx(vt.center, Point::new(10.0, 20.0)));
}

#[test]
fn fit_bounds_centers_and_scales_with_padding() {
    let mut vt = ViewportTransform::new(Size::new(1000.0, 800.0));
    // A 200x100 world rect centered at (150, 60).
    let world = Rect::new(50.0, 10.0, 250.0, 110.0);
    vt.fit_bounds(world, FIT_PAD);
    assert!(approx(vt.center, world.center()));
    // Fit is the tighter axis: height (800 / (100 * 1.08)) vs width
    // (1000 / (200 * 1.08)); the min governs.
    let pad = 1.0 + FIT_PAD;
    let expected = (1000.0 / (200.0 * pad)).min(800.0 / (100.0 * pad));
    assert!((vt.zoom.get() - expected).abs() < 1e-9);
    // The padded content fits inside the viewport on both axes.
    assert!(world.width() * vt.zoom.get() <= vt.size.width + 1e-6);
    assert!(world.height() * vt.zoom.get() <= vt.size.height + 1e-6);
}

#[test]
fn fit_bounds_clamps_tiny_rect_to_max_zoom() {
    let mut vt = ViewportTransform::new(Size::new(1000.0, 800.0));
    // A sub-pixel rect would demand an enormous zoom; it must clamp.
    vt.fit_bounds(Rect::new(0.0, 0.0, 0.001, 0.001), FIT_PAD);
    assert!((vt.zoom.get() - MAX_ZOOM.get()).abs() < 1e-9);
}

#[test]
fn fit_bounds_ignores_empty_rect() {
    let mut vt = ViewportTransform::new(Size::new(1000.0, 800.0));
    let before = vt;
    vt.fit_bounds(Rect::new(5.0, 5.0, 5.0, 5.0), FIT_PAD); // zero area
    assert_eq!(vt, before);
}

#[test]
fn fit_target_matches_fit_bounds() {
    let vt = ViewportTransform::new(Size::new(1000.0, 800.0));
    let world = Rect::new(50.0, 10.0, 250.0, 110.0);
    let (center, zoom) = vt.fit_target(world, FIT_PAD).unwrap();
    // The pure solver returns exactly what the in-place fit settles on.
    let mut moved = vt;
    moved.fit_bounds(world, FIT_PAD);
    assert!(approx(center, moved.center));
    assert!((zoom.get() - moved.zoom.get()).abs() < 1e-9);
    // A zero-area rect yields no target.
    assert!(
        vt.fit_target(Rect::new(5.0, 5.0, 5.0, 5.0), FIT_PAD)
            .is_none()
    );
}

#[test]
fn glide_interpolates_center_and_zoom() {
    let from = ViewportTransform {
        center: Point::new(0.0, 0.0),
        zoom: ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(1.0),
        size: Size::new(1000.0, 800.0),
    };
    let to_center = Point::new(100.0, 200.0);
    let to_zoom = ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(3.0);
    // t = 0 reproduces the source exactly.
    use crate::logic::animate::{Phase, Tween};
    use ambre_core::Bounded;
    let g0 = ViewportTransform::glide(from, to_center, to_zoom, Bounded::<Phase>::MIN);
    assert!(approx(g0.center, from.center));
    assert!((g0.zoom.get() - from.zoom.get()).abs() < 1e-9);
    // t = 1 lands exactly on the target.
    let g1 = ViewportTransform::glide(from, to_center, to_zoom, Bounded::<Phase>::MAX);
    assert!(approx(g1.center, to_center));
    assert!((g1.zoom.get() - to_zoom.get()).abs() < 1e-9);
    // Midpoint is the linear halfway (easing is applied by the caller).
    let gm = ViewportTransform::glide(from, to_center, to_zoom, Bounded::<Phase>::clamped(0.5));
    assert!(approx(gm.center, Point::new(50.0, 100.0)));
    assert!((gm.zoom.get() - 2.0).abs() < 1e-9);
    // Size is carried through unchanged.
    assert_eq!(gm.size, from.size);
}

#[test]
fn pan_moves_content_with_the_drag() {
    let mut vt = ViewportTransform::new(Size::new(1000.0, 1000.0));
    vt.zoom = ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(2.0);
    let world_pt = Point::new(50.0, 50.0);
    let screen_before = vt.world_to_screen() * world_pt;
    vt.pan_by_screen(ScrollStep::dragged(
        ambre_core::Point::new(
            ambre_core::Px::<ambre_core::View>::ZERO,
            ambre_core::Px::<ambre_core::View>::ZERO,
        ),
        ambre_core::Point::new(
            ambre_core::Px::<ambre_core::View>::new(30.0),
            ambre_core::Px::<ambre_core::View>::new(-20.0),
        ),
    ));
    let screen_after = vt.world_to_screen() * world_pt;
    // A pan of (30, -20) screen px moves every painted world point by the
    // same screen delta.
    assert!((screen_after.x - screen_before.x - 30.0).abs() < 1e-6);
    assert!((screen_after.y - screen_before.y + 20.0).abs() < 1e-6);
}

/// `TOILE-UI-285`: a zoom past a stop leaves the zoom at the stop, and the
/// world point under the anchor stays under it, at both stops.
#[test]
fn a_zoom_at_a_stop_holds_its_anchor() {
    for (zoom, factor) in [(MAX_ZOOM, 4.0), (MIN_ZOOM, 0.25)] {
        let mut vt = ViewportTransform::new(Size::new(1000.0, 800.0));
        vt.zoom = zoom;
        vt.center = Point::new(120.0, -40.0);
        let anchor = Point::new(810.0, 95.0);
        let under = vt.screen_to_world() * anchor;
        vt.zoom_about(anchor, factor);
        assert_eq!(vt.zoom, zoom, "the stop refuses the change");
        assert!(
            approx(vt.world_to_screen() * under, anchor),
            "zoom {zoom:?}"
        );
    }
}

/// `TOILE-UI-291`: a fit over an extent that is not finite leaves the
/// camera as it was, as a zero-area fit does.
#[test]
fn a_fit_over_an_extent_that_is_not_finite_is_refused() {
    let mut vt = ViewportTransform::new(Size::new(1000.0, 800.0));
    vt.center = Point::new(3.0, 4.0);
    let before = vt;
    for world in [
        Rect::new(0.0, 0.0, f64::INFINITY, 10.0),
        Rect::new(f64::NEG_INFINITY, 0.0, 10.0, 10.0),
        Rect::new(0.0, 0.0, 10.0, f64::NAN),
        Rect::new(f64::NAN, f64::NAN, f64::NAN, f64::NAN),
    ] {
        assert_eq!(vt.fit_target(world, FIT_PAD), None, "{world:?}");
        vt.fit_bounds(world, FIT_PAD);
        assert_eq!(vt, before, "{world:?}");
    }
}

/// The room a fit frames into: the canvas less the strips `clear` covers.
#[cfg(not(target_arch = "wasm32"))]
fn room(size: Size, clear: kurbo::Insets) -> Rect {
    Rect::from_origin_size(Point::ZERO, size) - clear
}

#[cfg(not(target_arch = "wasm32"))]
proptest::proptest! {
    /// A fit lands the whole box inside the uncovered part of the canvas,
    /// centred on it (`ZOOM-011`). That holds for any box, any measured
    /// clearance, and any canvas it leaves room in. When the clamp binds
    /// the box is not fitted, and then its centre alone is held at the
    /// centre of that part.
    #[test]
    fn a_fit_lands_clear_of_the_floating_surfaces(
        x in -1.0e5..1.0e5f64,
        y in -1.0e5..1.0e5f64,
        w in 1.0e-3..1.0e5f64,
        h in 1.0e-3..1.0e5f64,
        cw in 200.0..4000.0f64,
        ch in 200.0..3000.0f64,
        left in 0.0..150.0f64,
        top in 0.0..150.0f64,
    ) {
        let mut vt = ViewportTransform::new(Size::new(cw, ch));
        let world = Rect::new(x, y, x + w, y + h);
        let clear = kurbo::Insets { x0: left, y0: top, x1: 0.0, y1: 0.0 };
        vt.fit_bounds_clear_of(world, FIT_PAD, clear);
        let on_screen = vt.world_to_screen().transform_rect_bbox(world);
        let room = room(vt.size, clear);
        let tol = 1e-6 * (1.0 + on_screen.width().max(on_screen.height()));
        proptest::prop_assert!((on_screen.center() - room.center()).hypot() < 1e-3 + tol);
        let clamped = vt.zoom == MIN_ZOOM || vt.zoom == MAX_ZOOM;
        if !clamped {
            proptest::prop_assert!(on_screen.x0 >= room.x0 - tol && on_screen.x1 <= room.x1 + tol);
            proptest::prop_assert!(on_screen.y0 >= room.y0 - tol && on_screen.y1 <= room.y1 + tol);
        }
    }
}

#[test]
fn a_canvas_too_small_for_the_clearance_frames_on_the_whole_of_it() {
    let mut vt = ViewportTransform::new(Size::new(60.0, 50.0));
    let world = Rect::new(0.0, 0.0, 10.0, 10.0);
    let clear = kurbo::Insets {
        x0: 78.0,
        y0: 87.0,
        x1: 0.0,
        y1: 0.0,
    };
    vt.fit_bounds_clear_of(world, FIT_PAD, clear);
    // No room is left once the strips are taken, so the box is centred on
    // the canvas, as a fit without clearance would place it.
    assert!(approx(vt.center, world.center()));
}

/// `TOILE-UI-431`, `TOILE-UI-432`: a board opens at 75 %. Its origin
/// lies 60 by 50 pixels from the corner of a wide canvas, and -40 by 40
/// on a narrow one.
#[test]
fn a_board_opens_at_75_percent_with_its_origin_near_the_corner() {
    for (size, at) in [
        (Size::new(1000.0, 600.0), Point::new(60.0, 50.0)),
        (Size::new(370.0, 600.0), Point::new(-40.0, 40.0)),
    ] {
        let cam = ViewportTransform::opening(size);
        assert!((cam.zoom.get() - 0.75).abs() < 1e-12);
        assert_eq!(cam.size, size, "TOILE-UI-432: the canvas stays");
        let origin = cam.world_to_screen() * Point::ZERO;
        assert!((origin - at).hypot() < 1e-9, "{size:?}: {origin:?}");
        let corner = cam.world_to_screen() * Point::new(240.0, 120.0);
        assert!((corner - (at + Vec2::new(180.0, 90.0))).hypot() < 1e-9);
    }
}
