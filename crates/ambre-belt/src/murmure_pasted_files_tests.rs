//! A picture pasted in a channel and one dropped on a thread, in the browser (the Murmure
//! attachments spec, section 3, a pasted file).

use super::*;

const MAGENTA: [u8; 3] = [255, 0, 255];
const CYAN: [u8; 3] = [0, 255, 255];

/// The bytes of a PNG of `color`, 120 pixels wide and `tall` pixels tall.
fn picture(color: [u8; 3], tall: u32) -> Vec<u8> {
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(120, tall, image::Rgb(color))
        .write_to(&mut png, image::ImageFormat::Png)
        .expect("a PNG");
    png.into_inner()
}

/// Hands the picture `png` to the page as the browser does. It is a `drop` on `target`, or a
/// `paste` on the element that holds the focus.
async fn give(page: &Page, target: Option<&str>, png: Vec<u8>) {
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
            json!([target, png]),
        )
        .await;
}

/// The pixels of `color` the canvas `selector` shows: how many, and how far the lowest lies from
/// its foot.
async fn drawn(page: &Page, selector: &str, color: [u8; 3]) -> (usize, u32) {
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
    let region = image::imageops::crop_imm(&shot, at(0), at(1), at(2), at(3)).to_image();
    let rows: Vec<u32> = region
        .enumerate_pixels()
        .filter(|(_, _, pixel)| pixel.0.iter().zip(color).all(|(a, b)| a.abs_diff(b) < 0x20))
        .map(|(_, y, _)| y)
        .collect();
    let lowest = rows.iter().max().copied().unwrap_or(0);
    (rows.len(), region.height() - lowest)
}

/// Waits until `page` paints a preview of `color` in the canvas `selector`: a thousand pixels of
/// it, more than any mark of the page.
async fn wait_preview(page: &Page, selector: &str, color: [u8; 3]) {
    let deadline = std::time::Instant::now() + STEP;
    loop {
        let (count, _) = drawn(page, selector, color).await;
        if count > 1000 {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "no preview of {color:?} in {selector}: {count} pixels"
        );
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
}

/// Waits until the picture of `color` in the canvas `selector` ends where the composer starts. It
/// crosses that edge, and the composer covers the rest of it.
async fn wait_cut_by_the_composer(page: &Page, selector: &str, color: [u8; 3]) {
    let deadline = std::time::Instant::now() + STEP;
    loop {
        let (_, foot) = drawn(page, selector, color).await;
        if (75..125).contains(&foot) {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the picture ends {foot} pixels over the foot of {selector}"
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
    let relay = Arc::new(Relay::start().await);
    let (ada, bob) = (user(), user());
    let ada_page = murmure(Arc::clone(&relay), &ada).await;
    let bob_page = murmure(Arc::clone(&relay), &bob).await;
    space_with_channel(&ada_page, "Belt", "general", &bob, &bob_page).await;
    open(&bob_page, "general").await;

    take_keys(&ada_page, CHANNEL).await;
    give(&ada_page, None, picture(MAGENTA, 120)).await;
    send(&ada_page, CHANNEL, "A screenshot").await;
    wait_preview(&ada_page, CHANNEL, MAGENTA).await;
    wait_preview(&bob_page, CHANNEL, MAGENTA).await;

    open_thread(&ada_page, "A screenshot").await;
    give(&ada_page, Some(THREAD), picture(CYAN, 120)).await;
    send(&ada_page, THREAD, "And its answer").await;
    wait_preview(&ada_page, THREAD, CYAN).await;
}

/// `MURMURE-934`, `CANVAS-114`: pictures taller than the list end at the composer. In a channel
/// they cross that edge once the reader scrolls up, and in a thread the root crosses it at once.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_tall_picture_ends_at_the_composer() {
    let relay = Arc::new(Relay::start().await);
    let (ada, bob) = (user(), user());
    let page = murmure(Arc::clone(&relay), &ada).await;
    let bob_page = murmure(Arc::clone(&relay), &bob).await;
    space_with_channel(&page, "Belt", "general", &bob, &bob_page).await;

    take_keys(&page, CHANNEL).await;
    for _ in 0..3 {
        give(&page, None, picture(MAGENTA, 400)).await;
    }
    send(&page, CHANNEL, "Tall").await;
    wait_preview(&page, CHANNEL, MAGENTA).await;
    page.browser
        .script(
            "document.querySelector(arguments[0]).dispatchEvent(new WheelEvent('wheel', \
             { deltaY: -250, bubbles: true, cancelable: true, clientX: 600, clientY: 300 }));",
            json!([CHANNEL]),
        )
        .await;
    wait_cut_by_the_composer(&page, CHANNEL, MAGENTA).await;

    open_thread(&page, "Tall").await;
    wait_preview(&page, THREAD, MAGENTA).await;
    wait_cut_by_the_composer(&page, THREAD, MAGENTA).await;
}
