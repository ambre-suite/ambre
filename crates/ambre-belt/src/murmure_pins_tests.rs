//! The pinned messages on the real relay (the Murmure pins spec). One user
//! pins from the menu of a message, and another one reads the list.

use super::message_link::menu_row;
use super::private_channel::tap;
use super::*;

/// Waits until the open list of pins shows `texts`, newest first.
async fn wait_pins(page: &Page, texts: &[&str]) {
    page.browser
        .wait_for(
            &format!("the pins {texts:?}"),
            &format!(
                "return !!document.querySelector('.murmure-pins') && \
                 JSON.stringify([...document.querySelectorAll('.murmure-pin-text')] \
                   .map(e => e.textContent)) === JSON.stringify({});",
                json!(texts)
            ),
            STEP,
        )
        .await;
}

/// Waits until the header counts `count` pins.
async fn wait_count(page: &Page, count: &str) {
    page.browser
        .wait_for(
            &format!("{count} pins in the header"),
            &format!(
                "return document.querySelector('.murmure-pins-toggle') \
                   ?.getAttribute('aria-label') === 'Pinned messages, {count}';"
            ),
            STEP,
        )
        .await;
}

/// `MURMURE-340`, `MURMURE-343`, `MURMURE-345`, `MURMURE-781`: Ada pins two
/// messages from their menu. Bob's header counts them, and his list shows them
/// newest first, after a reload too. She unpins one from the list, and it
/// leaves his.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_message_pinned_from_its_menu_shows_to_every_member() {
    let relay = Arc::new(Relay::start().await);
    let (ada, bob) = (user(), user());
    let ada_page = murmure(Arc::clone(&relay), &ada).await;
    let bob_page = murmure(Arc::clone(&relay), &bob).await;
    space_with_channel(&ada_page, "Belt", "general", &bob, &bob_page).await;
    open(&bob_page, "general").await;
    send(&ada_page, CHANNEL, "Room 4").await;
    menu_row(&ada_page, "Room 4", "Pin to the channel").await;
    wait_count(&ada_page, "1").await;
    send(&ada_page, CHANNEL, "At nine").await;
    menu_row(&ada_page, "At nine", "Pin to the channel").await;

    wait_count(&bob_page, "2").await;
    tap(&bob_page, ".murmure-pins-toggle").await;
    wait_pins(&bob_page, &["At nine", "Room 4"]).await;
    follow(&bob_page, "/murmure").await;
    open(&bob_page, "general").await;
    wait_count(&bob_page, "2").await;
    tap(&bob_page, ".murmure-pins-toggle").await;
    wait_pins(&bob_page, &["At nine", "Room 4"]).await;

    tap(&ada_page, ".murmure-pins-toggle").await;
    wait_pins(&ada_page, &["At nine", "Room 4"]).await;
    tap(&ada_page, ".murmure-pinned .murmure-pin-unpin").await;
    wait_pins(&ada_page, &["Room 4"]).await;
    wait_pins(&bob_page, &["Room 4"]).await;
}
