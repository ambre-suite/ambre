//! What a member does to a channel, they take back by a control, after the
//! page is loaded again.
//!
//! These pairs live in the header, the sidebar and the account, which only a
//! page holds. The pairs of a message run on the native rig of the view.

use super::*;
use crate::murmure_shots::tests::menu_action;

/// Loads Murmure again, as a user who comes back does: no link, no channel shown.
/// The page says nowhere that the relay took a setting, so the user leaves it time.
async fn come_back(page: &Page) {
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    page.browser
        .goto(&format!("{}/murmure/{}", page.origin, uuid::Uuid::now_v7()))
        .await;
}

/// Waits until the mute control of the header says it is `pressed`.
async fn muted(page: &Page, pressed: bool) {
    page.browser
        .wait_for(
            &format!("the mute of the channel pressed: {pressed}"),
            &format!(
                "const b = document.querySelector('.murmure-channel-header .murmure-mute-toggle'); \
                 return !!b && b.getAttribute('aria-pressed') === '{pressed}';"
            ),
            STEP,
        )
        .await;
}

/// Waits until the entry `name` of the sidebar says that it holds something
/// unread, or nothing. A page just loaded shows the mark of the relay, before
/// it counts the messages (`MURMURE-119`).
async fn unread(page: &Page, name: &str, unread: bool) {
    page.browser
        .wait_for(
            &format!("{name} unread: {unread}"),
            &format!(
                "const e = {}; \
                 return !!e && !!e.querySelector('.murmure-count, .murmure-mark') === {unread};",
                entry_js(name)
            ),
            STEP,
        )
        .await;
}

/// `MURMURE-943`: a member mutes a channel and marks a message unread. Each
/// act holds after the page is loaded again, and the opposite one ends it.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_mute_and_an_unread_mark_are_taken_back_after_a_reload() {
    let relay = Arc::new(Relay::start().await);
    let (ada, bob) = (user(), user());
    let ada_page = murmure(Arc::clone(&relay), &ada).await;
    let page = murmure(Arc::clone(&relay), &bob).await;
    space_with_channel(&ada_page, "Belt", "general", &bob, &page).await;
    send(&ada_page, CHANNEL, "First words").await;
    open(&page, "general").await;

    muted(&page, false).await;
    press_header(&page, ".murmure-mute-toggle").await;
    muted(&page, true).await;
    come_back(&page).await;
    open(&page, "general").await;
    muted(&page, true).await;
    press_header(&page, ".murmure-mute-toggle").await;
    muted(&page, false).await;

    read_latest(&page, CHANNEL, "First words").await;
    menu_action(&page, "Mark unread").await;
    leave_pane(&page).await;
    unread(&page, "general", true).await;
    come_back(&page).await;
    unread(&page, "general", true).await;
    open(&page, "general").await;
    unread(&page, "general", false).await;
}
