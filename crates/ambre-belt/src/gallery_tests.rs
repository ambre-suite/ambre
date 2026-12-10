use super::*;

/// `CHROME-223`: every primitive of the gallery and the frame of the
/// panel, in each state, light and dark, keep the look a reviewer last
/// accepted. The snapshot is the record; `cargo insta review` accepts it.
#[tokio::test]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a Trunk build with chrome-gallery and a chromedriver; run just test-browser"
)]
#[cfg_attr(
    feature = "firefox",
    ignore = "forcing a pseudo-state is the DevTools Protocol, which Firefox does not speak"
)]
async fn the_gallery_keeps_the_look_a_reviewer_accepted() {
    let browser = open_gallery().await;
    browser.cdp("DOM.enable", json!({})).await;
    browser.cdp("CSS.enable", json!({})).await;
    let mut lines = record(&browser, "light").await;
    lines.extend(record(&browser, "dark").await);
    insta::assert_snapshot!("gallery", lines.join("\n"));
}

/// Writes a screenshot of each application's panel, at a device scale of
/// 2, light and dark, for a person to look at. It asserts nothing: CI
/// keeps the files as an artifact and compares none of them.
#[tokio::test]
#[ignore = "writes screenshots for a person; CI runs it apart and keeps the files"]
async fn write_the_screenshots_of_the_three_panels() {
    use std::sync::Arc;

    use crate::page::Page;
    use crate::relay::Relay;

    let dir = shots_dir();
    let relay = Arc::new(Relay::start().await);
    for theme in ["light", "dark"] {
        let page = Page::home(Arc::clone(&relay)).await;
        page.browser
            .cdp(
                "Emulation.setDeviceMetricsOverride",
                json!({ "width": 1280, "height": 800, "deviceScaleFactor": 2, "mobile": false }),
            )
            .await;
        page.browser
            .cdp(
                "Emulation.setEmulatedMedia",
                json!({ "features": [{ "name": "prefers-color-scheme", "value": theme }] }),
            )
            .await;
        page.browser.goto(&format!("{}/", page.origin)).await;
        page.sign_in(&format!("shots-{}", uuid::Uuid::new_v4()))
            .await;
        for kind in ["prose", "trame", "toile"] {
            page.open_new(kind).await;
            page.browser
                .wait_for(
                    "the panel",
                    "return !!document.querySelector('.ambre-ctx-panel .ambre-ctx-head');",
                    STEP,
                )
                .await;
            let png = page.browser.screenshot().await;
            std::fs::write(dir.join(format!("{kind}-{theme}.png")), png)
                .expect("a screenshot written");
        }
    }
}
