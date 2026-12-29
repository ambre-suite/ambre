//! A deck started from an empty board, by the frame tool and by New slide.

use super::*;

/// `TOILE-UI-549`, `TOILE-UI-551`, `TOILE-UI-552`, `TOILE-375`: `F` and a drag
/// draw a frame that takes the rectangle inside it, so a drag of the frame
/// moves both. `Ctrl+M`, the entry of Insert and the 4:3 shape of the Slides
/// section each add a slide. `Ctrl+Z` and `Delete` are the ways back.
/// A press on Insert just after a selection opens its menu (`CHROME-752`).
///
/// Firefox mutes the tab on a `Ctrl+M` the page leaves it, and no driver reads
/// that. The test reads instead that the page kept the key.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_frame_is_drawn_and_a_slide_is_added_from_the_keys() {
    const CTRL: &str = "\u{e009}";
    const DELETE: &str = "\u{e017}";
    let page = Page::new_document("toile").await;
    draw_rect(&page, (300.0, 220.0), (360.0, 260.0)).await;
    deselect(&page).await;

    page.browser.perform(json!([key("f")])).await;
    page.browser
        .wait_for(
            "the frame tool",
            "return document.getElementById('ambre-canvas').style.cursor === 'crosshair';",
            STEP,
        )
        .await;
    let (ox, oy) = page.canvas_origin().await;
    let at = |x: f64, y: f64| (ox + x, oy + y);
    page.browser
        .perform(json!([drag(at(200.0, 150.0), at(460.0, 330.0), 8)]))
        .await;
    page.wait_announced("Frame").await;

    // The frame leaves with the rectangle, so the place it had is empty.
    page.browser
        .perform(json!([drag(at(230.0, 300.0), at(330.0, 400.0), 8)]))
        .await;
    deselect(&page).await;
    click(&page, (430.0, 340.0)).await;
    page.wait_announced("Rectangle").await;
    page.browser.perform(json!([key(DELETE)])).await;
    page.wait_announced("Nothing selected").await;
    select_all_until(&page, "Frame").await;

    page.browser
        .script(
            "window.addEventListener('keydown', e => { \
               if (e.key === 'm') window.keptKey = e.defaultPrevented; });",
            json!([]),
        )
        .await;
    page.focus_canvas().await;
    chord(&page, &[CTRL], "m").await;
    select_all_until(&page, "2 elements selected").await;
    let kept = page
        .browser
        .script("return window.keptKey;", json!([]))
        .await;
    assert_eq!(kept, json!(true), "the browser also took the chord");

    press_entry(&page, ".ambre-creation-bar", "Insert").await;
    press_entry(&page, "[role=menu]", "New slide").await;
    page.wait_announced("Frame").await;
    select_all_until(&page, "3 elements selected").await;

    deselect(&page).await;
    // The section reads the deck once it shows, and its rows move the button.
    page.browser
        .wait_for(
            "the three slides of the section",
            "return document.querySelectorAll('.toile-slide-row').length === 3 || null;",
            STEP,
        )
        .await;
    press_entry(&page, PANEL, "Shape of the new slide").await;
    press_entry(&page, ".toile-new-slide-list", "Standard, 4:3").await;
    page.wait_announced("Frame").await;
    select_all_until(&page, "4 elements selected").await;
    chord(&page, &[CTRL], "z").await;
    select_all_until(&page, "3 elements selected").await;
}
