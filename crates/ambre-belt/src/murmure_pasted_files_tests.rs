//! A picture pasted in a channel and one dropped on a thread, in the browser (the Murmure
//! attachments spec, section 3, a pasted file).

use super::*;

/// The bytes of a square PNG of `color`.
fn square(color: [u8; 3]) -> Vec<u8> {
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(120, 120, image::Rgb(color))
        .write_to(&mut png, image::ImageFormat::Png)
        .expect("a PNG");
    png.into_inner()
}

/// Hands a picture of `color` to the page as the browser does. It is a `drop` on `target`, or a
/// `paste` on the element that holds the focus.
async fn give(page: &Page, target: Option<&str>, color: [u8; 3]) {
    page.browser
        .script(
            // Firefox takes no transfer in the constructor of a clipboard event.
            "const [selector, bytes] = arguments; \
             const data = new DataTransfer(); \
             data.items.add(new File([new Uint8Array(bytes)], 'image.png', { type: 'image/png' })); \
             const init = { bubbles: true, cancelable: true }; \
             if (selector) { \
               const target = document.querySelector(selector); \
               for (const kind of ['dragover', 'drop']) \
                 target.dispatchEvent(new DragEvent(kind, { ...init, dataTransfer: data })); \
             } else { \
               const paste = new ClipboardEvent('paste', init); \
               Object.defineProperty(paste, 'clipboardData', { value: data }); \
               document.activeElement.dispatchEvent(paste); \
             }",
            json!([target, square(color)]),
        )
        .await;
}

/// Waits until `page` paints a preview of `color` in the canvas `selector`: a thousand pixels of
/// it, more than any mark of the page.
async fn wait_preview(page: &Page, selector: &str, color: [u8; 3]) {
    let deadline = std::time::Instant::now() + STEP;
    loop {
        let rect = page
            .browser
            .script(
                "const r = document.querySelector(arguments[0]).getBoundingClientRect(); \
                 return [r.left, r.top, r.width, r.height].map(Math.floor);",
                json!([selector]),
            )
            .await;
        let at = |i: usize| rect[i].as_u64().unwrap_or(0) as u32;
        let shot = image::load_from_memory(&page.browser.screenshot().await)
            .expect("a PNG screenshot")
            .to_rgb8();
        let drawn = image::imageops::crop_imm(&shot, at(0), at(1), at(2), at(3))
            .to_image()
            .pixels()
            .filter(|pixel| pixel.0.iter().zip(color).all(|(a, b)| a.abs_diff(b) < 0x20))
            .count();
        if drawn > 1000 {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "no preview of {color:?} in {selector}: {drawn} pixels"
        );
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
}

/// `MURMURE-926`, `MURMURE-930`: a screenshot pasted in a channel, sent by the Enter that follows
/// at once, shows in its message on both screens. `MURMURE-927`: a picture dropped on the panel of
/// a thread leaves with the reply, and shows in the thread.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_pasted_picture_and_a_dropped_one_reach_their_messages() {
    const MAGENTA: [u8; 3] = [255, 0, 255];
    const CYAN: [u8; 3] = [0, 255, 255];
    let relay = Arc::new(Relay::start().await);
    let (ada, bob) = (user(), user());
    let ada_page = murmure(Arc::clone(&relay), &ada).await;
    let bob_page = murmure(Arc::clone(&relay), &bob).await;
    space_with_channel(&ada_page, "Belt", "general", &bob, &bob_page).await;
    open(&bob_page, "general").await;

    take_keys(&ada_page, CHANNEL).await;
    give(&ada_page, None, MAGENTA).await;
    send(&ada_page, CHANNEL, "A screenshot").await;
    wait_preview(&ada_page, CHANNEL, MAGENTA).await;
    wait_preview(&bob_page, CHANNEL, MAGENTA).await;

    open_thread(&ada_page, "A screenshot").await;
    give(&ada_page, Some(THREAD), CYAN).await;
    send(&ada_page, THREAD, "And its answer").await;
    wait_preview(&ada_page, THREAD, CYAN).await;
}
