use std::sync::Arc;
use std::time::Duration;

use serde_json::json;

use crate::gate::Gate;
use crate::page::{Page, STEP};
use crate::prose::tests::leave::click_shown;
use crate::prose::tests::{chord, click_page, type_text, wait_counted, wait_markdown};
use crate::reader::tests::{PAST_THE_MARK, member};
use crate::relay::Relay;
use crate::toile::tests::{deselect, draw_rect, open_board_of};

/// What the page says while the relay fails to take the edits.
const RETRIES: &str = "Ambre sends them as soon as the server takes them.";
/// What it says once the relay refused the edits of a user who only reads now.
const BARRED: &str = "Copy them if you need them.";
/// What it says to a member the owner removed.
const REMOVED: &str = "You no longer have access to this document.";
/// Past the six failures after which the page says so, 31 s apart in all, and
/// past the next retry (`ambre-spec-budgets.md`).
const PAST_THE_RETRIES: Duration = Duration::from_secs(75);

/// Waits until the header of `page` says, or no longer says, Not saved.
async fn wait_not_saved(page: &Page, says: bool, within: Duration) {
    page.browser
        .wait_for(
            &format!("a header where Not saved shows: {says}"),
            &format!(
                "const s = document.querySelector('.ambre-sync'); \
                 return !!s && s.textContent.includes('Not saved') === {says};"
            ),
            within,
        )
        .await;
}

/// Waits until the header of `page` reads Synced. A page whose link dropped
/// waits longer before each new try.
async fn wait_synced(page: &Page) {
    page.browser
        .wait_for(
            "a page that syncs",
            "return document.querySelector('.ambre-sync')?.textContent.includes('Synced');",
            PAST_THE_RETRIES,
        )
        .await;
}

/// Waits until no notice of `page` reads `text`.
async fn wait_gone(page: &Page, text: &str) {
    page.browser
        .wait_for(
            &format!("no notice {text:?}"),
            &format!(
                "return ![...document.querySelectorAll('.ambre-toast')]\
                 .some(t => t.textContent.includes({}));",
                json!(text)
            ),
            STEP,
        )
        .await;
}

/// A document of Prose on `relay` that reads "Ada", open on the pages of its
/// owner and of an editor. Answers both pages and the name of the editor.
async fn two_pages(relay: Relay) -> (Page, Page, String) {
    let ada = Page::home(Arc::new(relay)).await;
    ada.sign_in(&format!("belt-{}", uuid::Uuid::new_v4())).await;
    ada.open_new("prose").await;
    ada.press_and_type((300.0, 200.0), "Ada").await;
    wait_counted(&ada, "3 characters").await;
    let (bob, name) = member(&ada, "editor").await;
    open_board_of(&bob, &ada).await;
    wait_counted(&bob, "3 characters").await;
    (ada, bob, name)
}

/// `SYNC-159`, `SRV-505`, `CHROME-757`: the database of the relay fails for
/// longer than the relay trusts a role. The page says so and still takes edits.
/// Once the database answers, each edit reaches the other member once, with no
/// gesture of the user, and the notice leaves.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_relay_whose_database_fails_takes_the_edits_once_it_answers() {
    let gate = Gate::open().await;
    let relay = Relay::start_with(&[("DATABASE_URL", gate.database_url())]).await;
    let (ada, bob, _) = two_pages(relay).await;
    gate.shut();
    click_page(&bob).await;
    type_text(&bob, "Bob").await;
    wait_counted(&bob, "6 characters").await;
    wait_not_saved(&bob, true, PAST_THE_RETRIES).await;
    bob.wait_toast(RETRIES).await;
    type_text(&bob, "more").await;
    wait_counted(&bob, "10 characters").await;
    wait_counted(&ada, "3 characters").await;

    gate.reopen();
    wait_not_saved(&bob, false, PAST_THE_RETRIES).await;
    wait_gone(&bob, RETRIES).await;
    wait_counted(&ada, "10 characters").await;
    ada.reopen().await;
    wait_counted(&ada, "10 characters").await;
}

/// `SYNC-438`: the relay fails while a new document waits for its creation. The
/// page says the edits are not saved. Once the relay answers, the document and
/// its edits reach it with no gesture of the user, and another member reads them.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_document_made_while_the_relay_fails_reaches_it() {
    let gate = Gate::open().await;
    let relay = Relay::start_with(&[("DATABASE_URL", gate.database_url())]).await;
    let ada = Page::home(Arc::new(relay)).await;
    ada.sign_in(&format!("belt-{}", uuid::Uuid::new_v4())).await;
    ada.open_new("prose").await;
    gate.shut();
    click_page(&ada).await;
    type_text(&ada, "Ada").await;
    wait_counted(&ada, "3 characters").await;
    wait_not_saved(&ada, true, PAST_THE_RETRIES).await;
    ada.wait_toast(RETRIES).await;

    gate.reopen();
    wait_not_saved(&ada, false, PAST_THE_RETRIES).await;
    wait_gone(&ada, RETRIES).await;
    wait_synced(&ada).await;
    let bob = member(&ada, "editor").await.0;
    open_board_of(&bob, &ada).await;
    wait_counted(&bob, "3 characters").await;
}

/// `SYNC-159`: every update of a server restarts its relay. What the user types
/// while it is down reaches the other member once, and nothing says otherwise.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_relay_that_restarts_loses_no_edit() {
    // A deployment keeps the seed of its tokens. The belt draws one at each start.
    let seed = [("JWT_SIGNING_SEED", "7a".repeat(32))];
    let (ada, bob, _) = two_pages(Relay::start_with(&seed).await).await;
    click_page(&bob).await;
    type_text(&bob, "Bob").await;
    bob.relay().stop();
    type_text(&bob, "down").await;
    wait_counted(&bob, "10 characters").await;
    bob.relay().start_again().await;
    type_text(&bob, "up").await;
    wait_counted(&bob, "12 characters").await;
    wait_synced(&bob).await;
    wait_synced(&ada).await;
    wait_counted(&ada, "12 characters").await;
    ada.reopen().await;
    wait_counted(&ada, "12 characters").await;
}

/// `AUTHOR-028`, `CHROME-757`: the relay refuses what an editor typed, since the
/// owner made them a reader. The page keeps the text, says that it was not sent
/// and takes no more. Made an editor again while the page is away, they load it
/// again, and the page sends what waited, once.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
#[cfg_attr(
    feature = "firefox",
    ignore = "pauses a worker through the DevTools Protocol, which Firefox does not speak"
)]
async fn a_reload_sends_the_edits_the_relay_refused_once() {
    let (ada, bob, name) = two_pages(Relay::start().await).await;
    let sync = bob.worker("ambre-sync").await;
    let paused = bob.pause_worker(&sync).await;
    ada.give_role(&name, "viewer").await;
    click_page(&bob).await;
    type_text(&bob, "Bob").await;
    wait_counted(&bob, "6 characters").await;
    tokio::time::sleep(PAST_THE_MARK).await;
    bob.resume_worker(paused).await;
    bob.wait_toast(BARRED).await;
    wait_not_saved(&bob, true, STEP).await;
    click_page(&bob).await;
    type_text(&bob, "lost").await;
    wait_counted(&bob, "6 characters").await;
    wait_counted(&ada, "3 characters").await;

    // The page hears nothing of the role that comes back.
    bob.link.cut();
    ada.give_role(&name, "editor").await;
    bob.reopen().await;
    wait_counted(&bob, "6 characters").await;
    wait_counted(&ada, "3 characters").await;
    bob.link.mend();
    wait_not_saved(&bob, false, STEP).await;
    wait_synced(&bob).await;
    wait_counted(&ada, "6 characters").await;
    ada.reopen().await;
    wait_counted(&ada, "6 characters").await;
    bob.reopen().await;
    wait_counted(&bob, "6 characters").await;
}

/// `SYNC-424`: Bob types with no link, then goes on as the link comes back and
/// after. Each word reaches Ada once, in the order he typed them.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn edits_across_a_reconnect_arrive_in_order() {
    let (ada, bob, _) = two_pages(Relay::start().await).await;
    click_page(&bob).await;
    type_text(&bob, "one").await;
    bob.link.cut();
    for word in ["two", "three"] {
        type_text(&bob, word).await;
    }
    wait_counted(&bob, "14 characters").await;
    bob.link.mend();
    type_text(&bob, "four").await;
    wait_synced(&bob).await;
    type_text(&bob, "five").await;
    wait_counted(&bob, "22 characters").await;
    wait_counted(&ada, "22 characters").await;
    let text = wait_markdown(&ada, &["onetwothreefourfive"]).await;
    assert_eq!(text.trim().len(), 22, "{text}");
}

/// `SYNC-160`: the owner removes Bob for good while he types with no
/// link. Once it is back his page says so and takes no more, and nothing he
/// typed reaches the document.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn the_edits_of_a_member_removed_while_offline_never_land() {
    let (ada, bob, _) = two_pages(Relay::start().await).await;
    bob.link.cut();
    click_page(&bob).await;
    type_text(&bob, "Bob").await;
    wait_counted(&bob, "6 characters").await;
    click_shown(&ada, ".ambre-header-end .ambre-primary-button").await;
    click_shown(&ada, ".ambre-share-revoke").await;
    click_shown(&ada, ".ambre-share-confirm").await;
    ada.browser
        .wait_for(
            "Bob gone from the members",
            "return !document.querySelector('.ambre-share-revoke');",
            STEP,
        )
        .await;
    bob.link.mend();
    bob.wait_toast(REMOVED).await;
    type_text(&bob, "more").await;
    wait_counted(&bob, "6 characters").await;
    ada.reopen().await;
    wait_counted(&ada, "3 characters").await;
}

/// `SYNC-425`: an import writes more than the relay takes in one delta, which
/// would close the socket. The other member holds the whole workbook, and the
/// page never says that a change is not saved.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_large_import_reaches_the_other_member() {
    let ada = Page::home(Arc::new(Relay::start().await)).await;
    ada.sign_in(&format!("belt-{}", uuid::Uuid::new_v4())).await;
    ada.open_new("trame").await;
    // Six megabytes of text no compression shrinks to the bound of the relay.
    let mut noise: u64 = 1;
    let mut file = String::new();
    for cell in 1..=10_000 {
        for _ in 0..38 {
            noise = noise
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            file.push_str(&format!("{noise:016x}"));
        }
        file.push(if cell % 10 == 0 { '\n' } else { ',' });
    }
    ada.arm_picker().await;
    ada.command("Import CSV").await;
    ada.pick("stock.csv", "text/csv", file.as_bytes()).await;
    ada.browser
        .wait_for(
            "the import",
            "return [...document.querySelectorAll('.ambre-toast')]\
             .some(t => t.textContent.includes('Imported 1000 rows and 10 columns'));",
            PAST_THE_RETRIES,
        )
        .await;
    wait_synced(&ada).await;

    let (bob, _) = member(&ada, "editor").await;
    open_board_of(&bob, &ada).await;
    wait_synced(&bob).await;
    bob.browser
        .wait_for(
            "the sheet of the import",
            "const tabs = document.querySelectorAll('.statusbar-tabs .tab'); \
             return tabs.length === 2 && (tabs[1].click(), true);",
            STEP,
        )
        .await;
    // The last cell of the file, which the last delta carries.
    let last = file.trim_end().rsplit(',').next().expect("a cell");
    bob.press_on("input.name-box").await;
    chord(&bob, &["\u{E009}"], "a").await;
    bob.type_keys("J1000\u{E007}").await;
    bob.browser
        .wait_for(
            "the last cell of the import",
            &format!(
                "return document.querySelector('#ambre-formula-input')?.value === {};",
                json!(last)
            ),
            STEP,
        )
        .await;
}

/// Waits until the status bar of `page` counts `items` items on its board.
async fn wait_items(page: &Page, items: u32) {
    page.browser
        .wait_for(
            &format!("a board of {items} items"),
            &format!("return /\\b{items} items?\\b/.test(document.body.innerText);"),
            STEP,
        )
        .await;
}

/// Draws a rectangle whose left edge is at `left`, then drops the selection.
/// The status bar counts the items of the board only without one.
async fn draw_at(page: &Page, left: f64) {
    draw_rect(page, (left, 150.0), (left + 100.0, 230.0)).await;
    deselect(page).await;
}

/// `AUTHOR-057`, `RESID-055`: Ada creates a board from the home and draws on it
/// before the relay answered for it. The launcher wrote the board in the page
/// before, so two sessions wrote it. Bob opens it and sees the shape, and the
/// one she draws after.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_board_drawn_on_as_it_was_made_opens_for_every_member() {
    let ada = Page::home(Arc::new(Relay::start().await)).await;
    ada.sign_in(&format!("belt-{}", uuid::Uuid::new_v4())).await;
    ada.link.cut();
    ada.create_new("toile").await;
    draw_at(&ada, 200.0).await;
    wait_items(&ada, 1).await;
    ada.link.mend();
    wait_synced(&ada).await;
    draw_at(&ada, 420.0).await;
    wait_items(&ada, 2).await;

    let bob = member(&ada, "editor").await.0;
    open_board_of(&bob, &ada).await;
    wait_items(&bob, 2).await;
    draw_at(&bob, 560.0).await;
    wait_items(&ada, 3).await;
}

/// `AUTHOR-057`: Ada and Bob share a board. Bob loads it again while his link
/// is down and draws before the relay answers. Ada sees his shape once the
/// link is back.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_shared_board_loaded_with_no_link_sends_what_is_drawn() {
    let ada = Page::home(Arc::new(Relay::start().await)).await;
    ada.sign_in(&format!("belt-{}", uuid::Uuid::new_v4())).await;
    ada.open_new("toile").await;
    draw_at(&ada, 200.0).await;
    let bob = member(&ada, "editor").await.0;
    open_board_of(&bob, &ada).await;
    wait_items(&bob, 1).await;
    // The first load folds the changes the store logged into one snapshot.
    bob.reopen().await;
    wait_items(&bob, 1).await;
    bob.link.cut();
    bob.reopen().await;
    wait_items(&bob, 1).await;
    draw_at(&bob, 420.0).await;
    wait_items(&bob, 2).await;
    bob.link.mend();
    wait_items(&ada, 2).await;
}
