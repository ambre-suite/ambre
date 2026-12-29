//! A cold open of a space and its channel. The relay dropped the deltas of an
//! author under the snapshot that author confirmed alone (`SRV-130`).

use super::*;

/// The deltas after which the relay of these tests asks for a snapshot.
const COMPACT_AFTER: u64 = 6;

/// Waits until `relay` dropped deltas in more passes than the `before` it
/// had made.
async fn wait_trim(relay: &Relay, before: usize) {
    let deadline = std::time::Instant::now() + STEP;
    while relay.trims() == before {
        assert!(
            std::time::Instant::now() < deadline,
            "no pass dropped a delta"
        );
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    // A snapshot of the other document may still be on its way.
    tokio::time::sleep(std::time::Duration::from_secs(4)).await;
}

/// Reads the list of `page` upward from its latest message, and checks that it
/// holds `texts`, the latest first.
#[track_caller]
fn read_upward(page: &Page, texts: &[String]) -> impl Future<Output = ()> {
    read_upward_for(std::panic::Location::caller(), page, texts)
}

/// [`read_upward`], for the caller at `line`.
async fn read_upward_for(line: &std::panic::Location<'_>, page: &Page, texts: &[String]) {
    let mut before = texts.first().expect("a message");
    read_latest_for(line, page, CHANNEL, before).await;
    for (at, text) in texts.iter().enumerate().skip(1) {
        press(page, &[UP]).await;
        let deadline = std::time::Instant::now() + STEP;
        let mut polls = 0_u32;
        loop {
            let heard = page.announced().await;
            if heard.contains(text.as_str()) {
                break;
            }
            if std::time::Instant::now() >= deadline {
                let what = format!("read {heard:?} above {before:?}, not {text:?}, of {texts:?}");
                missed(line, page, &what).await;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            polls += 1;
            // A key can be lost, and the list then still reads the message
            // below. A key can be late too: the one sent again then passes
            // over the message, and the way back is down. The notice of newer
            // messages shares the live region, and may cover the message at
            // once: the list then says it again.
            if polls.is_multiple_of(20) {
                let passed = texts[at + 1..].iter().any(|t| heard.contains(t.as_str()));
                let keys: &[&str] = if heard.contains(before.as_str()) {
                    &[UP]
                } else if passed {
                    &[DOWN]
                } else {
                    &[DOWN, UP]
                };
                press(page, keys).await;
            }
        }
        before = text;
    }
}

/// `MURMURE-950`, `AUTHOR-050`: Ada and Bob talk in a channel, then Bob goes
/// away. Ada passes the threshold alone in the space and in the channel. The
/// relay drops what she sent, and keeps what Bob did. Carol then opens both
/// for the first time, and reads everything.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_newcomer_reads_a_space_and_a_channel_the_relay_trimmed() {
    let relay = Arc::new(Relay::compacting(COMPACT_AFTER).await);
    let (ada, bob, carol) = (user(), user(), user());
    let ada_page = murmure(Arc::clone(&relay), &ada).await;
    let bob_page = murmure(Arc::clone(&relay), &bob).await;
    // An invite names an account the relay knows.
    let carol_page = murmure(Arc::clone(&relay), &carol).await;
    space_with_channel(&ada_page, "Belt", "general", &bob, &bob_page).await;
    send(&ada_page, CHANNEL, "Ada one").await;
    open(&bob_page, "general").await;
    send(&bob_page, CHANNEL, "Bob one").await;
    read_latest(&ada_page, CHANNEL, "Bob one").await;
    bob_page.browser.goto("about:blank").await;

    let before = relay.trims();
    let mut texts = vec!["Ada one".to_owned(), "Bob one".to_owned()];
    for at in 0..COMPACT_AFTER {
        let text = format!("Ada more {at}");
        send(&ada_page, CHANNEL, &text).await;
        texts.push(text);
    }
    for at in 0..COMPACT_AFTER {
        let name = format!("room-{at}");
        prompt(&ada_page, ".murmure-space", "murmure-new-channel", &name).await;
        open(&ada_page, &name).await;
    }
    wait_trim(&relay, before).await;

    let link = invite_into_space(&ada_page, &carol).await;
    follow(&carol_page, &link).await;
    open(&carol_page, "general").await;
    texts.reverse();
    read_upward(&carol_page, &texts).await;
}

/// `MURMURE-950`, `AUTHOR-050`: Bob adds a channel, says a word in it and goes
/// away. Dave leaves the space, so Ada rotates its key and sends a snapshot of
/// it at once (`SYNC-048`). The relay drops what she sent below it. Carol opens
/// the space for the first time, and Bob opens it again.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_space_opens_after_the_trim_its_rotation_brings() {
    let relay = Arc::new(Relay::compacting(1_000).await);
    let (ada, bob, carol, dave) = (user(), user(), user(), user());
    let ada_page = murmure(Arc::clone(&relay), &ada).await;
    let bob_page = murmure(Arc::clone(&relay), &bob).await;
    let carol_page = murmure(Arc::clone(&relay), &carol).await;
    let dave_page = murmure(Arc::clone(&relay), &dave).await;
    space_with_channel(&ada_page, "Belt", "general", &bob, &bob_page).await;
    send(&ada_page, CHANNEL, "Ada one").await;
    open(&bob_page, "general").await;
    prompt(&bob_page, ".murmure-space", "murmure-new-channel", "bobs").await;
    open(&bob_page, "bobs").await;
    send(&bob_page, CHANNEL, "Bob one").await;
    open(&ada_page, "bobs").await;
    read_latest(&ada_page, CHANNEL, "Bob one").await;
    let link = invite_into_space(&ada_page, &dave).await;
    follow(&dave_page, &link).await;
    let space = last_invited_space();
    bob_page.browser.goto("about:blank").await;

    // The space is open there once its catalogue shows.
    dave_page
        .browser
        .wait_for(
            "the catalogue of the space",
            "return document.body.innerText.includes('general');",
            STEP,
        )
        .await;
    let before = relay.trims();
    let left = dave_page
        .browser
        .script(
            "window.wasmBindings.leave_space(arguments[0]); return true;",
            json!([space]),
        )
        .await;
    assert_eq!(left, json!(true));
    wait_trim(&relay, before).await;

    let link = invite_into_space(&ada_page, &carol).await;
    follow(&carol_page, &link).await;
    open(&carol_page, "bobs").await;
    read_latest(&carol_page, CHANNEL, "Bob one").await;
    open(&carol_page, "general").await;
    read_latest(&carol_page, CHANNEL, "Ada one").await;

    bob_page
        .browser
        .goto(&format!("{}/murmure/{space}", bob_page.origin))
        .await;
    open(&bob_page, "general").await;
    read_latest(&bob_page, CHANNEL, "Ada one").await;
}

/// `SYNC-227`, `SYNC-403`: Bob joined a public channel alone, talks in it,
/// then leaves the space alone. Ada talks on under the next key. Ada reloads,
/// and Carol opens the channel for the first time: both read everything. Bob
/// comes back into the space, reads it all, and is read again.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_channel_opens_for_everyone_after_a_member_leaves_its_space() {
    let relay = Arc::new(Relay::start().await);
    let (ada, bob, carol) = (user(), user(), user());
    let ada_page = murmure(Arc::clone(&relay), &ada).await;
    let bob_page = murmure(Arc::clone(&relay), &bob).await;
    let carol_page = murmure(Arc::clone(&relay), &carol).await;
    space_with_channel(&ada_page, "Belt", "general", &bob, &bob_page).await;
    send(&ada_page, CHANNEL, "Ada one").await;
    open(&bob_page, "general").await;
    read_arrival(&bob_page, "Ada one").await;
    send(&bob_page, CHANNEL, "Bob one").await;
    read_arrival(&ada_page, "Bob one").await;

    let space = last_invited_space();
    bob_page
        .browser
        .script(
            "window.wasmBindings.leave_space(arguments[0]); return true;",
            json!([space]),
        )
        .await;
    bob_page
        .browser
        .wait_for(
            "the space left",
            "return !document.querySelector('.murmure-entry');",
            STEP,
        )
        .await;
    send(&ada_page, CHANNEL, "Ada two").await;
    let mut texts = ["Ada two", "Bob one", "Ada one"]
        .map(str::to_owned)
        .to_vec();
    // No page says that its words left. A second device that reads them does,
    // and Ada can then close her page.
    let ada_again = murmure(Arc::clone(&relay), &ada).await;
    open(&ada_again, "general").await;
    read_upward(&ada_again, &texts).await;
    ada_again.browser.goto("about:blank").await;
    reload(&ada_page).await;
    open(&ada_page, "general").await;
    read_upward(&ada_page, &texts).await;
    let link = invite_into_space(&ada_page, &carol).await;
    follow(&carol_page, &link).await;
    open(&carol_page, "general").await;
    read_upward(&carol_page, &texts).await;

    let link = invite_known_into_space(&ada_page, &bob).await;
    follow(&bob_page, &link).await;
    open(&bob_page, "general").await;
    read_upward(&bob_page, &texts).await;
    send(&bob_page, CHANNEL, "Bob two").await;
    read_arrival(&ada_page, "Bob two").await;
    texts.insert(0, "Bob two".to_owned());
    reload(&carol_page).await;
    open(&carol_page, "general").await;
    read_upward(&carol_page, &texts).await;
}

/// `SRV-496`, `MURMURE-953`: Bob leaves the space and comes back, then talks
/// alone past the threshold while Ada is away. The relay trims under the
/// snapshot he sealed. Carol opens the channel for the first time, and reads
/// everything.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_newcomer_reads_all_that_a_returned_member_wrote_alone() {
    let relay = Arc::new(Relay::compacting(COMPACT_AFTER).await);
    let (ada, bob, carol) = (user(), user(), user());
    let ada_page = murmure(Arc::clone(&relay), &ada).await;
    let bob_page = murmure(Arc::clone(&relay), &bob).await;
    let carol_page = murmure(Arc::clone(&relay), &carol).await;
    space_with_channel(&ada_page, "Belt", "general", &bob, &bob_page).await;
    send(&ada_page, CHANNEL, "Ada one").await;
    open(&bob_page, "general").await;
    read_arrival(&bob_page, "Ada one").await;
    send(&bob_page, CHANNEL, "Bob one").await;
    read_arrival(&ada_page, "Bob one").await;

    let space = last_invited_space();
    bob_page
        .browser
        .script(
            "window.wasmBindings.leave_space(arguments[0]); return true;",
            json!([space]),
        )
        .await;
    bob_page
        .browser
        .wait_for(
            "the space left",
            "return !document.querySelector('.murmure-entry');",
            STEP,
        )
        .await;
    let back = invite_known_into_space(&ada_page, &bob).await;
    follow(&bob_page, &back).await;
    open(&bob_page, "general").await;
    let mut texts = vec!["Ada one".to_owned(), "Bob one".to_owned()];
    read_upward(&bob_page, &["Bob one".to_owned(), "Ada one".to_owned()]).await;
    let link = invite_into_space(&ada_page, &carol).await;
    // Ada closes the segment her rotation locked, and says so nowhere.
    tokio::time::sleep(std::time::Duration::from_secs(8)).await;
    ada_page.browser.goto("about:blank").await;
    let before = relay.trims();
    for at in 0..COMPACT_AFTER * 2 + 2 {
        let text = format!("Back {at}");
        let held = relay.deltas();
        send(&bob_page, CHANNEL, &text).await;
        // No page says that its words left, and Bob closes his soon.
        let deadline = std::time::Instant::now() + STEP;
        while relay.deltas() == held {
            assert!(std::time::Instant::now() < deadline, "{text} never left");
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        texts.push(text);
    }
    let deadline = std::time::Instant::now() + STEP;
    while relay.trims() == before {
        assert!(std::time::Instant::now() < deadline, "no trim");
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    bob_page.browser.goto("about:blank").await;

    follow(&carol_page, &link).await;
    open(&carol_page, "general").await;
    texts.reverse();
    read_upward(&carol_page, &texts).await;
}

/// Leaves the open channel `name` from its header: Hide, then Leave instead.
async fn leave_channel(page: &Page, name: &str) {
    click_shown(page, ".murmure-hide-toggle").await;
    click_shown(page, ".murmure-hide-leave").await;
    page.browser
        .wait_for(
            "the channel left",
            &format!(
                "return document.querySelector('.murmure-channel-name')?.textContent !== {};",
                Value::String(name.to_owned())
            ),
            STEP,
        )
        .await;
}

/// Walks the list of `page` down until it reads a message that holds `text`.
/// A list keeps the message its reader heard last, so [`read_latest`] would
/// climb away from a message that arrives after a first read.
#[track_caller]
fn read_arrival(page: &Page, text: &str) -> impl Future<Output = ()> {
    read_arrival_for(std::panic::Location::caller(), page, text)
}

/// [`read_arrival`], for the caller at `line`.
async fn read_arrival_for(line: &std::panic::Location<'_>, page: &Page, text: &str) {
    let deadline = std::time::Instant::now() + STEP;
    let at = reachable(page, CHANNEL, false).await;
    page.browser.perform(json!([drag(at, at, 0)])).await;
    press(page, &[UP]).await;
    loop {
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        let heard = page.announced().await;
        if heard.contains(text) {
            return;
        }
        if std::time::Instant::now() >= deadline {
            missed(
                line,
                page,
                &format!("the list read {heard:?}, not {text:?}"),
            )
            .await;
        }
        press(page, &[DOWN]).await;
    }
}

/// Who writes alone in the channel while Ada and Bob both read it.
#[derive(Clone, Copy)]
enum Writer {
    /// Bob seals the snapshots, and Ada confirms them.
    Leaver,
    /// Ada seals them, and Bob confirms them.
    Stayer,
}

/// Ada and Bob talk until the relay trims under a snapshot one of them sealed
/// and the other confirmed. Bob reloads and leaves the channel with its
/// button. Ada invites Carol, who reads every message.
async fn a_newcomer_reads_all_after_a_leave(writer: Writer) {
    let relay = Arc::new(Relay::compacting(COMPACT_AFTER).await);
    let (ada, bob, carol) = (user(), user(), user());
    let ada_page = murmure(Arc::clone(&relay), &ada).await;
    let bob_page = murmure(Arc::clone(&relay), &bob).await;
    let carol_page = murmure(Arc::clone(&relay), &carol).await;
    space_with_channel(&ada_page, "Belt", "general", &bob, &bob_page).await;
    send(&ada_page, CHANNEL, "Ada one").await;
    open(&bob_page, "general").await;
    read_arrival(&bob_page, "Ada one").await;
    send(&bob_page, CHANNEL, "Bob one").await;
    read_arrival(&ada_page, "Bob one").await;
    let mut texts = vec!["Ada one".to_owned(), "Bob one".to_owned()];
    let (from, to) = match writer {
        Writer::Leaver => (&bob_page, &ada_page),
        Writer::Stayer => (&ada_page, &bob_page),
    };
    let before = relay.trims();
    // Several snapshots: the relay keeps the two latest ones.
    for at in 0..COMPACT_AFTER * 2 + 2 {
        let text = format!("More {at}");
        send(from, CHANNEL, &text).await;
        texts.push(text);
    }
    read_arrival(to, texts.last().expect("a message")).await;
    wait_trim(&relay, before).await;

    reload(&bob_page).await;
    open(&bob_page, "general").await;
    leave_channel(&bob_page, "general").await;

    let link = invite_into_space(&ada_page, &carol).await;
    follow(&carol_page, &link).await;
    open(&carol_page, "general").await;
    texts.reverse();
    read_upward(&carol_page, &texts).await;
}

/// `SYNC-401`: the leaver sealed the snapshot the channel opens from. They
/// wrote nothing between their reload and their departure.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_newcomer_reads_a_channel_whose_snapshot_a_past_member_sealed() {
    a_newcomer_reads_all_after_a_leave(Writer::Leaver).await;
}

/// The leaver confirmed the snapshot the channel opens from. Its author still
/// stands behind it, so the channel opens here with no name in the departure.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_newcomer_reads_a_channel_whose_snapshot_a_past_member_confirmed() {
    a_newcomer_reads_all_after_a_leave(Writer::Stayer).await;
}

/// `MURMURE-954`: Bob founds a channel and seals the snapshots of its `meta`,
/// which hold its creation. The relay trims under them. He leaves the channel,
/// and Carol opens it for the first time.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_newcomer_opens_a_channel_whose_founder_left() {
    let relay = Arc::new(Relay::compacting(1).await);
    let (ada, bob, carol) = (user(), user(), user());
    let ada_page = murmure(Arc::clone(&relay), &ada).await;
    let bob_page = murmure(Arc::clone(&relay), &bob).await;
    let carol_page = murmure(Arc::clone(&relay), &carol).await;
    space_with_channel(&ada_page, "Belt", "general", &bob, &bob_page).await;
    open(&bob_page, "general").await;
    let before = relay.trims();
    prompt(&bob_page, ".murmure-space", "murmure-new-channel", "bobs").await;
    open(&bob_page, "bobs").await;
    send(&bob_page, CHANNEL, "Bob one").await;
    open(&ada_page, "bobs").await;
    read_arrival(&ada_page, "Bob one").await;
    send(&ada_page, CHANNEL, "Ada one").await;
    read_arrival(&bob_page, "Ada one").await;
    wait_trim(&relay, before).await;
    leave_channel(&bob_page, "bobs").await;

    let link = invite_into_space(&ada_page, &carol).await;
    follow(&carol_page, &link).await;
    open(&carol_page, "bobs").await;
    read_upward(&carol_page, &["Ada one", "Bob one"].map(str::to_owned)).await;
}

/// `MURMURE-956`: a member leaves the space, so the segment owes a close. Ada
/// closes it with her socket cut, then goes away: the relay registers a
/// successor and never gets a byte of it. Bob writes. He founds the successor
/// in her place, his words land in it, and Carol reads the whole channel.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_successor_its_creator_left_empty_is_founded_by_the_next_member() {
    let relay = Arc::new(Relay::start().await);
    let (ada, bob, carol, dave) = (user(), user(), user(), user());
    let ada_page = murmure(Arc::clone(&relay), &ada).await;
    let bob_page = murmure(Arc::clone(&relay), &bob).await;
    let carol_page = murmure(Arc::clone(&relay), &carol).await;
    let dave_page = murmure(Arc::clone(&relay), &dave).await;
    space_with_channel(&ada_page, "Belt", "general", &bob, &bob_page).await;
    send(&ada_page, CHANNEL, "Ada one").await;
    open(&bob_page, "general").await;
    read_arrival(&bob_page, "Ada one").await;
    // Carol joins the space, and opens the channel only at the end.
    let link = invite_into_space(&ada_page, &carol).await;
    follow(&carol_page, &link).await;
    let link = invite_into_space(&ada_page, &dave).await;
    follow(&dave_page, &link).await;
    open(&dave_page, "general").await;
    // The client that rotates a key is the one that closes, and the first to
    // see the departure rotates. So Ada is alone when Dave leaves.
    ada_page.link.cut_at("/segments");
    for page in [&bob_page, &carol_page] {
        page.browser.goto("about:blank").await;
    }
    dave_page
        .browser
        .script(
            "window.wasmBindings.leave_space(arguments[0]); return true;",
            json!([last_invited_space()]),
        )
        .await;
    dave_page
        .browser
        .wait_for(
            "the space left",
            "return !document.querySelector('.murmure-entry');",
            STEP,
        )
        .await;
    // Ada rotates the key, then closes the segment. No screen shows it.
    let deadline = std::time::Instant::now() + STEP;
    while !ada_page.link.is_cut() {
        assert!(std::time::Instant::now() < deadline, "Ada asked no close");
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    // The answer of the relay, which gives her the successor.
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    ada_page.browser.goto("about:blank").await;

    open_murmure(&bob_page).await;
    open(&bob_page, "general").await;
    read_arrival(&bob_page, "Ada one").await;
    send(&bob_page, CHANNEL, "Bob one").await;
    // Bob fetches the successor five times before he founds it.
    tokio::time::sleep(std::time::Duration::from_secs(30)).await;
    send(&bob_page, CHANNEL, "Bob two").await;

    open_murmure(&carol_page).await;
    open(&carol_page, "general").await;
    let texts = ["Bob two", "Bob one", "Ada one"].map(str::to_owned);
    read_upward(&carol_page, &texts).await;
}
