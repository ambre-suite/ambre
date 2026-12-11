use serde_json::{Value, json};

use super::*;
use crate::driver::Browser;

/// What one page decoded so far: audio samples and video pictures.
async fn decoded(browser: &Browser) -> Value {
    browser
        .script_async(
            "const done = arguments[arguments.length - 1]; \
             if (window.callError) { done({ error: window.callError }); return; } \
             window.callStats().then(done, (e) => done({ error: String(e) }));",
            json!([]),
        )
        .await
}

/// `CALL-037`, `CALL-036`: two browsers join one room on the signalling port of the SFU.
/// No relay runs, and each browser decodes the audio and the video of the other.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs the SFU binary and a browser driver; run just test-browser"
)]
async fn two_browsers_decode_each_other_through_the_sfu() {
    let sfu = Sfu::start(None).await;
    let page = serve_page().await;
    let room = drawn();
    let mut browsers = Vec::new();
    for _ in 0..2 {
        let url = sfu.page(&page, room);
        let downloads = std::env::temp_dir().join(format!("belt-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&downloads).expect("a download directory");
        let browser = Browser::start(&downloads).await;
        browser.goto(&url).await;
        browsers.push((browser, downloads));
    }
    // A frame decoded every 33 ms for 1 s, and 1 s of audio at 48 kHz, on each side.
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut seen = Vec::new();
    loop {
        seen.clear();
        for (browser, _) in &browsers {
            seen.push(decoded(browser).await);
        }
        assert!(
            seen.iter().all(|s| s.get("error").is_none()),
            "a page failed: {seen:?}"
        );
        let done = seen.iter().all(|s| {
            // An engine that reports no sample counter falls back to the packets it
            // received: 50 packets of 20 ms.
            let audio = s["samples"].as_f64().map_or_else(
                || s["packets"].as_f64().unwrap_or(0.0) >= 50.0,
                |samples| samples >= 48_000.0,
            );
            audio && s["video"].as_f64().unwrap_or(0.0) >= 30.0
        });
        if done {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "within 30 s, the two pages decoded {seen:?}"
        );
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    for (browser, downloads) in browsers {
        drop(browser);
        let _ = std::fs::remove_dir_all(downloads);
    }
}

/// `CALL-116`, audit `N11`, in the browser: two browsers join one room through the SFU
/// binary, each under an admission of sender index 0. Mallory writes index 1 into the
/// chunk header of each frame she sends. Her packets leave her browser, and Ada decodes
/// none of them, audio or video. Mallory decodes Ada, so the call carries media.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs the SFU binary and a browser driver; run just test-browser"
)]
async fn a_chunk_under_another_sender_index_reaches_nobody() {
    let sfu = Sfu::start(None).await;
    let page = serve_page().await;
    let room = drawn();
    let urls = [
        sfu.page(&page, room),
        format!("{}&forge=1", sfu.page(&page, room)),
    ];
    let mut browsers = Vec::new();
    for url in &urls {
        let downloads = std::env::temp_dir().join(format!("belt-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&downloads).expect("a download directory");
        let browser = Browser::start(&downloads).await;
        browser.goto(url).await;
        browsers.push((browser, downloads));
    }
    let (ada, mallory) = match browsers.as_slice() {
        [ada, mallory] => (&ada.0, &mallory.0),
        _ => panic!("two pages"),
    };
    // Mallory decodes 1 s of Ada, and sends at least as long: 50 packets of 20 ms.
    let deadline = Instant::now() + Duration::from_secs(30);
    let seen = loop {
        let (a, m) = (decoded(ada).await, decoded(mallory).await);
        assert!(
            a.get("error").is_none() && m.get("error").is_none(),
            "a page failed: {a} {m}"
        );
        let heard = m["samples"].as_f64().map_or_else(
            || m["packets"].as_f64().unwrap_or(0.0) >= 50.0,
            |samples| samples >= 48_000.0,
        );
        if heard
            && m["video"].as_f64().unwrap_or(0.0) >= 30.0
            && m["sent"].as_f64().unwrap_or(0.0) >= 100.0
        {
            break a;
        }
        assert!(
            Instant::now() < deadline,
            "within 30 s, Mallory decoded and sent {m}"
        );
        tokio::time::sleep(Duration::from_millis(250)).await;
    };
    assert_eq!(
        seen["video"].as_f64(),
        Some(0.0),
        "Ada decoded a picture under another index: {seen}"
    );
    assert_eq!(
        seen["packets"].as_f64(),
        Some(0.0),
        "Ada received audio under another index: {seen}"
    );
    for (browser, downloads) in browsers {
        drop(browser);
        let _ = std::fs::remove_dir_all(downloads);
    }
}

/// What one page decoded so far, when it first decoded each kind, and its tones.
async fn heard(browser: &Browser) -> Value {
    browser
        .script_async(
            "const done = arguments[arguments.length - 1]; \
             if (window.callError) { done({ error: window.callError }); return; } \
             window.callStats().then((s) => done(Object.assign(s, { \
               firstPicture: window.firstPicture, firstAudio: window.firstAudio, \
               beeps: window.beeps, heard: window.heard })), \
               (e) => done({ error: String(e) }));",
            json!([]),
        )
        .await
}

/// `CALL-155`, `CALL-156`, audit `P60`: a browser is relayed through TURN over TCP alone.
/// It holds a credential of 30 s, which the SFU renews 10 s before its expiry. The seat is
/// renewed every 3 s, as heartbeats renew it. The page restarts ICE with the fresh
/// credential, onto a new relay allocation. Past the expiry of the first credential, the
/// call still flows both ways through TURN.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs the SFU binary, coturn and a browser driver; run just test-browser"
)]
async fn a_relayed_call_flows_past_the_expiry_of_its_first_credential() {
    let turn = Turn::start(Duration::from_millis(75)).await;
    let lifetime = Duration::from_secs(30);
    let sfu = Sfu::start_lasting(&turn, lifetime, Duration::from_secs(10)).await;
    let page = serve_page().await;
    let room = drawn();
    let every = Duration::from_secs(3);
    let urls = [
        sfu.page(&page, room),
        format!("{}&turn=1", sfu.renewed_page(&page, room, 30, every)),
    ];
    let mut browsers = Vec::new();
    for url in &urls {
        let downloads = std::env::temp_dir().join(format!("belt-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&downloads).expect("a download directory");
        let browser = Browser::start(&downloads).await;
        browser.goto(url).await;
        browsers.push((browser, downloads));
    }
    let joined = Instant::now();
    let (direct, relayed) = match browsers.as_slice() {
        [direct, relayed] => (&direct.0, &relayed.0),
        _ => panic!("two pages"),
    };
    let deadline = joined + Duration::from_secs(30);
    let first = loop {
        let s = heard(relayed).await;
        assert!(s.get("error").is_none(), "the relayed page failed: {s}");
        if s["video"].as_f64().unwrap_or(0.0) > 0.0 && s["relay"] == json!("relay/tcp") {
            break s;
        }
        assert!(
            Instant::now() < deadline,
            "within 30 s, the relayed page decoded {s}"
        );
        tokio::time::sleep(Duration::from_millis(250)).await;
    };
    // The first credential expired 30 s after the join. The page waits past it, with
    // room for the restart that a renewal 10 s before it started.
    tokio::time::sleep_until((joined + lifetime + Duration::from_secs(10)).into()).await;
    let (d0, r0) = (decoded(direct).await, heard(relayed).await);
    assert!(r0.get("error").is_none(), "the relayed page failed: {r0}");
    assert!(
        r0["restarts"].as_u64().unwrap_or(0) >= 1,
        "the page restarted no ICE: {r0}"
    );
    assert_eq!(r0["relay"], json!("relay/tcp"), "the page left TURN: {r0}");
    assert_ne!(
        r0["local"], first["local"],
        "the restart kept the first allocation: {first} then {r0}"
    );
    tokio::time::sleep(Duration::from_secs(3)).await;
    let (d1, r1) = (decoded(direct).await, heard(relayed).await);
    for (name, before, after) in [("direct", &d0, &d1), ("relayed", &r0, &r1)] {
        for counter in ["video", "packets"] {
            assert!(
                after[counter].as_f64().unwrap_or(0.0) > before[counter].as_f64().unwrap_or(0.0),
                "past the expiry, the {name} page decoded no more {counter}: {before} then {after}"
            );
        }
    }
    drop(turn);
    for (browser, downloads) in browsers {
        drop(browser);
        let _ = std::fs::remove_dir_all(downloads);
    }
}

/// The mouth-to-ear delays one page heard: each onset it heard, less the last onset the
/// other page sent before it.
fn mouth_to_ear(sent: &Value, heard: &Value) -> Vec<f64> {
    let sent: Vec<f64> = sent
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_f64)
        .collect();
    heard
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_f64)
        .filter_map(|h| {
            sent.iter()
                .copied()
                .filter(|s| *s <= h)
                .fold(None, |best: Option<f64>, s| {
                    Some(best.map_or(s, |b| b.max(s)))
                })
                .map(|s| h - s)
                .filter(|d| *d < 1000.0)
        })
        .collect()
}

/// `CALL-042`, `CALL-014`: a browser gathers TURN relay candidates over TCP alone, on port
/// 443 at 150 ms of round trip. Its credential is the one the SFU minted for its pseudonym,
/// under the secret the SFU and coturn alone share. It decodes the audio and the video of the
/// call within the budget of 5 s. The test prints mouth to ear in each direction.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs the SFU binary, coturn and a browser driver; run just test-browser"
)]
async fn a_browser_on_tcp_443_alone_decodes_the_call_through_turn() {
    // `BELT_TURN_DELAY_MS` changes the one-way delay of the TCP leg, 75 ms by default.
    let delay = std::env::var("BELT_TURN_DELAY_MS")
        .ok()
        .and_then(|d| d.parse().ok())
        .unwrap_or(75);
    let turn = Turn::start(Duration::from_millis(delay)).await;
    let sfu = Sfu::start(Some(&turn)).await;
    let page = serve_page().await;
    let room = drawn();
    // The relayed page uses the TURN server the SFU hands it, with the credential the SFU
    // minted for its pseudonym. coturn admits no other.
    let urls = [
        format!("{}&beep=1", sfu.page(&page, room)),
        format!("{}&beep=1&turn=1", sfu.page(&page, room)),
    ];
    let mut browsers = Vec::new();
    for url in &urls {
        let downloads = std::env::temp_dir().join(format!("belt-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&downloads).expect("a download directory");
        let browser = Browser::start(&downloads).await;
        browser.goto(url).await;
        browsers.push((browser, downloads));
    }
    let deadline = Instant::now() + Duration::from_secs(30);
    let relayed = loop {
        let (relay_page, _) = browsers.get(1).expect("the relayed page");
        let s = heard(relay_page).await;
        assert!(s.get("error").is_none(), "the relayed page failed: {s}");
        // Chrome reports the selected pair `in-progress` while a consent check is in
        // flight, for about 150 ms every 2.5 s. A single read can land in that window, so
        // the loop also waits for the pair to read `succeeded` once.
        if s["firstPicture"].is_number() && s["firstAudio"].is_number() && !s["relay"].is_null() {
            break s;
        }
        assert!(
            Instant::now() < deadline,
            "within 30 s, the relayed page decoded {s}"
        );
        tokio::time::sleep(Duration::from_millis(250)).await;
    };
    assert_eq!(
        relayed["relay"],
        json!("relay/tcp"),
        "the page took {relayed}"
    );
    let picture = relayed["firstPicture"].as_f64().unwrap_or(f64::MAX);
    let audio = relayed["firstAudio"].as_f64().unwrap_or(f64::MAX);
    println!("through TURN: first audio {audio} ms, first picture {picture} ms after the join");
    assert!(
        picture <= 5000.0 && audio <= 5000.0,
        "the relayed page waited {audio} ms for audio and {picture} ms for a picture"
    );
    tokio::time::sleep(Duration::from_secs(15)).await;
    let direct = heard(&browsers.first().expect("the direct page").0).await;
    let relayed = heard(&browsers.get(1).expect("the relayed page").0).await;
    for (name, from, to) in [
        ("direct to relayed", &direct, &relayed),
        ("relayed to direct", &relayed, &direct),
    ] {
        let mut d = mouth_to_ear(&from["beeps"], &to["heard"]);
        d.sort_by(f64::total_cmp);
        let at = |p: f64| {
            d.get(((d.len().max(1) - 1) as f64 * p).round() as usize)
                .copied()
        };
        println!(
            "mouth to ear, {name}: {} onsets, p50 {:?} ms, p95 {:?} ms; receiver audio buffer {} ms {}",
            d.len(),
            at(0.5),
            at(0.95),
            to["audioBuffer"],
            to["audioDetail"]
        );
    }
    drop(turn);
    for (browser, downloads) in browsers {
        drop(browser);
        let _ = std::fs::remove_dir_all(downloads);
    }
}
