//! A call of a direct message, on a page that shows a document
//! (`features/ambre-spec-murmure-calls.md` section 3, the ring).

use super::private_channel::tap;
use super::*;

/// The alert of a call that rings on the page.
const ALERT: &str = "return document.querySelector('.murmure-ring-title')?.textContent ?? null;";

/// The longest a second device may take to fall silent. A ring that waits for its timeout
/// lasts 30 s, so a pass is no timeout.
const AT_ONCE: std::time::Duration = std::time::Duration::from_secs(15);

/// Waits until the alert leaves the page.
async fn silent(page: &Page) {
    page.browser
        .wait_for(
            "a page that rings no more",
            "return !document.querySelector('.murmure-ring');",
            STEP,
        )
        .await;
}

/// [`the_document_of`] under names of the test.
async fn ada_and_the_document_of_bob(relay: Arc<Relay>) -> (Page, Page, String) {
    let (ada, bob) = (user(), user());
    let (ada_page, bob_page) = the_document_of(relay, &ada, &bob).await;
    (ada_page, bob_page, ada)
}

/// Ada and Bob in one space, with a direct message that Ada shows. Bob has a Prose document
/// open, and no page of Murmure.
pub(super) async fn the_document_of(relay: Arc<Relay>, ada: &str, bob: &str) -> (Page, Page) {
    let ada_page = murmure(Arc::clone(&relay), ada).await;
    let bob_page = murmure(relay, bob).await;
    space_with_channel(&ada_page, "Belt", "general", bob, &bob_page).await;
    open(&bob_page, "general").await;
    leave_pane(&ada_page).await;
    message_member(&bob_page, ada).await;
    assert_eq!(wait_direct(&bob_page).await, ada);
    send(&bob_page, CHANNEL, "Call me").await;
    assert_eq!(wait_direct(&ada_page).await, bob);
    open(&ada_page, bob).await;
    read_latest(&ada_page, CHANNEL, "Call me").await;
    bob_page.open_new("prose").await;
    crate::prose::tests::write(&bob_page, "Notes").await;
    crate::prose::tests::wait_counted(&bob_page, "5 characters").await;
    (ada_page, bob_page)
}

/// Ada calls, and the page of Bob rings under her name.
pub(super) async fn ring(ada_page: &Page, bob_page: &Page, ada: &str) {
    tap(ada_page, ".murmure-channel-header .murmure-call-start").await;
    let title = bob_page
        .browser
        .wait_for("the ring", ALERT, ROSTER_WAIT)
        .await;
    assert_eq!(title, json!(format!("{ada} is calling you")));
}

/// `MURMURE-641`, `MURMURE-1008`: Ada calls Bob, who writes in a Prose document. The document
/// rings, and his letters still land in it. `MURMURE-1009`: he presses accept. Murmure opens in a
/// new tab, in the call and in their conversation, and the document stays.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_call_rings_a_document_and_opens_in_a_new_tab() {
    let sfu = crate::call::Sfu::start(None).await;
    let relay = Arc::new(Relay::start_with(&sfu.relay_env()).await);
    let (ada_page, bob_page, ada) = ada_and_the_document_of_bob(relay).await;
    let path = "return location.pathname;";
    let document = bob_page.browser.script(path, json!([])).await;
    let before = bob_page.browser.tabs().await;

    ring(&ada_page, &bob_page, &ada).await;
    bob_page.type_keys("more").await;
    crate::prose::tests::wait_counted(&bob_page, "9 characters").await;
    tap(&bob_page, ".murmure-ring-accept").await;
    silent(&bob_page).await;
    assert_eq!(bob_page.browser.script(path, json!([])).await, document);

    let deadline = std::time::Instant::now() + STEP;
    let fresh = loop {
        let tabs = bob_page.browser.tabs().await;
        if let Some(tab) = tabs.into_iter().find(|tab| !before.contains(tab)) {
            break tab;
        }
        assert!(std::time::Instant::now() < deadline, "no new tab");
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    };
    bob_page.browser.show_tab(&fresh).await;
    let joined = bob_page
        .browser
        .wait_for(
            "the call in the new tab",
            "return document.querySelector('.murmure-channel-header .murmure-call-hang-up') \
               ? [location.href.slice(location.origin.length), \
                  document.querySelector('.murmure-channel-name')?.textContent] : null;",
            ROSTER_WAIT,
        )
        .await;
    assert_eq!(
        joined,
        json!(["/murmure", ada]),
        "the address names no call"
    );
    // Ada waits for an answer no more, and stays in the call past the time of a ring.
    tokio::time::sleep(std::time::Duration::from_secs(31)).await;
    let still = "return !!document.querySelector('.murmure-channel-header .murmure-call-hang-up');";
    for page in [&ada_page, &bob_page] {
        assert_eq!(page.browser.script(still, json!([])).await, json!(true));
    }
}

/// `MURMURE-642`: Bob declines from the document, and the page of Ada says so. `MURMURE-1012`:
/// Ada calls again and gives up. The document says that she called, with the way to write back.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_document_declines_a_call_and_says_the_one_it_missed() {
    let sfu = crate::call::Sfu::start(None).await;
    let relay = Arc::new(Relay::start_with(&sfu.relay_env()).await);
    let (ada_page, bob_page, ada) = ada_and_the_document_of_bob(relay).await;

    ring(&ada_page, &bob_page, &ada).await;
    tap(&bob_page, ".murmure-ring-decline").await;
    silent(&bob_page).await;
    ada_page
        .browser
        .wait_for(
            "the word of the decline",
            "return document.querySelector('.murmure-call-unanswered')?.textContent === 'Call declined';",
            STEP,
        )
        .await;

    ring(&ada_page, &bob_page, &ada).await;
    tap(&ada_page, ".murmure-channel-header .murmure-call-hang-up").await;
    bob_page.wait_toast(&format!("{ada} called you at")).await;
    silent(&bob_page).await;
    let action = "return document.querySelector('.ambre-toast-action')?.textContent;";
    assert_eq!(
        bob_page.browser.script(action, json!([])).await,
        json!("Write back")
    );
}

/// `MURMURE-1018`: Bob has two devices. Ada calls, both ring, and he accepts on one. The other
/// falls silent long before the timeout, and says nothing of a missed call. She calls again, and he
/// declines on the other device: the first one falls silent too.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn an_answer_on_one_device_silences_the_other() {
    let sfu = crate::call::Sfu::start(None).await;
    let relay = Arc::new(Relay::start_with(&sfu.relay_env()).await);
    let (ada, bob) = (user(), user());
    let (ada_page, laptop) = the_document_of(Arc::clone(&relay), &ada, &bob).await;
    let phone = murmure(relay, &bob).await;
    leave_pane(&phone).await;
    wait_direct(&phone).await;

    ring(&ada_page, &laptop, &ada).await;
    phone
        .browser
        .wait_for("the ring of the phone", ALERT, STEP)
        .await;
    let since = std::time::Instant::now();
    tap(&phone, ".murmure-ring-accept").await;
    silent(&laptop).await;
    println!("accept: silent after {:?}", since.elapsed());
    assert!(since.elapsed() < AT_ONCE, "{:?}", since.elapsed());
    phone
        .browser
        .wait_for(
            "the call on the phone",
            "return !!document.querySelector('.murmure-call-hang-up');",
            ROSTER_WAIT,
        )
        .await;
    let toast = "return document.querySelector('.ambre-toast')?.textContent ?? null;";
    let said = laptop.browser.script(toast, json!([])).await;
    assert_eq!(said, json!(null), "an answered call was missed");

    tap(&phone, ".murmure-call-hang-up").await;
    tap(&ada_page, ".murmure-channel-header .murmure-call-hang-up").await;
    ring(&ada_page, &laptop, &ada).await;
    phone
        .browser
        .wait_for("the second ring of the phone", ALERT, STEP)
        .await;
    let since = std::time::Instant::now();
    tap(&laptop, ".murmure-ring-decline").await;
    silent(&phone).await;
    println!("decline: silent after {:?}", since.elapsed());
    assert!(since.elapsed() < AT_ONCE, "{:?}", since.elapsed());
}
