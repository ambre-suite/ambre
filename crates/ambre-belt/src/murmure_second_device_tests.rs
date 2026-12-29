//! A second device of an invited member, on which nobody follows a link
//! (`ambre-spec-membership.md` section 3).

use super::private_channel::{create_private, invite_into};
use super::*;

/// `SYNC-424`, `SYNC-425`: Bob follows Ada's link on his laptop, and reads a
/// public and a private channel there. He then signs in on his phone, with no
/// link. The space opens, and both channels read.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn an_invited_member_reads_their_space_on_a_second_device() {
    let relay = Arc::new(Relay::start().await);
    let (ada, bob) = (user(), user());
    let ada_page = murmure(Arc::clone(&relay), &ada).await;
    let laptop = murmure(Arc::clone(&relay), &bob).await;
    space_with_channel(&ada_page, "Belt", "general", &bob, &laptop).await;
    send(&ada_page, CHANNEL, "First words").await;
    open(&laptop, "general").await;
    read_latest(&laptop, CHANNEL, "First words").await;
    create_private(&ada_page, "budget").await;
    send(&ada_page, CHANNEL, "Between us").await;
    invite_into(&ada_page, &laptop, "budget").await;
    read_latest(&laptop, CHANNEL, "Between us").await;

    let phone = murmure(relay, &bob).await;
    open(&phone, "general").await;
    read_latest(&phone, CHANNEL, "First words").await;
    let entry = entry_js("Private channel");
    phone
        .browser
        .wait_for(
            "the private channel in the sidebar",
            &format!(
                "const e = {entry} || {}; if (!e) return false; e.click(); return true;",
                entry_js("budget")
            ),
            STEP,
        )
        .await;
    read_latest(&phone, CHANNEL, "Between us").await;
    send(&phone, CHANNEL, "From the phone").await;
    open(&ada_page, "budget").await;
    read_latest(&ada_page, CHANNEL, "From the phone").await;
}

/// `SYNC-428`: Bob's phone shows Murmure while he follows Ada's link on his
/// laptop. The space comes to the phone by itself, and its channel reads.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_space_joined_on_one_device_comes_to_the_other() {
    let relay = Arc::new(Relay::start().await);
    let (ada, bob) = (user(), user());
    let ada_page = murmure(Arc::clone(&relay), &ada).await;
    let laptop = murmure(Arc::clone(&relay), &bob).await;
    let phone = murmure(relay, &bob).await;
    space_with_channel(&ada_page, "Belt", "general", &bob, &laptop).await;
    send(&ada_page, CHANNEL, "First words").await;
    open(&laptop, "general").await;
    open(&phone, "general").await;
    read_latest(&phone, CHANNEL, "First words").await;
}

/// `SYNC-424`, `SYNC-425`: Bob opens the document Alice shared from her link,
/// on his laptop. On a second device he opens its address with no link, and
/// reads it.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn an_invited_member_reads_a_document_on_a_second_device() {
    let alice = Page::new_document("prose").await;
    crate::prose::tests::write(&alice, "Hello").await;
    crate::prose::tests::wait_counted(&alice, "5 characters").await;
    let bob = user();
    let laptop = Page::home(alice.relay()).await;
    laptop.sign_in(&bob).await;
    alice.share_with(&bob).await;
    crate::prose::tests::open_document_of(&laptop, &alice).await;
    crate::prose::tests::wait_counted(&laptop, "5 characters").await;

    let second = Page::home(alice.relay()).await;
    second.sign_in(&bob).await;
    let link = alice.invite_link().await;
    let address = link.split('#').next().expect("a path");
    assert_ne!(address, link, "the link carried a pin");
    second
        .browser
        .goto(&format!("{}{address}", second.origin))
        .await;
    second.wait_canvas().await;
    crate::prose::tests::wait_counted(&second, "5 characters").await;
}

/// `CHROME-757`: Bob was invited, and followed no link on any
/// device. A card asks for the link in place of the document. `SYNC-431`: he pastes
/// the link over the address of that very page, and reads the document.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn an_invited_member_who_followed_no_link_is_asked_for_it() {
    let alice = Page::new_document("prose").await;
    crate::prose::tests::write(&alice, "Hello").await;
    let bob = user();
    let page = Page::home(alice.relay()).await;
    page.sign_in(&bob).await;
    alice.share_with(&bob).await;
    let link = alice.invite_link().await;
    let address = link.split('#').next().expect("a path");
    page.browser
        .goto(&format!("{}{address}", page.origin))
        .await;
    page.browser
        .wait_for(
            "the words that ask for the link of the document",
            "return document.body.textContent.includes( \
               'This document was shared with you. To read it, open its invite link');",
            STEP,
        )
        .await;

    // The link lands in the address of the page that asks for it, so it changes
    // the fragment alone.
    page.browser.goto(&format!("{}{link}", page.origin)).await;
    page.browser
        .wait_for(
            "the card gone",
            "return !document.querySelector('.ambre-gone-card');",
            BOOT,
        )
        .await;
    crate::prose::tests::wait_counted(&page, "5 characters").await;
}
