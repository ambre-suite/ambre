//! The shape tool, from the creation bar to the board.

use super::*;

/// `CHROME-291`, `TOILE-UI-555`: the arrow of Shapes opens the nine, and a
/// press on Diamond then a drag draws one, selected. Letters go in it. The
/// button keeps the diamond, so one press and a drag draw the next one. A key
/// arms the ellipse. `Delete` and `Ctrl+Z` are the ways back.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_diamond_is_picked_drawn_written_in_and_drawn_again() {
    const CTRL: &str = "\u{e009}";
    const DELETE: &str = "\u{e017}";
    const ESCAPE: &str = "\u{e00c}";
    const BAR: &str = ".ambre-creation-bar";
    let page = Page::new_document("toile").await;
    let (ox, oy) = page.canvas_origin().await;
    let at = |x: f64, y: f64| (ox + x, oy + y);

    press_entry(&page, BAR, "Shapes").await;
    press_entry(&page, "[role=menu]", "Diamond").await;
    page.browser
        .perform(json!([drag(at(200.0, 150.0), at(340.0, 250.0), 8)]))
        .await;
    page.wait_announced("Diamond").await;
    page.focus_canvas().await;
    page.type_keys("Yes").await;
    page.browser.perform(json!([key(ESCAPE)])).await;
    deselect(&page).await;
    click(&page, (270.0, 200.0)).await;
    page.wait_announced("Diamond, Yes").await;

    deselect(&page).await;
    press_entry(&page, BAR, "Diamond").await;
    page.browser
        .perform(json!([drag(at(400.0, 150.0), at(520.0, 250.0), 8)]))
        .await;
    select_all_until(&page, "2 elements selected").await;
    deselect(&page).await;

    page.focus_canvas().await;
    page.browser.perform(json!([key("o")])).await;
    page.browser
        .perform(json!([drag(at(200.0, 300.0), at(320.0, 380.0), 8)]))
        .await;
    page.wait_announced("Ellipse").await;
    page.browser.perform(json!([key(DELETE)])).await;
    select_all_until(&page, "2 elements selected").await;
    chord(&page, &[CTRL], "z").await;
    select_all_until(&page, "3 elements selected").await;
}

/// `TOILE-390`: a shape with no text takes a list from the panel, and a second
/// press takes it off.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_shape_with_no_text_takes_a_list() {
    let page = Page::new_document("toile").await;
    draw_rect(&page, (200.0, 150.0), (340.0, 250.0)).await;
    page.wait_announced("Rectangle").await;
    for on in ["true", "false"] {
        press_entry(&page, PANEL, "Bulleted list").await;
        let shown = format!(
            "return document.querySelector({PANEL:?} + ' button[aria-label=\"Bulleted list\"]') \
               ?.getAttribute('aria-pressed') === {on:?} || null;"
        );
        page.browser.wait_for("the list", &shown, STEP).await;
    }
}
