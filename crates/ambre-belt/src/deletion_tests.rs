use super::*;

use std::sync::Arc;

use crate::account::{confirm_words, provider_return, set_up, unique, wait_list};
use crate::page::BOOT;
use crate::relay::Relay;

/// The tests of this file open the document of another person by its link.
async fn open_shared(reader: &Page, owner: &Page) {
    let path = owner.invite_link().await;
    reader
        .browser
        .goto(&format!("{}{path}", reader.origin))
        .await;
    reader.wait_canvas().await;
}

/// `CHROME-675`, `CHROME-676`, `CHROME-677`, `SYNC-388`, `RESID-051`: a
/// person hands the document they share to another member, then deletes their
/// account. Each of their devices says so and keeps no copy. The document
/// they own stays with its new owner, and the one of the other person too.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn an_account_goes_once_its_shared_document_has_another_owner() {
    let alice = Page::home(Arc::new(Relay::start().await)).await;
    let name = unique("Alice");
    set_up(&alice, &name).await;
    confirm_words(&alice).await;
    wait_list(&alice, &name).await;
    crate::provider::kept_record(&alice, &name, true).await;
    let bob = Page::home(alice.relay()).await;
    let bob_name = format!("belt-{}", uuid::Uuid::new_v4());
    bob.sign_in(&bob_name).await;

    bob.open_new("prose").await;
    bob.share_with(&name).await;
    open_shared(&alice, &bob).await;
    alice.open_new("prose").await;
    alice.share_with(&bob_name).await;
    open_shared(&bob, &alice).await;

    // A second device of the account, which nobody touches again.
    let phone = Page::home(alice.relay()).await;
    provider_return(&phone, &name).await;
    phone
        .browser
        .wait_for(
            "the unlock face",
            "return !!document.querySelector('.ambre-keys-passphrase');",
            BOOT,
        )
        .await;
    phone
        .browser
        .script(
            "document.querySelector('.ambre-keys-passphrase').value = arguments[0]; \
             document.querySelector('.ambre-signin-btn').click();",
            json!([STRONG]),
        )
        .await;
    wait_list(&phone, &name).await;

    alice.browser.goto(&format!("{}/", alice.origin)).await;
    wait_list(&alice, &name).await;
    assert_eq!(stores(&alice).await, 1);
    open_deletion(&alice).await;
    follow(&alice, ".ambre-delete-transfer").await;
    follow(&alice, ".ambre-delete-heirs button").await;
    follow(&alice, ".ambre-delete-continue:not([disabled])").await;
    run_deletion(&alice).await;

    for device in [&alice, &phone] {
        wait_deleted(device).await;
        let deadline = std::time::Instant::now() + STEP;
        while stores(device).await > 0 {
            assert!(
                std::time::Instant::now() < deadline,
                "a device of the deleted account keeps its copies"
            );
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        }
    }
    bob.reopen().await;
    bob.browser.goto(&format!("{}/", bob.origin)).await;
    bob.browser
        .wait_for(
            "both documents in the list of the person who stays",
            "return document.querySelectorAll('.ambre-home-list .ambre-home-name').length === 2;",
            BOOT,
        )
        .await;
}

/// `CHROME-675`: from the dialog alone, a person hands one shared Murmure
/// space to its other member and deletes another. The deletion then goes on.
/// The device opened neither space since its last boot.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_shared_space_is_handed_over_or_deleted_from_the_dialog() {
    use crate::murmure::tests::{murmure, prompt, space_with_channel, user};
    let (alice_name, bob_name) = (user(), user());
    let alice = murmure(Arc::new(Relay::start().await), &alice_name).await;
    let bob = murmure(alice.relay(), &bob_name).await;
    space_with_channel(&alice, "Atelier", "general", &bob_name, &bob).await;
    prompt(&alice, "body", "murmure-new-space", "Bureau").await;
    alice
        .browser
        .wait_for(
            "the second space",
            "const b = document.querySelector('.murmure-space-button'); \
             return !!b && b.textContent.includes('Bureau');",
            STEP,
        )
        .await;
    prompt(&alice, ".murmure-space", "murmure-new-channel", "notes").await;
    crate::murmure::tests::open(&alice, "notes").await;
    crate::murmure::tests::invite_known_into_space(&alice, &bob_name).await;

    alice.browser.goto(&format!("{}/", alice.origin)).await;
    open_deletion(&alice).await;
    row_control(&alice, "Atelier", ".ambre-delete-transfer").await;
    follow(&alice, ".ambre-delete-heirs button").await;
    row_control(&alice, "Bureau", ".ambre-delete-document").await;
    follow(&alice, ".ambre-delete-doubt .ambre-btn-danger").await;
    follow(&alice, ".ambre-delete-continue:not([disabled])").await;
    alice
        .browser
        .wait_for(
            "the last question",
            "return !!document.querySelector('.ambre-delete-passphrase');",
            STEP,
        )
        .await;
}
