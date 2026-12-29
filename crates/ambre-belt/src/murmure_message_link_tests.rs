//! A link to a message on the real relay (the Murmure message links spec).
//! One user copies it from the menu, and another one opens it.

use super::private_channel::{create_private, tap};
use super::*;

/// Presses the row `label` in the menu of the newest message, which holds
/// `text`. The keyboard opens the menu, and the mouse presses its row.
pub(super) async fn menu_row(page: &Page, text: &str, label: &str) {
    // The focus may rest on the message before it, from the last menu.
    read_until_after(page, text, |h| h.contains(text), STEP, &[UP, DOWN]).await;
    // The read may be the news of the message, with the focus still on the one
    // before it. From the newest, Down stays.
    press(page, &[DOWN]).await;
    open_menu(page).await;
    let label = Value::String(label.to_owned());
    let at = page
        .browser
        .wait_for(
            &format!("the row {label} of the menu"),
            &format!(
                "const b = [...document.querySelectorAll('.ambre-ctx-item')] \
                   .find(e => e.textContent.includes({label})); if (!b) return false; \
                 const r = b.getBoundingClientRect(); \
                 return [r.x + r.width / 2, r.y + r.height / 2];"
            ),
            STEP,
        )
        .await;
    let at = (
        at[0].as_f64().expect("an abscissa"),
        at[1].as_f64().expect("an ordinate"),
    );
    page.browser.perform(json!([drag(at, at, 0)])).await;
}

/// Copies the link of the message that holds `text`, from its menu, and
/// answers what the clipboard then holds.
async fn copy_link(page: &Page, text: &str) -> String {
    menu_row(page, text, "Copy link").await;
    page.browser
        .wait_for(
            "the copy said",
            "return [...document.querySelectorAll('.ambre-toast')] \
               .some(e => e.textContent.includes('Link copied.'));",
            STEP,
        )
        .await;
    page.browser.permit("clipboard-read").await;
    let held = page
        .browser
        .script_async(
            "const done = arguments[0]; \
             navigator.clipboard.readText().then(done).catch(e => done('refused: ' + e.name));",
            json!([]),
        )
        .await;
    held.as_str().expect("the text of the clipboard").to_owned()
}

/// Opens the link `address` of the page of another user, as a paste in the
/// address bar does, on the origin of `page`.
async fn paste(page: &Page, address: &str) {
    let at = address.find("/murmure#").expect("the address of a message");
    let (_, link) = address.split_at(at);
    follow(page, link).await;
}

/// Waits for the page of a link that does not open, titled `title`.
async fn wait_page(page: &Page, title: &str) {
    page.browser
        .wait_for(
            &format!("the page titled {title:?}"),
            &format!(
                "return document.querySelector('.murmure-link-page h2')?.textContent === {};",
                Value::String(title.to_owned())
            ),
            STEP,
        )
        .await;
}

/// Waits until the content shows the channel `name`.
async fn wait_channel(page: &Page, name: &str) {
    page.browser
        .wait_for(
            &format!("the channel {name}"),
            &format!(
                "return document.querySelector('.murmure-channel-name')?.textContent === {};",
                Value::String(name.to_owned())
            ),
            STEP,
        )
        .await;
}

/// `MURMURE-349`, `MURMURE-351`, `MURMURE-354`: Ada copies the link of a
/// message from its menu, and writes on. Bob pastes it: his page opens the
/// channel, and what he has not read stays unread until he presses. A channel
/// he has not joined is offered, and joining it opens it (`MURMURE-942`). One
/// he is not a member of is refused, and never named (`MURMURE-352`).
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_copied_link_opens_its_channel_for_its_members_alone() {
    let relay = Arc::new(Relay::start().await);
    let (ada, bob) = (user(), user());
    let ada_page = murmure(Arc::clone(&relay), &ada).await;
    let bob_page = murmure(Arc::clone(&relay), &bob).await;
    space_with_channel(&ada_page, "Belt", "general", &bob, &bob_page).await;
    open(&bob_page, "general").await;
    leave_pane(&bob_page).await;
    send(&ada_page, CHANNEL, "The one to read").await;
    let address = copy_link(&ada_page, "The one to read").await;
    send(&ada_page, CHANNEL, "And one more").await;
    wait_unread(&bob_page, "general", 2).await;

    paste(&bob_page, &address).await;
    wait_channel(&bob_page, "general").await;
    wait_unread(&bob_page, "general", 2).await;
    read_latest(&bob_page, CHANNEL, "And one more").await;
    let read = format!(
        "const e = {}; return !!e && !e.querySelector('.murmure-count');",
        entry_js("general")
    );
    bob_page
        .browser
        .wait_for("the channel read after a press", &read, STEP)
        .await;

    create_public_channel(&ada_page, "random").await;
    open(&ada_page, "random").await;
    send(&ada_page, CHANNEL, "Join us").await;
    let address = copy_link(&ada_page, "Join us").await;
    paste(&bob_page, &address).await;
    wait_page(&bob_page, "You have not joined #random").await;
    tap(&bob_page, ".murmure-link-join").await;
    wait_channel(&bob_page, "random").await;
    // The offer covers the list until the relay takes the join.
    let gone = "return !document.querySelector('.murmure-link-page');";
    bob_page
        .browser
        .wait_for("the offer gone", gone, STEP)
        .await;
    read_latest(&bob_page, CHANNEL, "Join us").await;

    create_private(&ada_page, "budget").await;
    send(&ada_page, CHANNEL, "Between us").await;
    let address = copy_link(&ada_page, "Between us").await;
    paste(&bob_page, &address).await;
    wait_page(&bob_page, "You cannot open this message").await;
}
