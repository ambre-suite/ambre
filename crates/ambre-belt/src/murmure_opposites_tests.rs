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

/// Picks `level` in the notifications of the open channel, from the bell of its header.
async fn choose_level(page: &Page, level: &str) {
    press_header(page, ".murmure-notify-toggle").await;
    let row = format!("dialog[open] .murmure-level[data-level={level}]");
    private_channel::tap(page, &row).await;
    private_channel::tap(page, ".murmure-levels-close").await;
}

/// Waits until the bell of the header names the level `words`.
async fn level_reads(page: &Page, words: &str) {
    page.browser
        .wait_for(
            &format!("the bell that says {words}"),
            &format!(
                "const b = document.querySelector('.murmure-channel-header .murmure-notify-toggle'); \
                 return b?.getAttribute('aria-label') === 'Notifications: {words}';"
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

/// `MURMURE-943`: a member silences a channel and marks a message unread. Each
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

    level_reads(&page, "Every message").await;
    choose_level(&page, "none").await;
    level_reads(&page, "Nothing").await;
    come_back(&page).await;
    open(&page, "general").await;
    level_reads(&page, "Nothing").await;
    choose_level(&page, "all").await;
    level_reads(&page, "Every message").await;

    read_latest(&page, CHANNEL, "First words").await;
    menu_action(&page, "Mark unread").await;
    leave_pane(&page).await;
    unread(&page, "general", true).await;
    come_back(&page).await;
    unread(&page, "general", true).await;
    open(&page, "general").await;
    unread(&page, "general", false).await;
}

/// Writes `words` to the whole open channel. The Enter that picks the keyword waits for the list
/// of names, which opens on the next frame: an earlier one sends the bare text.
pub(super) async fn mention_everyone(page: &Page, words: &str) {
    let keys = |text: &str| text.chars().map(String::from).collect::<Vec<_>>();
    take_keys(page, CHANNEL).await;
    for key in keys("@channel") {
        press(page, &[&key]).await;
    }
    page.browser
        .wait_for(
            "the list of names",
            "return !!document.querySelector('.murmure-mention-list [aria-selected=true]');",
            STEP,
        )
        .await;
    press(page, &[ENTER]).await;
    for key in keys(words) {
        press(page, &[&key]).await;
    }
    press(page, &[ENTER]).await;
}

/// `MURMURE-1014`, `MURMURE-298`: Ada sets a channel to Nothing and reads another place. Bob
/// writes to the whole channel, from the list of names. Her sidebar still counts the mention.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_channel_at_nothing_still_counts_a_mention() {
    let relay = Arc::new(Relay::start().await);
    let (ada, bob) = (user(), user());
    let page = murmure(Arc::clone(&relay), &ada).await;
    let other = murmure(relay, &bob).await;
    space_with_channel(&page, "Belt", "general", &bob, &other).await;
    open(&other, "general").await;
    open(&page, "general").await;
    choose_level(&page, "none").await;
    level_reads(&page, "Nothing").await;
    leave_pane(&page).await;

    mention_everyone(&other, "come").await;
    page.browser
        .wait_for(
            "the mention counted",
            &format!(
                "return ({}).querySelector('.murmure-mention-badge')?.textContent === '1';",
                entry_js("general")
            ),
            STEP,
        )
        .await;
}
