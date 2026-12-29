//! One shape made of two, from the bar of the selection to the board.

use super::*;

/// `TOILE-FEAT-018`, `TOILE-383`, `TOILE-UI-603`: Unite makes one shape of two, selected. A
/// drag then takes its ink along, so the shape shows where it is dropped and
/// no more where it was. `Ctrl+Z` twice brings the two rectangles back.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn two_shapes_become_one_that_moves_with_its_ink() {
    const CTRL: &str = "\u{e009}";
    const BAR: &str = ".ambre-selbar";
    let page = Page::new_document("toile").await;
    draw_rect(&page, (180.0, 300.0), (260.0, 380.0)).await;
    draw_rect(&page, (240.0, 300.0), (320.0, 380.0)).await;
    select_all_until(&page, "2 elements selected").await;
    press_entry(&page, BAR, "Combine").await;
    press_entry(&page, ".toile-combine-popover", "Unite").await;
    page.wait_announced("Path").await;

    let (ox, oy) = page.canvas_origin().await;
    page.browser
        .perform(json!([drag(
            (ox + 200.0, oy + 340.0),
            (ox + 500.0, oy + 340.0),
            8
        )]))
        .await;
    deselect(&page).await;
    let white = [255, 255, 255];
    let deadline = std::time::Instant::now() + STEP;
    loop {
        let (old, new) = (
            page.color_at((200.0, 330.0)).await,
            page.color_at((500.0, 330.0)).await,
        );
        if new == white && old != white {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the old place shows {old:?} and the new one {new:?}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    click(&page, (500.0, 340.0)).await;
    page.wait_announced("Path").await;
    deselect(&page).await;

    chord(&page, &[CTRL], "z").await;
    chord(&page, &[CTRL], "z").await;
    select_all_until(&page, "2 elements selected").await;
}
