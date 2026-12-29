//! A picture of a sheet, from the picker to a file and back.

use std::io::Cursor;

use super::*;

/// A photograph of 40 by 20 pixels, with the words of its camera.
fn photograph() -> Vec<u8> {
    let mut plain = Vec::new();
    image::RgbImage::from_pixel(40, 20, image::Rgb([200, 40, 10]))
        .write_to(&mut Cursor::new(&mut plain), image::ImageFormat::Jpeg)
        .expect("a JPEG");
    let words = b"taken at home";
    let mut file = plain[..2].to_vec();
    file.extend([0xFF, 0xFE, 0, words.len() as u8 + 2]);
    file.extend_from_slice(words);
    file.extend_from_slice(&plain[2..]);
    file
}

/// Waits until the panel shows a picture `width` pixels wide.
async fn wait_width(page: &Page, width: &str) {
    let script = format!(
        "return [...document.querySelectorAll('input')].some(i => \
           i.getAttribute('aria-label') === 'Width' && i.value === {});",
        json!(width)
    );
    page.browser.wait_for("the picture", &script, STEP).await;
}

/// The one picture file the workbook `bytes` holds.
fn picture_of(bytes: Vec<u8>) -> Vec<u8> {
    let book = ambre_xlsx::read(&ambre_core::Payload::new(bytes)).expect("a workbook");
    let mut files = book.workbook.media.iter().flatten();
    let file = files.next().expect("a picture").bytes.as_bytes().to_vec();
    assert!(files.next().is_none(), "one picture");
    file
}

/// `TRAME-UI-403`, `TRAME-IO-135`, `TRAME-IO-137`: a picture the user picks
/// stands selected. It leaves in an Excel file without the words of its
/// camera, and that file brings it back.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_picture_goes_to_a_file_and_comes_back() {
    let page = Page::new_document("trame").await;
    page.arm_picker().await;
    page.command("Insert a picture").await;
    page.pick("photo.jpg", "image/jpeg", &photograph()).await;
    wait_width(&page, "40 px").await;

    page.command("Export Excel workbook").await;
    let (_, bytes) = page.download().await;
    let picture = picture_of(bytes.clone());
    let holds = |needle: &[u8]| picture.windows(needle.len()).any(|w| w == needle);
    assert!(picture.starts_with(&[0xFF, 0xD8]) && !holds(b"taken at home"));

    // Another workbook takes the file, and its picture answers the palette.
    page.open_new("trame").await;
    page.arm_picker().await;
    page.command("Import Excel workbook").await;
    let excel = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
    page.pick("photo.xlsx", excel, &bytes).await;
    page.command("Select the next chart or picture").await;
    wait_width(&page, "40 px").await;
    page.command("Export Excel workbook").await;
    let (_, again) = page.download().await;
    assert_eq!(picture_of(again), picture);
}
