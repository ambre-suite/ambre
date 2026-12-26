use crate::page::Page;
use crate::toile::tests::{deselect, draw_rect, select_all_until};

/// `ARCH-082`: in one session, a CSV import and a PDF export complete
/// through the converter modules. Neither instance links a CSV reader or a
/// PDF writer (`ARCH-078`). So each file can only come from a module the
/// Sync worker fetched and checked. The import loads the tables module,
/// and the export loads the PDF module beside it. The converter thread
/// writes the deck (`ARCH-124`).
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn a_csv_import_and_a_pdf_export_run_through_the_fetched_module() {
    let page = Page::new_document("trame").await;
    page.arm_picker().await;
    page.command("Import CSV").await;
    page.pick("one.csv", "text/csv", b"a,b\n1,2\n").await;
    page.wait_toast("Imported 2 rows and 2 columns").await;

    page.open_new("toile").await;
    draw_rect(&page, (300.0, 200.0), (420.0, 300.0)).await;
    page.export_with_options("Export deck as PDF").await;
    let (name, bytes) = page.download().await;
    assert!(name.ends_with(".pdf"), "{name}");
    assert!(bytes.starts_with(b"%PDF-"), "a PDF header");
}

/// `ARCH-097`: in the served build, a JPEG dropped on a
/// board lands, its colour on screen. Main links no JPEG decoder
/// (`ARCH-078`), so the thumbnail can only come from the images module
/// that the converter thread loaded beside the Logic thread.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_jpeg_drop_lands_through_the_converter_thread() {
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 95)
        .encode_image(&image::RgbImage::from_pixel(120, 120, image::Rgb(MAGENTA)))
        .expect("a JPEG");
    the_drop_shows_its_picture("one.jpg", "image/jpeg", &jpeg).await;
}

/// `ARCH-116`: the same for a PNG. Main links no PNG decoder for a file
/// either (`ARCH-078`).
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_png_drop_lands_through_the_converter_thread() {
    let mut png = Vec::new();
    image::RgbImage::from_pixel(120, 120, image::Rgb(MAGENTA))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .expect("a PNG");
    the_drop_shows_its_picture("one.png", "image/png", &png).await;
}

/// The colour of the pictures these tests drop.
const MAGENTA: [u8; 3] = [255, 0, 255];

/// Drop `file`, a magenta square, on a new board and wait for its colour.
async fn the_drop_shows_its_picture(name: &str, mime: &str, file: &[u8]) {
    let page = Page::new_document("toile").await;
    page.drop_file((300.0, 200.0), name, mime, file).await;
    select_all_until(&page, "Image").await;
    // The selection tints the picture: read its colour with none.
    deselect(&page).await;
    let deadline = std::time::Instant::now() + crate::page::STEP;
    loop {
        let seen = page.color_at((300.0, 200.0)).await;
        if seen.iter().zip(MAGENTA).all(|(s, m)| s.abs_diff(m) <= 16) {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the board shows {seen:?} where the picture is"
        );
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
}
