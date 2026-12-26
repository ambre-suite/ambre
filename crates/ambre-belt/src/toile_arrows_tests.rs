//! The arrow tool, from the creation bar to the board.

use super::*;

/// `TOILE-UI-558`, `TOILE-UI-559`, `TOILE-UI-561`: a user picks the elbow
/// and joins two shapes. The bar turns the arrow into a curve and adds a head
/// at its start. `Enter` writes on it. `Delete` and `Ctrl+Z` are the ways back.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn an_arrow_is_drawn_bent_turned_and_captioned() {
    const CTRL: &str = "\u{e009}";
    const DELETE: &str = "\u{e017}";
    const ENTER: &str = "\u{e007}";
    const ESCAPE: &str = "\u{e00c}";
    const BAR: &str = ".ambre-creation-bar";
    const CONTEXT: &str = ".ambre-selbar";
    let page = Page::new_document("toile").await;
    let (ox, oy) = page.canvas_origin().await;
    let at = |x: f64, y: f64| (ox + x, oy + y);

    for x in [160.0, 480.0] {
        page.focus_canvas().await;
        page.browser.perform(json!([key("o")])).await;
        page.browser
            .perform(json!([drag(at(x, 180.0), at(x + 120.0, 280.0), 8)]))
            .await;
        page.wait_announced("Ellipse").await;
        // A key over a selected shape writes in it.
        deselect(&page).await;
    }
    press_entry(&page, BAR, "Kinds of arrow").await;
    press_entry(&page, "[role=menu]", "Elbow arrow").await;
    page.browser
        .perform(json!([drag(at(220.0, 230.0), at(540.0, 230.0), 8)]))
        .await;
    page.wait_announced("Arrow").await;
    wait_pressed(&page, CONTEXT, "Elbow line", "true").await;
    wait_pressed(&page, CONTEXT, "Arrowhead at the end", "true").await;
    press_entry(&page, CONTEXT, "Curved line").await;
    wait_pressed(&page, CONTEXT, "Curved line", "true").await;
    press_entry(&page, CONTEXT, "Arrowhead at the start").await;
    wait_pressed(&page, CONTEXT, "Arrowhead at the start", "true").await;

    page.focus_canvas().await;
    page.browser.perform(json!([key(ENTER)])).await;
    page.type_keys("yes").await;
    page.browser.perform(json!([key(ESCAPE)])).await;
    deselect(&page).await;
    click_until(&page, (380.0, 230.0), "Arrow, yes").await;

    page.browser.perform(json!([key(DELETE)])).await;
    page.wait_announced("Nothing selected").await;
    chord(&page, &[CTRL], "z").await;
    // The arrow is back. A press half-way along it selects it.
    click_until(&page, (380.0, 230.0), "Arrow, yes").await;
}

/// Presses the board at `at` until it says `text`. The presses stand further
/// apart than the two of a double press.
async fn click_until(page: &Page, at: (f64, f64), text: &str) {
    let deadline = std::time::Instant::now() + STEP;
    loop {
        click(page, at).await;
        tokio::time::sleep(std::time::Duration::from_millis(700)).await;
        let heard = page.announced().await;
        if heard == text {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the board said {heard:?}, not {text:?}"
        );
    }
}

/// Waits until the control `label` of `region` reads `pressed`.
pub(super) async fn wait_pressed(page: &Page, region: &str, label: &str, pressed: &str) {
    page.browser
        .wait_for(
            &format!("{label} pressed {pressed}"),
            &format!(
                "const b = document.querySelector({region:?} + ' [aria-label=\"{label}\"]'); \
                 return b?.getAttribute('aria-pressed') === {pressed:?};"
            ),
            STEP,
        )
        .await;
}
