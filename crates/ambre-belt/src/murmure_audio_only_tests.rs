//! The audio-only switch of a call, in the browser (the Murmure calls spec, section 3, audio
//! only).

use super::*;

/// The bytes of video the last peer connection of `page` received, and the frames its camera
/// encoded, each summed over its streams. A page that joined again holds its new connection last.
/// Frames, not bytes, measure the camera. Chrome pads a video sender that lost its track for
/// about 2 s to probe the link, and counts the padding in `bytesSent`.
async fn video_bytes(page: &Page) -> (f64, f64) {
    let read = page
        .browser
        .script_async(
            "const done = arguments[arguments.length - 1]; \
             const pcs = window.beltPcs || []; \
             if (pcs.length === 0) { done([0, 0]); return; } \
             pcs[pcs.length - 1].getStats().then((stats) => { \
               let received = 0, sent = 0; \
               stats.forEach((s) => { if (s.kind !== 'video') return; \
                 if (s.type === 'inbound-rtp') received += s.bytesReceived || 0; \
                 if (s.type === 'outbound-rtp') sent += s.framesEncoded || 0; }); \
               done([received, sent]); }, (e) => done({ error: String(e) }));",
            json!([]),
        )
        .await;
    let at = |i: usize| {
        read[i]
            .as_f64()
            .unwrap_or_else(|| panic!("video stats: {read}"))
    };
    (at(0), at(1))
}

/// Waits until `page` received more than 20 kB of video past `from`: a camera arrives.
async fn video_arrives(page: &Page, from: f64) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(40);
    loop {
        let (received, _) = video_bytes(page).await;
        if received > from + 20_000.0 {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "no video arrived past {from} bytes: {received}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    }
}

/// Reads the bytes of video `page` received, and the frames the camera of `sender` encoded, over
/// 2 s. A wait of 1 s first lets the packets in flight land. Answers both growths.
async fn video_growth(page: &Page, sender: &Page) -> (f64, f64) {
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    let (received, _) = video_bytes(page).await;
    let (_, sent) = video_bytes(sender).await;
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    let (received_after, _) = video_bytes(page).await;
    let (_, sent_after) = video_bytes(sender).await;
    (received_after - received, sent_after - sent)
}

/// The word the local storage of `page` holds under the key of the switch, `null` for none.
async fn stored_switch(page: &Page) -> Value {
    page.browser
        .script(
            "return localStorage.getItem('ambre.call.audio_only');",
            json!([]),
        )
        .await
}

/// Waits until the video sender of `page` holds a track, or holds none, as `holds` says.
async fn camera_track(page: &Page, holds: bool) {
    let deadline = std::time::Instant::now() + STEP;
    loop {
        let sender = video_sender(page).await;
        if sender[1] == json!(holds) {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the video sender of the page reads {sender}, not a track {holds}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
}

/// Whether the camera button of `page` reads disabled.
async fn camera_disabled(page: &Page) -> Value {
    page.browser
        .script(
            "const b = document.querySelector('.murmure-channel-header .murmure-call-camera'); \
             return !!b && (b.disabled || b.getAttribute('aria-disabled') === 'true');",
            json!([]),
        )
        .await
}

/// The decoded samples of audio of `page` so far, on its last connection.
async fn decoded(page: &Page) -> f64 {
    call_stats(page).await["decoded"].as_f64().unwrap_or(0.0)
}

/// `MURMURE-921` to `MURMURE-924` and `CALL-185`, in the browser.
///
/// Ada and Bob call with both cameras on, and each receives the video of the other. Ada turns
/// the audio-only switch of her device panel on. Her camera leaves its sender and her camera
/// button reads disabled. Her page asks the SFU for no video: no byte of video reaches her,
/// and no frame leaves her camera. She still hears Bob. The local storage of her browser holds the
/// switch.
///
/// Ada turns the switch off: her camera goes back into the call, and both videos arrive again.
/// The entry of the switch leaves her storage. She turns it on again and leaves the call. Her
/// next call starts with no video, and posts no other choice.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, the SFU, a driver and the services; run just test-browser"
)]
async fn an_audio_only_member_gets_no_video_sends_no_camera_and_still_hears() {
    let sfu = crate::call::Sfu::start(None).await;
    let relay = Arc::new(Relay::start_with(&sfu.relay_env()).await);
    let (ada, bob) = (user(), user());
    let ada_page = murmure(Arc::clone(&relay), &ada).await;
    let bob_page = murmure(Arc::clone(&relay), &bob).await;
    space_with_channel(&ada_page, "Belt", "general", &bob, &bob_page).await;
    open(&bob_page, "general").await;
    open(&ada_page, "general").await;
    for page in [&ada_page, &bob_page] {
        page.browser.script(RECORD, json!([])).await;
        page.browser.script(DEVICES, json!([])).await;
    }
    click_header(&ada_page, ".murmure-call-start").await;
    join_from_message(&bob_page).await;
    decoded_past(&[&ada_page, &bob_page], &[0.0; 2], 48_000.0).await;
    read_until(
        &bob_page,
        "Ada and Bob in the call",
        |h| in_call(h, &[&ada, &bob]),
        ROSTER_WAIT,
    )
    .await;
    for page in [&ada_page, &bob_page] {
        click_header(page, ".murmure-call-camera").await;
        camera_pressed(page, "true").await;
    }
    video_arrives(&ada_page, 0.0).await;
    video_arrives(&bob_page, 0.0).await;
    assert_eq!(stored_switch(&ada_page).await, Value::Null);

    // The switch on: no camera leaves Ada, and no video reaches her (`MURMURE-921`,
    // `CALL-185`). The storage of her browser alone holds it (`MURMURE-923`, `MURMURE-924`).
    open_devices(&ada_page).await;
    click_header(&ada_page, ".murmure-call-audio-only").await;
    chosen(&ada_page, "no video", |c| {
        c.count().get() == 0 && c.senders().is_empty()
    })
    .await;
    camera_track(&ada_page, false).await;
    assert_eq!(camera_disabled(&ada_page).await, json!(true));
    assert_eq!(stored_switch(&ada_page).await, json!("on"));
    let (to_ada, from_ada) = video_growth(&ada_page, &ada_page).await;
    assert_eq!(to_ada, 0.0, "video reached the audio-only page");
    assert_eq!(from_ada, 0.0, "the camera of the audio-only page sent");
    let (to_bob, _) = video_growth(&bob_page, &ada_page).await;
    assert_eq!(to_bob, 0.0, "video of the audio-only page reached Bob");
    // Ada still hears Bob, whose fake microphone beeps.
    let heard = decoded(&ada_page).await;
    decoded_past(&[&ada_page], &[heard], 48_000.0).await;

    // The switch off: the videos and the camera come back, and the entry goes
    // (`MURMURE-922`).
    click_header(&ada_page, ".murmure-call-audio-only").await;
    chosen(&ada_page, "the videos again", |c| c.count().get() > 0).await;
    camera_track(&ada_page, true).await;
    camera_pressed(&ada_page, "true").await;
    let (received, _) = video_bytes(&ada_page).await;
    video_arrives(&ada_page, received).await;
    let (received, _) = video_bytes(&bob_page).await;
    video_arrives(&bob_page, received).await;
    assert_eq!(stored_switch(&ada_page).await, Value::Null);

    // The switch on again, then a later call: it starts with no video (`MURMURE-923`).
    click_header(&ada_page, ".murmure-call-audio-only").await;
    camera_track(&ada_page, false).await;
    click_header(&ada_page, ".murmure-call-hang-up").await;
    let posted = ada_page
        .browser
        .script("return window.beltPosted.length;", json!([]))
        .await
        .as_u64()
        .expect("a count of posts");
    // The connection of the later call is the first the stats read.
    ada_page
        .browser
        .script("window.beltPcs = []; return true;", json!([]))
        .await;
    join_from_message(&ada_page).await;
    let heard = decoded(&ada_page).await;
    decoded_past(&[&ada_page], &[heard], 48_000.0).await;
    let (to_ada, _) = video_growth(&ada_page, &bob_page).await;
    assert_eq!(to_ada, 0.0, "video reached a later audio-only call");
    assert_eq!(camera_disabled(&ada_page).await, json!(true));
    let later = choices(&ada_page, posted).await;
    assert!(
        !later.is_empty() && later.iter().all(|c| c.count().get() == 0),
        "the later call chose {later:?}"
    );
    assert_eq!(stored_switch(&ada_page).await, json!("on"));
}
