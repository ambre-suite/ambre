use serde_json::{Value, json};

use crate::page::{BOOT, Page, STEP};

/// Waits until `body`, a JavaScript condition, holds on the page.
async fn until(page: &Page, what: &str, body: &str) {
    page.browser
        .wait_for(what, &format!("return {body};"), STEP)
        .await;
}

/// Clicks the first element `selector` names whose text holds `text`, once
/// it shows and is enabled.
async fn click(page: &Page, selector: &str, text: &str) {
    let (selector, text) = (json!(selector), json!(text));
    page.browser
        .wait_for(
            &format!("{selector} {text}"),
            &format!(
                "const e = [...document.querySelectorAll({selector})] \
                   .find(e => e.textContent.includes({text}) && !e.disabled); \
                 if (!e) return false; e.click(); return true;"
            ),
            STEP,
        )
        .await;
}

/// Opens the menu of the one row of the home, then presses `entry`.
async fn row_menu(page: &Page, entry: &str) {
    click(page, ".ambre-home-row .ambre-home-more", "").await;
    click(page, ".ambre-home-rowmenu .ambre-menu-item", entry).await;
}

/// The names the home lists, in order.
async fn names(page: &Page) -> Value {
    page.browser
        .script(
            "return [...document.querySelectorAll('.ambre-home-name')].map(e => e.textContent);",
            json!([]),
        )
        .await
}

/// Waits until the home lists exactly `count` documents.
async fn listed(page: &Page, count: usize) {
    until(
        page,
        &format!("{count} rows"),
        &format!("document.querySelectorAll('.ambre-home-row').length === {count}"),
    )
    .await;
}

/// Types `text` in the open Prose document and waits for its count.
async fn write(page: &Page, text: &str, figure: &str) {
    page.press_and_type((300.0, 200.0), text).await;
    counted(page, figure).await;
}

/// Waits until the status bar counts `figure`.
async fn counted(page: &Page, figure: &str) {
    page.browser
        .wait_for(
            figure,
            &format!(
                "return [...document.querySelectorAll('.ambre-statusbar .stat')] \
                   .some(s => s.textContent === {});",
                json!(figure)
            ),
            BOOT,
        )
        .await;
}

/// Whether the page offers to change its document: Share in the header, and
/// the insertion bar over the content.
const EDITS: &str = "['.ambre-primary-button', '.ambre-creation-bar'] \
    .every(s => document.querySelector(s)?.checkVisibility())";

/// Whether a toast offers Undo now.
async fn offers_undo(page: &Page) -> bool {
    let offers = "return [...document.querySelectorAll('.ambre-toast-action')] \
                    .some(e => e.textContent.includes('Undo'));";
    page.browser.script(offers, json!([])).await == json!(true)
}

/// Presses `key` with Control held.
async fn ctrl(page: &Page, key: &str) {
    let press = |kind: &str, key: &str| json!({ "type": kind, "value": key });
    let actions = [
        press("keyDown", "\u{e009}"),
        press("keyDown", key),
        press("keyUp", key),
        press("keyUp", "\u{e009}"),
    ];
    page.browser
        .perform(json!([{ "type": "key", "id": "keyboard", "actions": actions }]))
        .await;
}

/// `CHROME-659`, `CHROME-662`: a delete from the home closes the page of a member. The toast
/// undoes it, and that page comes back with its text. A second
/// delete goes through the trash, whose restore does the same. The final
/// erasure then ends the page for good.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_deleted_document_waits_in_the_trash_and_comes_back() {
    let alice = Page::new_document("prose").await;
    let bob = Page::home(alice.relay()).await;
    let name = format!("belt-{}", uuid::Uuid::new_v4());
    bob.sign_in(&name).await;
    alice.share_with(&name).await;
    let link = alice.invite_link().await;
    bob.browser.goto(&format!("{}{link}", bob.origin)).await;
    bob.wait_canvas().await;
    write(&alice, "kept text", "9 characters").await;
    counted(&bob, "9 characters").await;

    let card = |head: &str| {
        format!(
            "(document.querySelector('.ambre-gone-card')?.textContent ?? '').includes({})",
            json!(head)
        )
    };
    let none = "!document.querySelector('.ambre-gone-card')";

    alice.browser.goto(&format!("{}/", alice.origin)).await;
    listed(&alice, 1).await;
    row_menu(&alice, "Delete").await;
    listed(&alice, 0).await;
    alice.wait_toast("is in the trash").await;
    until(
        &bob,
        "the card of a member",
        &card("The owner deleted this document"),
    )
    .await;
    click(&alice, ".ambre-toast-action", "Undo").await;
    listed(&alice, 1).await;
    until(&bob, "the page back", none).await;
    counted(&bob, "9 characters").await;

    row_menu(&alice, "Delete").await;
    listed(&alice, 0).await;
    alice.wait_toast("is in the trash").await;
    click(&alice, "button.ambre-home-nav", "Trash").await;
    until(
        &alice,
        "the waiting document",
        "!!document.querySelector('.ambre-trash-restore')",
    )
    .await;
    until(
        &alice,
        "each head over its values",
        "(() => { const left = s => document.querySelector(s).getBoundingClientRect().left; \
           return left('.ambre-home-cols span:nth-child(3)') === left('.ambre-home-kindlabel') \
             && left('.ambre-home-cols span:nth-child(5)') === left('.ambre-trash-left'); })()",
    )
    .await;
    assert!(offers_undo(&alice).await, "the toast of the delete stands");
    click(&alice, ".ambre-trash-restore", "").await;
    listed(&alice, 0).await;
    assert!(!offers_undo(&alice).await, "nothing is left to undo");
    until(&bob, "the page back", none).await;
    counted(&bob, "9 characters").await;
    click(&alice, "button.ambre-home-nav", "Documents").await;
    listed(&alice, 1).await;

    row_menu(&alice, "Delete").await;
    listed(&alice, 0).await;
    alice.wait_toast("is in the trash").await;
    click(&alice, "button.ambre-home-nav", "Trash").await;
    listed(&alice, 1).await;
    row_menu(&alice, "Delete").await;
    click(
        &alice,
        "dialog.ambre-confirm-dialog[open] .ambre-btn-danger",
        "",
    )
    .await;
    listed(&alice, 0).await;
    until(
        &alice,
        "the empty trash",
        "document.querySelector('.ambre-home-nores h2')?.textContent === 'The trash is empty.'",
    )
    .await;
    until(
        &bob,
        "the card of an erased document",
        &card("This document was deleted"),
    )
    .await;
}

/// `CHROME-662`, `CHROME-668`: the owner who holds the document open on another page reads
/// the card of the trash there, and restores it from the card. No scroll bar of the
/// document shows over the card (`CHROME-768`).
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn the_owner_restores_from_the_page_of_the_document() {
    let relay = std::sync::Arc::new(crate::relay::Relay::start().await);
    let name = format!("belt-{}", uuid::Uuid::new_v4());
    let open = Page::home(relay).await;
    open.sign_in(&name).await;
    open.open_new("prose").await;
    write(&open, "kept text", "9 characters").await;
    let home = Page::home(open.relay()).await;
    home.sign_in(&name).await;
    listed(&home, 1).await;
    row_menu(&home, "Delete").await;
    until(
        &open,
        "the card of the owner",
        "(document.querySelector('.ambre-gone-card')?.textContent ?? '') \
           .startsWith('This document is in your trash')",
    )
    .await;
    until(&open, "no Share, no insertion bar", &format!("!{EDITS}")).await;
    let scrolls = "(document.querySelector('.ambre-prose-scrollbar')?.getClientRects().length > 0)";
    until(&open, "no scroll bar", &format!("!{scrolls}")).await;
    // Select all, then bold: two real chords, and letters between them.
    ctrl(&open, "a").await;
    open.type_keys("lost").await;
    ctrl(&open, "b").await;
    open.wait_toast("This document is in your trash").await;
    click(&open, ".ambre-gone-card .ambre-btn-primary", "Restore").await;
    until(
        &open,
        "the page back",
        &format!("!document.querySelector('.ambre-gone-card, .ambre-doc-loading') && {EDITS}"),
    )
    .await;
    until(&open, "its scroll bar", scrolls).await;
    counted(&open, "9 characters").await;
    write(&open, "more", "13 characters").await;
}

/// `CHROME-663`, `CHROME-664`, `CHROME-671`: Duplicate in the Ambre menu of an open document
/// makes a copy of its own. The toast opens it, it holds the text, and a later
/// edit of the copy leaves the source as it was. The menu of the row does the
/// same from the home.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_copy_opens_from_its_toast_and_lives_apart() {
    let page = Page::new_document("prose").await;
    write(&page, "one text", "8 characters").await;
    let path = "return location.pathname;";
    let source = page.browser.script(path, json!([])).await;
    click(&page, ".ambre-brand .ambre-header-menu-button", "").await;
    click(&page, ".ambre-menu-duplicate", "Duplicate").await;
    page.wait_toast("is ready").await;
    assert_eq!(page.browser.script(path, json!([])).await, source);
    click(&page, ".ambre-toast-action", "Open").await;
    until(
        &page,
        "the address of the copy",
        &format!("location.pathname !== {source} && location.pathname.startsWith('/prose/')"),
    )
    .await;
    page.wait_canvas().await;
    counted(&page, "8 characters").await;
    write(&page, "more", "12 characters").await;

    page.browser
        .goto(&format!(
            "{}{}",
            page.origin,
            source.as_str().unwrap_or("/")
        ))
        .await;
    page.wait_canvas().await;
    counted(&page, "8 characters").await;

    page.browser.goto(&format!("{}/", page.origin)).await;
    listed(&page, 2).await;
    row_menu(&page, "Duplicate").await;
    page.wait_toast("is ready").await;
    listed(&page, 3).await;
    let names = names(&page).await;
    let copies = names
        .as_array()
        .into_iter()
        .flatten()
        .filter(|n| n.as_str().is_some_and(|n| n.starts_with("Copy")))
        .count();
    assert_eq!(copies, 2, "{names}");
}
