//! A member who leaves a shared document, and the ones who stay.

use super::*;

/// Leaves the open document from the share dialog: the row of the user asks a
/// second press, since only an owner can invite them back.
async fn leave_document(page: &Page) {
    for (what, class) in [
        ("the leave of the row", "ambre-share-leave"),
        ("the confirmation of the leave", "ambre-share-leave-confirm"),
    ] {
        page.browser
            .wait_for(
                what,
                &format!(
                    "const p = document.querySelector('.ambre-share-input'); \
                     if (!p || !p.checkVisibility()) {{ \
                       document.querySelector('.ambre-header-end .ambre-primary-button').click(); \
                       return false; }} \
                     const b = document.querySelector('.{class}'); \
                     if (!b) return false; b.click(); return true;"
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
async fn click_shown(page: &Page, selector: &str) {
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
