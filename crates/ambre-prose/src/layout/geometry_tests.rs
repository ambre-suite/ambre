use super::*;
use ambre_core::{Mm, PrintLength};

/// A4 portrait at 96 DPI, the format `seed` writes.
fn a4() -> PageBox {
    PageBox::from_mm(document::PageFormat::default())
}

/// At a zoom of 100 %, an A4 page is its printed size at 96 DPI. It is
/// 794 CSS pixels wide, where the chrome mockup draws 500 (`PROSE-UI-296`).
#[test]
fn an_a4_page_is_its_printed_width_at_96_dpi() {
    let width = a4().page_width.get();
    assert!((width - 793.7).abs() < 0.1, "{width}");
}

#[test]
fn the_content_box_is_what_the_four_margins_leave() {
    let page = a4();
    let margins = PrintLength::<Mm>::new(40.0).to_doc_px();
    assert!(
        (page.content_width - (page.page_width - margins))
            .abs()
            .get()
            < 0.01
    );
    assert!(
        (page.content_height - (page.page_height - margins))
            .abs()
            .get()
            < 0.01
    );
}

#[test]
fn a_band_taller_than_a_quarter_is_clipped_and_never_grows_the_page() {
    let page = a4();
    let cap = page.band_cap();
    let tall = page.content_height * 4.0;
    let body = page.body_height(tall, tall);
    assert!((body - (page.content_height - cap * 2.0)).abs().get() < 0.01);
    assert!(body >= page.content_height / 2.0);
}

#[test]
fn a_margin_wider_than_the_sheet_leaves_a_content_box_of_zero() {
    let page = PageBox::from_mm(document::PageFormat {
        margin_left: PrintLength::<Mm>::new(500.0),
        margin_top: PrintLength::<Mm>::new(500.0),
        ..document::PageFormat::default()
    });
    assert_eq!(page.content_width, Px::<Doc>::ZERO);
    assert_eq!(page.content_height, Px::<Doc>::ZERO);
    assert_eq!(
        page.body_height(Px::<Doc>::ZERO, Px::<Doc>::ZERO),
        Px::<Doc>::ZERO
    );
}
