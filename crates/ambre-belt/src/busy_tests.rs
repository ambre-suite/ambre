use super::*;

/// `BUS-016`: a full command queue reaches the user as a busy notice, and
/// the notice clears once the queue drains.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
#[cfg_attr(
    feature = "firefox",
    ignore = "pauses a worker through the DevTools Protocol, which Firefox does not speak"
)]
async fn a_full_queue_reaches_the_user_as_a_busy_notice() {
    let page = Page::new_document("trame").await;
    // A running Logic thread drains as fast as the keys come.
    clear_cell(&page, FLOOD).await;
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    assert!(
        !toasted(&page, "catching up").await,
        "busy with Logic running"
    );

    let paused = pause_logic(&page).await;
    clear_cell(&page, FLOOD).await;
    page.wait_toast("The document is catching up.").await;
    page.resume_worker(paused).await;
    page.wait_toast("The document is up to date.").await;
}
