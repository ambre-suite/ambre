use super::*;

/// `TOILE-IO-186`: a region rasterizes at twice its board size, and the
/// camera maps its corners onto the corners of the raster.
#[test]
fn a_region_rasterizes_at_twice_its_size_corner_to_corner() {
    let region = Rect::new(-50.0, 10.0, 150.0, 110.0);
    let page = png_page(region, None, ambre_convert::RASTER_EDGE).expect("the region has an area");
    assert_eq!(page.size, Size::new(Px::new(400), Px::new(200)));
    let to_screen = page.plan.camera().world_to_screen();
    let origin = to_screen * kurbo::Point::new(region.x0, region.y0);
    let corner = to_screen * kurbo::Point::new(region.x1, region.y1);
    assert!(origin.distance(kurbo::Point::ZERO) < 1e-9, "{origin:?}");
    assert!(
        corner.distance(kurbo::Point::new(400.0, 200.0)) < 1e-9,
        "{corner:?}"
    );
}

/// `TOILE-IO-187`: a region whose doubled edge passes the bound is scaled
/// down until its longest edge meets it, and keeps its aspect.
#[test]
fn a_large_region_is_scaled_down_to_the_bound() {
    let region = Rect::new(0.0, 0.0, 10_000.0, 2_500.0);
    let page = png_page(region, None, ambre_convert::RASTER_EDGE).expect("the region has an area");
    assert_eq!(page.size.width, ambre_convert::RASTER_EDGE);
    assert_eq!(page.size.height, Px::new(1024));
}

#[test]
fn a_region_with_no_area_yields_no_page() {
    assert!(
        png_page(
            Rect::new(5.0, 5.0, 5.0, 9.0),
            None,
            ambre_convert::RASTER_EDGE
        )
        .is_none()
    );
}

/// `TOILE-UI-495`: a picture of a slide asks for a smaller bound, and its
/// region meets that bound instead, aspect kept.
#[test]
fn a_smaller_bound_draws_a_smaller_picture() {
    let region = Rect::new(0.0, 0.0, 1_600.0, 900.0);
    let page = png_page(region, None, Px::new(256)).expect("the region has an area");
    assert_eq!(page.size, Size::new(Px::new(256), Px::new(144)));
}
