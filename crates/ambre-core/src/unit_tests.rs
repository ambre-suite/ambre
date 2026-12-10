use super::{Mm, PrintLength, Pt, ViewSpeed};
use crate::{CanvasCss, Css, Doc, Image, Point, Px, Scale, Size, Surface, Vector, View};
use crate::{FracMs, TimeSpan};

#[test]
fn a_document_length_scales_by_the_zoom_and_back() {
    let zoom = Scale::<Doc, View>::positive(2.0);
    assert_eq!(Px::<Doc>::new(12.0).zoomed(zoom), Px::<View>::new(24.0));
    assert_eq!(Px::<View>::new(24.0).unzoomed(zoom), Px::<Doc>::new(12.0));
    assert_eq!(
        Px::<Doc>::new(12.0).zoomed_on_surface(zoom),
        Px::<Surface>::new(24.0)
    );
}

#[test]
fn a_point_is_four_thirds_of_a_pixel_and_a_millimetre_is_a_ninety_sixth_of_an_inch() {
    assert_eq!(
        PrintLength::<Pt>::new(12.0).to_doc_px(),
        Px::<Doc>::new(16.0)
    );
    assert_eq!(Px::<Doc>::new(16.0).to_pt(), PrintLength::<Pt>::new(12.0));
    assert!((PrintLength::<Mm>::new(25.4).to_doc_px().get() - 96.0).abs() < 1e-4);
    assert!((PrintLength::<Mm>::new(25.4).in_unit::<Pt>().get() - 72.0).abs() < 1e-4);
}

#[test]
fn a_length_adds_scales_and_divides_into_a_ratio() {
    let a = Px::<View>::new(3.0);
    assert_eq!(a + a - Px::<View>::new(1.0), Px::<View>::new(5.0));
    assert_eq!(a * 2.0, Px::<View>::new(6.0));
    assert_eq!(Px::<View>::new(6.0) / a, 2.0);
    assert_eq!(-a, Px::<View>::new(-3.0));
    assert_eq!([a, a].into_iter().sum::<Px<View>>(), Px::<View>::new(6.0));
}

#[test]
fn a_canvas_box_edge_carries_over_to_the_surface_as_it_is() {
    assert_eq!(
        Px::<CanvasCss>::new(u32::MAX).surface_length(),
        Px::<Surface>::new(f64::from(u32::MAX))
    );
}

#[test]
fn a_view_point_moves_onto_the_page_by_the_canvas_origin() {
    let origin = Point::new(Px::<Css>::new(10.0), Px::<Css>::new(20.0));
    let on_page = Point::new(Px::<View>::new(1.0), Px::<View>::new(2.0)).on_page(origin);
    assert_eq!(
        on_page,
        Point::new(Px::<Css>::new(11.0), Px::<Css>::new(22.0))
    );
    assert_eq!(
        on_page.in_canvas(origin),
        Point::new(Px::<View>::new(1.0), Px::<View>::new(2.0))
    );
}

#[test]
fn two_points_subtract_into_a_vector_that_moves_one_onto_the_other() {
    let from = Point::new(Px::<View>::new(1.0), Px::<View>::new(2.0));
    let to = Point::new(Px::<View>::new(4.0), Px::<View>::new(-2.0));
    let by = to - from;
    assert_eq!(by, Vector::new(Px::<View>::new(3.0), Px::<View>::new(-4.0)));
    assert_eq!(from + by, to);
    assert_eq!(to - by, from);
    assert_eq!(
        by + by,
        Vector::new(Px::<View>::new(6.0), Px::<View>::new(-8.0))
    );
}

/// A sheet position past the reach of an `f32` keeps its fraction until it
/// is measured from the view's corner.
#[test]
fn a_surface_position_keeps_its_precision_until_it_reaches_the_view() {
    let origin = Px::<Surface>::new(2_000_000.0);
    let at = Px::<Surface>::new(2_000_010.25);
    assert_eq!(at.in_view(origin), Px::<View>::new(10.25));
    assert_eq!(Px::<View>::new(10.25).on_surface(origin), at);
}

#[test]
fn a_move_over_a_span_is_a_speed_that_covers_the_move_again() {
    let span = TimeSpan::<FracMs>::new(4.0);
    let by = Vector::new(Px::<View>::new(3.0), Px::<View>::new(4.0));
    let velocity = by.per(span);
    assert_eq!(velocity.dy, ViewSpeed::new(1.0));
    assert_eq!(velocity.magnitude(), ViewSpeed::new(1.25));
    assert_eq!(velocity.dx.over(span), Px::<View>::new(3.0));
    assert_eq!(by.length(), Px::<View>::new(5.0));
    assert_eq!(velocity.scaled(2.0).dy, ViewSpeed::new(2.0));
}

#[test]
fn a_length_serializes_as_its_bare_float() {
    assert_eq!(
        serde_json::to_string(&PrintLength::<Mm>::new(210.0)).unwrap(),
        "210.0"
    );
}

#[test]
fn a_pixel_size_keeps_the_bytes_of_its_two_bare_edges() {
    // The bytes two `u32` fields wrote, before each edge was a `Px`.
    let size = Size::new(Px::new(640), Px::new(480));
    assert_eq!(
        serde_json::to_string(&size).unwrap(),
        r#"{"width":640,"height":480}"#
    );
    let bytes = postcard::to_allocvec(&size).unwrap();
    assert_eq!(bytes, [0x80, 0x05, 0xE0, 0x03]);
    assert_eq!(
        postcard::from_bytes::<Size<Px<Image>>>(&bytes).unwrap(),
        size
    );
}
