use super::*;
use crate::page::key;

/// `CHROME-011`, `CANVAS-058`: an open modal stops the frames, and
/// `CHROME-088`, `CHROME-089`: a real Escape closes it and the frames
/// come back. The palette is the modal, opened with its chord.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
#[cfg_attr(
    feature = "firefox",
    ignore = "installs its draw-call counter through the DevTools Protocol, which Firefox does not speak"
)]
async fn a_modal_stops_the_frames_and_escape_gives_them_back() {
    let page = counted_document("trame").await;
    assert!(draws_over_a_watch(&page).await > 0, "a running loop draws");

    page.focus_canvas().await;
    page.browser
        .perform(json!([{ "type": "key", "id": "keyboard", "actions": [
            { "type": "keyDown", "value": "\u{E009}" },
            { "type": "keyDown", "value": "k" },
            { "type": "keyUp", "value": "k" },
            { "type": "keyUp", "value": "\u{E009}" },
        ]}]))
        .await;
    page.browser
        .wait_for(
            "the palette",
            "const d = document.querySelector('.ambre-palette-modal'); return !!d && d.open;",
            STEP,
        )
        .await;
    // The frame in flight when the modal opened may still present.
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(draws_over_a_watch(&page).await, 0, "the open modal drew");

    page.browser.perform(json!([key("\u{E00C}")])).await;
    page.browser
        .wait_for(
            "the palette closed",
            "const d = document.querySelector('.ambre-palette-modal'); return !!d && !d.open;",
            STEP,
        )
        .await;
    assert_eq!(palette_open(&page).await, json!(false));
    // A loaded machine may be slow over the first frame. A loop left
    // suspended never draws again, so the wait is for one more draw call.
    let closed = draws(&page).await;
    page.browser
        .wait_for(
            "a draw call once the modal closed",
            &format!("return window.beltDraws > {closed};"),
            STEP,
        )
        .await;
}
