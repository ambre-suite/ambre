//! A member who leaves a shared document, and the ones who stay.

use super::*;

/// Leaves the open document from the share dialog. The row of the user closes
/// it, and a dialog asks, since only an owner can invite them back.
async fn leave_document(page: &Page) {
    for (what, class) in [
        ("the leave of the row", "ambre-share-leave"),
        ("the confirmation of the leave", "ambre-departure-confirm"),
    ] {
        page.browser
            .wait_for(
                what,
                &format!(
                    "const p = document.querySelector('.ambre-share-input, .ambre-departure-confirm'); \
                     if (!p || !p.checkVisibility()) {{ \
                       document.querySelector('.ambre-header-end .ambre-primary-button').click(); \
                       return false; }} \
                     const b = document.querySelector('.{class}'); \
                     if (!b || b.disabled) return false; b.click(); return true;"
                ),
                STEP,
            )
            .await;
    }
}

/// Invites the user `name` again. Their key is known since the first invite, so
/// the page asks no confirmation of it.
async fn invite_back(page: &Page, name: &str) {
    page.browser
        .wait_for(
            "the share dialog",
            &format!(
                "const i = document.querySelector('.ambre-share-input'); \
                 if (!i || !i.checkVisibility()) {{ \
                   document.querySelector('.ambre-header-end .ambre-primary-button').click(); \
                   return false; }} \
                 i.value = '{name}'; \
                 i.dispatchEvent(new Event('input', {{ bubbles: true }})); \
                 document.querySelector('.ambre-share-invite').requestSubmit(); \
                 return true;"
            ),
            STEP,
        )
        .await;
    page.browser
        .wait_for(
            &format!("{name} among the members again"),
            &format!(
                "if (![...document.querySelectorAll('.ambre-share-member-name')] \
                   .some(e => e.textContent.includes('{name}'))) return false; \
                 const l = document.querySelector('.ambre-share-link-input'); \
                 if (!l || !l.value) return false; \
                 window.__beltInviteLink = l.value; return true;"
            ),
            STEP,
        )
        .await;
}

/// `PROSE-UI-575`: a member leaves a shared document. The owner loads it again
/// and still writes in it, then invites the member back, who reads what was
/// written while they were away.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_document_one_member_left_opens_for_both() {
    let alice = Page::new_document("prose").await;
    write(&alice, "Hello").await;
    wait_counted(&alice, "5 characters").await;
    let name = format!("belt-{}", uuid::Uuid::new_v4());
    let bob = Page::home(alice.relay()).await;
    bob.sign_in(&name).await;
    alice.share_with(&name).await;
    open_document_of(&bob, &alice).await;
    wait_counted(&bob, "5 characters").await;
    write(&bob, "Bob ").await;
    wait_counted(&alice, "9 characters").await;

    leave_document(&bob).await;
    alice.reopen().await;
    wait_counted(&alice, "9 characters").await;
    write(&alice, "Well ").await;
    wait_counted(&alice, "14 characters").await;
    alice.reopen().await;
    wait_counted(&alice, "14 characters").await;

    invite_back(&alice, &name).await;
    open_document_of(&bob, &alice).await;
    wait_counted(&bob, "14 characters").await;
    bob.reopen().await;
    wait_counted(&bob, "14 characters").await;
}

/// Clicks the control `selector` once it shows.
pub(crate) async fn click_shown(page: &Page, selector: &str) {
    let shown = Value::String(selector.to_owned());
    page.browser
        .wait_for(
            &format!("the control {shown}"),
            &format!(
                "const b = document.querySelector({shown}); \
                 if (!b || !b.checkVisibility()) return false; b.click(); return true;"
            ),
            STEP,
        )
        .await;
}

/// The deltas after which the relay of
/// [`the_words_of_a_removed_member_outlive_a_reload_of_the_remover`] asks for
/// a snapshot. The first words of both users stay under it.
const COMPACT_AFTER: u64 = 20;

/// `SYNC-398`: Bob writes in a shared document and goes away. Alice writes
/// alone until the relay asks for her snapshot, and trims what it holds of
/// hers. She reloads, so her page opens from that snapshot, and removes Bob
/// from the share dialog. Carol then opens the document for the first time,
/// and reads the words of both.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn the_words_of_a_removed_member_outlive_a_reload_of_the_remover() {
    let relay = Arc::new(Relay::compacting(COMPACT_AFTER).await);
    let alice = Page::home(relay).await;
    alice
        .sign_in(&format!("belt-{}", uuid::Uuid::new_v4()))
        .await;
    alice.open_new("prose").await;
    write(&alice, "Hello").await;
    wait_counted(&alice, "5 characters").await;
    let bob = invite_second(&alice).await;
    open_document_of(&bob, &alice).await;
    wait_counted(&bob, "5 characters").await;
    click_page(&bob).await;
    press(&bob, &[END]).await;
    type_text(&bob, " Bob").await;
    wait_counted(&alice, "9 characters").await;
    bob.browser.goto("about:blank").await;

    let before = alice.relay().trims();
    click_page(&alice).await;
    press(&alice, &[END]).await;
    for at in 0..COMPACT_AFTER {
        type_text(&alice, "a").await;
        wait_counted(&alice, &format!("{} characters", 10 + at)).await;
    }
    let deadline = std::time::Instant::now() + STEP;
    while alice.relay().trims() == before {
        assert!(std::time::Instant::now() < deadline, "no trim");
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    let whole = format!("{} characters", 9 + COMPACT_AFTER);
    alice.reopen().await;
    wait_counted(&alice, &whole).await;

    click_shown(&alice, ".ambre-header-end .ambre-primary-button").await;
    click_shown(&alice, ".ambre-share-revoke").await;
    click_shown(&alice, ".ambre-share-confirm").await;
    alice
        .browser
        .wait_for(
            "Bob gone from the members",
            "return !document.querySelector('.ambre-share-revoke');",
            STEP,
        )
        .await;
    let carol = invite_second(&alice).await;
    open_document_of(&carol, &alice).await;
    wait_counted(&carol, &whole).await;
    let text = wait_markdown(&carol, &["Hello Bob"]).await;
    let words = format!("Hello Bob{}", "a".repeat(COMPACT_AFTER as usize));
    assert_eq!(text.trim(), words, "{text}");
}

/// `SYNC-083`, `SRV-496`: Alice removes Bob, invites him back and goes away.
/// Bob writes alone past the threshold, on top of a snapshot no open is served.
/// Carol then opens the document for the first time, and reads the words of
/// both.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_newcomer_reads_what_a_readmitted_member_wrote_alone() {
    let relay = Arc::new(Relay::compacting(COMPACT_AFTER).await);
    let alice = Page::home(Arc::clone(&relay)).await;
    alice
        .sign_in(&format!("belt-{}", uuid::Uuid::new_v4()))
        .await;
    alice.open_new("prose").await;
    write(&alice, "Hello").await;
    wait_counted(&alice, "5 characters").await;
    let name = format!("belt-{}", uuid::Uuid::new_v4());
    let bob = Page::home(Arc::clone(&relay)).await;
    bob.sign_in(&name).await;
    alice.share_with(&name).await;
    open_document_of(&bob, &alice).await;
    wait_counted(&bob, "5 characters").await;

    click_shown(&alice, ".ambre-header-end .ambre-primary-button").await;
    click_shown(&alice, ".ambre-share-revoke").await;
    click_shown(&alice, ".ambre-share-confirm").await;
    alice
        .browser
        .wait_for(
            "Bob gone from the members",
            "return !document.querySelector('.ambre-share-revoke');",
            STEP,
        )
        .await;
    invite_back(&alice, &name).await;
    // The link is the one Bob's page shows already, so it would load nothing.
    bob.browser.goto("about:blank").await;
    open_document_of(&bob, &alice).await;
    wait_counted(&bob, "5 characters").await;
    let carol = invite_second(&alice).await;
    let link = alice.invite_link().await;
    alice.browser.goto("about:blank").await;

    click_page(&bob).await;
    press(&bob, &[END]).await;
    for at in 0..COMPACT_AFTER * 2 {
        type_text(&bob, "b").await;
        wait_counted(&bob, &format!("{} characters", 6 + at)).await;
    }
    // No sign tells that a pass dropped nothing.
    tokio::time::sleep(std::time::Duration::from_secs(8)).await;
    bob.browser.goto("about:blank").await;

    carol.browser.goto(&format!("{}{link}", carol.origin)).await;
    carol.wait_canvas().await;
    wait_counted(&carol, &format!("{} characters", 5 + COMPACT_AFTER * 2)).await;
    let text = wait_markdown(&carol, &["Hello"]).await;
    let words = format!("Hello{}", "b".repeat(COMPACT_AFTER as usize * 2));
    assert_eq!(text.trim(), words, "{text}");
}

/// Loads the page again, then waits until the share dialog shows `role` on the
/// row of the member `name`: the relay holds it then.
async fn wait_role(page: &Page, name: &str, role: &str) {
    let (name, role) = (json!(name), json!(role));
    let deadline = std::time::Instant::now() + STEP;
    loop {
        page.reopen().await;
        click_shown(page, ".ambre-header-end .ambre-primary-button").await;
        let shown = page
            .browser
            .wait_for(
                "the row of the member",
                &format!(
                    "const row = [...document.querySelectorAll('.ambre-share-members li')] \
                       .find(e => e.textContent.includes({name})); \
                     return row ? row.querySelector('.ambre-select-value').textContent.trim().toLowerCase() : null;"
                ),
                STEP,
            )
            .await;
        if shown == role {
            return;
        }
        assert!(std::time::Instant::now() < deadline, "the row says {shown}");
    }
}

/// `AUTHOR-041`: Alice invites Bob, Carol and Dan, and goes away. Bob writes
/// alone until the relay trims under a snapshot he sealed and Carol
/// confirmed. Alice comes back and names Dan an owner, who makes her an
/// editor. Dan then opens the document on a new device, while nobody else is
/// there, and reads every word.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_document_opens_on_a_new_device_once_a_successor_took_over() {
    let relay = Arc::new(Relay::compacting(COMPACT_AFTER).await);
    let alice = Page::home(Arc::clone(&relay)).await;
    let first = format!("belt-{}", uuid::Uuid::new_v4());
    alice.sign_in(&first).await;
    alice.open_new("prose").await;
    write(&alice, "Hello").await;
    wait_counted(&alice, "5 characters").await;
    let bob = invite_second(&alice).await;
    let carol = invite_second(&alice).await;
    let successor = format!("belt-{}", uuid::Uuid::new_v4());
    let dan = Page::home(Arc::clone(&relay)).await;
    dan.sign_in(&successor).await;
    alice.share_with(&successor).await;
    let link = alice.invite_link().await;
    for page in [&bob, &carol] {
        open_document_of(page, &alice).await;
        wait_counted(page, "5 characters").await;
    }
    dan.browser.goto("about:blank").await;
    alice.browser.goto("about:blank").await;

    let before = relay.trims();
    click_page(&bob).await;
    press(&bob, &[END]).await;
    for at in 0..COMPACT_AFTER {
        type_text(&bob, "b").await;
        wait_counted(&carol, &format!("{} characters", 6 + at)).await;
    }
    let deadline = std::time::Instant::now() + STEP;
    while relay.trims() == before {
        assert!(std::time::Instant::now() < deadline, "no trim");
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    bob.browser.goto("about:blank").await;
    carol.browser.goto("about:blank").await;

    let whole = format!("{} characters", 5 + COMPACT_AFTER);
    alice.browser.goto(&format!("{}{link}", alice.origin)).await;
    alice.wait_canvas().await;
    wait_counted(&alice, &whole).await;
    alice.give_role(&successor, "owner").await;
    dan.browser.goto(&format!("{}{link}", dan.origin)).await;
    dan.wait_canvas().await;
    wait_counted(&dan, &whole).await;
    dan.give_role(&first, "editor").await;
    // A page that opens the dialog again reads the list from the relay.
    wait_role(&dan, &first, "editor").await;
    dan.browser.goto("about:blank").await;
    alice.browser.goto("about:blank").await;

    let device = Page::home(relay).await;
    device.sign_in(&successor).await;
    device
        .browser
        .goto(&format!("{}{link}", device.origin))
        .await;
    device.wait_canvas().await;
    wait_counted(&device, &whole).await;
    let text = wait_markdown(&device, &["Hello"]).await;
    let words = format!("Hello{}", "b".repeat(COMPACT_AFTER as usize));
    assert_eq!(text.trim(), words, "{text}");
}

/// `SYNC-083`, `SRV-496`: nobody is removed. Alice writes alone past the
/// threshold, then Bob does, so the relay keeps the snapshot of one of them
/// pending. Bob reloads his page, then Carol opens the document for the first
/// time. Both read every word.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_newcomer_reads_what_a_member_wrote_alone_past_the_threshold() {
    let relay = Arc::new(Relay::compacting(COMPACT_AFTER).await);
    let alice = Page::home(relay).await;
    alice
        .sign_in(&format!("belt-{}", uuid::Uuid::new_v4()))
        .await;
    alice.open_new("prose").await;
    write(&alice, "Hello").await;
    wait_counted(&alice, "5 characters").await;
    let bob = invite_second(&alice).await;
    open_document_of(&bob, &alice).await;
    wait_counted(&bob, "5 characters").await;
    let carol = invite_second(&alice).await;
    let link = alice.invite_link().await;

    click_page(&alice).await;
    press(&alice, &[END]).await;
    for at in 0..COMPACT_AFTER * 2 {
        type_text(&alice, "a").await;
        wait_counted(&alice, &format!("{} characters", 6 + at)).await;
    }
    let shared = 5 + COMPACT_AFTER * 2;
    wait_counted(&bob, &format!("{shared} characters")).await;
    // The snapshot of a pass leaves after the last key, with no sign of it.
    tokio::time::sleep(std::time::Duration::from_secs(8)).await;
    alice.browser.goto("about:blank").await;

    click_page(&bob).await;
    chord(&bob, &[CONTROL], END).await;
    for at in 0..COMPACT_AFTER * 2 {
        type_text(&bob, "b").await;
        wait_counted(&bob, &format!("{} characters", shared + 1 + at)).await;
    }
    tokio::time::sleep(std::time::Duration::from_secs(8)).await;
    let whole = format!("{} characters", shared + COMPACT_AFTER * 2);
    bob.reopen().await;
    wait_counted(&bob, &whole).await;
    bob.browser.goto("about:blank").await;

    carol.browser.goto(&format!("{}{link}", carol.origin)).await;
    carol.wait_canvas().await;
    wait_counted(&carol, &whole).await;
    let text = wait_markdown(&carol, &["Hello"]).await;
    let run = COMPACT_AFTER as usize * 2;
    let words = format!("Hello{}{}", "a".repeat(run), "b".repeat(run));
    assert_eq!(text.trim(), words, "{text}");
}
