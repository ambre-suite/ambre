use super::*;
use proptest::prelude::*;

/// `PROSE-UI-327`: a point on a sheet is on it. The ground beside the
/// sheet, above the first one and between two is on none.
#[test]
fn a_point_on_the_ground_around_the_sheets_is_on_no_sheet() {
    let column = column(2);
    let viewport = Viewport {
        width: Px::<View>::new(1000.0),
        height: Px::<View>::new(800.0),
        ..Viewport::default()
    };
    let left = column.left(&viewport).get();
    let top = column.page_top_y(Pos::<Page>::ZERO).get();
    assert!(column.on_sheet(&viewport, point(left + 10.0, top + 10.0)));
    assert!(
        !column.on_sheet(&viewport, point(left - 10.0, top + 10.0)),
        "beside"
    );
    assert!(
        !column.on_sheet(&viewport, point(left + 10.0, top - 10.0)),
        "above"
    );
    let gap = column.page_top_y(Pos::<Page>::new(1)).get() - column.gutter.get() / 2.0;
    assert!(
        !column.on_sheet(&viewport, point(left + 10.0, gap)),
        "between"
    );
}

fn point(x: f32, y: f32) -> Point<Px<View>> {
    Point::new(
        ambre_core::Px::<ambre_core::View>::new(x),
        ambre_core::Px::<ambre_core::View>::new(y),
    )
}

fn column(pages: u32) -> PageColumn {
    PageColumn::of(&PageLayout {
        page_width: Px::<Doc>::new(800.0),
        page_height: Px::<Doc>::new(1000.0),
        page_count: Len::<Page>::new(pages),
        ..PageLayout::default()
    })
}

fn viewport(scroll_y: f32, height_px: f32, zoom: f32) -> Viewport {
    Viewport {
        scroll_y: Px::<Doc>::new(scroll_y),
        scroll_x: Px::<Doc>::ZERO,
        width: Px::<View>::new(1200.0),
        height: Px::<View>::new(height_px),
        zoom: ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::positive(f64::from(zoom)),
    }
}

proptest! {
    /// `PROSE-UI-023`: a page point and its canvas point map to each other
    /// both ways, up to `f32` rounding. It holds at every zoom, offset and
    /// width, a page wider than the canvas included.
    #[test]
    fn a_page_point_and_its_screen_point_map_to_each_other(
        pages in 1u32..200,
        page in 0u32..200,
        x in 0.0f32..800.0,
        y in 0.0f32..1000.0,
        scroll_y in 0.0f32..250_000.0,
        scroll_x in -100.0f32..900.0,
        width in 50.0f32..3000.0,
        zoom in 0.25f32..4.0,
    ) {
        let column = column(pages);
        let mut view = viewport(0.0, 900.0, zoom);
        view.width = Px::<View>::new(width);
        view.scroll_y = column.clamp_scroll(&view, Px::<Doc>::new(scroll_y));
        view.scroll_x = column.clamp_scroll_x(&view, Px::<Doc>::new(scroll_x));
        let page = Pos::<Page>::new(page % pages);
        let screen = column.doc_to_screen(&view, page, Px::<Doc>::new(x), Px::<Doc>::new(y));
        let DocPos::OnPage { page: back, x_in_page, y_in_page } = column.screen_to_doc(&view, screen) else {
            return Err(TestCaseError::fail("a page point resolved to no page"));
        };
        // A few `f32` steps of the largest offset the sums carry.
        let largest = view.scroll_y.get() + column.page_top_y(page).get() + 1000.0;
        let grain = 8.0 * f32::EPSILON * largest / zoom.min(1.0);
        let dy = column.page_top_y(back).get() + y_in_page.get() - column.page_top_y(page).get() - y;
        prop_assert!(dy.abs() <= grain, "y off by {dy}");
        prop_assert!((x_in_page.get() - x).abs() <= 1e-3, "x {x} came back {x_in_page:?}");
        let again = column.doc_to_screen(&view, back, x_in_page, y_in_page);
        prop_assert!((again.x - screen.x).get().abs() <= 1e-2 * zoom);
        prop_assert!((again.y - screen.y).get().abs() <= grain * zoom * 2.0);
    }

    #[test]
    fn the_visible_range_is_never_inverted_and_names_only_pages_the_layout_has(
        pages in 0u32..40,
        scroll in -5000.0f32..60000.0,
        height in 0.0f32..4000.0,
        zoom in 0.1f32..5.0,
    ) {
        let column = column(pages);
        let range = column.visible_pages(&viewport(scroll, height, zoom));
        match range {
            None => prop_assert_eq!(pages, 0),
            Some(range) => {
                prop_assert!(!range.is_empty());
                prop_assert!(range.end.get() <= pages);
            }
        }
    }

    #[test]
    fn every_position_resolves_to_a_page_unless_there_is_none(
        pages in 0u32..40,
        doc_y in -5000.0f32..60000.0,
    ) {
        let column = column(pages);
        match column.doc_y_to_page(Px::<Doc>::new(doc_y)) {
            None => prop_assert_eq!(pages, 0),
            Some((page, within)) => {
                prop_assert!(page.get() < pages);
                prop_assert!((0.0..=column.page_height.get()).contains(&within.get()));
            }
        }
    }

    #[test]
    fn a_frame_builds_the_visible_pages_and_one_more_on_each_side(
        pages in 1u32..200,
        scroll in 0.0f32..300000.0,
        height in 0.0f32..3000.0,
    ) {
        let column = column(pages);
        let view = viewport(scroll, height, 1.0);
        let visible = column.visible_pages(&view).expect("a page");
        let built = column.built_pages(&view).expect("a page");
        prop_assert_eq!(built.start, visible.start - Len::<Page>::ONE);
        prop_assert_eq!(
            built.last().expect("a page").get(),
            (visible.last().expect("a page").get() + 1).min(pages - 1)
        );
        // A canvas of at most three pages builds at most five, whatever
        // the length of the document.
        prop_assert!(built.len().get() <= 6);
    }

    #[test]
    fn a_clamped_offset_stays_inside_the_column(
        pages in 0u32..40,
        scroll in -1.0e7f32..1.0e7,
        height in 0.0f32..4000.0,
    ) {
        let column = column(pages);
        let view = viewport(0.0, height, 1.0);
        let clamped = column.clamp_scroll(&view, Px::<Doc>::new(scroll));
        prop_assert!(clamped >= Px::<Doc>::new(0.0));
        prop_assert!(clamped <= column.max_scroll(&view));
    }
}

#[test]
fn a_position_in_a_gutter_goes_to_the_nearer_page_edge() {
    let column = column(3);
    let bottom = column.page_top_y(Pos::<Page>::ZERO) + column.page_height;
    assert_eq!(
        column.doc_y_to_page(bottom + Px::<Doc>::new(5.0)),
        Some((Pos::<Page>::ZERO, column.page_height))
    );
    let next = column.page_top_y(Pos::<Page>::new(1)).get();
    assert_eq!(
        column.doc_y_to_page(Px::<Doc>::new(next - 5.0)),
        Some((Pos::<Page>::new(1), Px::<Doc>::ZERO))
    );
}

/// `PROSE-UI-256`: the first page starts below the ground of the inset,
/// at every zoom, and the column ends one inset below the last page. A
/// point on that ground goes to the nearer page edge.
#[test]
fn the_first_page_sits_below_an_inset_of_ground() {
    let column = column(3);
    assert_eq!(column.page_top_y(Pos::<Page>::ZERO), INSET);
    let last = column.page_top_y(Pos::<Page>::new(2)) + column.page_height;
    assert_eq!(column.total_height, last + INSET);
    for zoom in [0.5, 1.0, 2.0] {
        let view = viewport(0.0, 800.0, zoom);
        let top = column.doc_to_screen(&view, Pos::<Page>::ZERO, Px::<Doc>::ZERO, Px::<Doc>::ZERO);
        assert!(
            (top.y.get() - INSET.get() * zoom).abs() < 1e-3,
            "zoom {zoom}"
        );
    }
    assert_eq!(
        column.doc_y_to_page(INSET / 2.0),
        Some((Pos::<Page>::ZERO, Px::<Doc>::ZERO))
    );
}

#[test]
fn a_layout_with_no_page_resolves_nothing() {
    let column = column(0);
    assert_eq!(column.total_height, Px::<Doc>::new(0.0));
    assert_eq!(column.doc_y_to_page(Px::<Doc>::new(10.0)), None);
    assert_eq!(
        column.screen_to_doc(&viewport(0.0, 600.0, 1.0), point(10.0, 10.0)),
        DocPos::Empty
    );
}

#[test]
fn a_screen_point_lands_on_the_page_drawn_under_it() {
    let column = column(3);
    let view = viewport(column.page_top_y(Pos::<Page>::new(1)).get(), 800.0, 2.0);
    let left = column.left(&view);
    let DocPos::OnPage {
        page,
        x_in_page,
        y_in_page,
    } = column.screen_to_doc(&view, point(left.get() + 100.0, 60.0))
    else {
        panic!("a page is under the point");
    };
    assert_eq!(page, Pos::<Page>::new(1));
    assert!((x_in_page - Px::<Doc>::new(50.0)).abs() < Px::<Doc>::new(1e-3));
    assert!((y_in_page - Px::<Doc>::new(30.0)).abs() < Px::<Doc>::new(1e-3));
}
