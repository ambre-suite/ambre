//! A private channel, from the dialog that creates it to the member who reads
//! it (the Murmure channels spec), under a real mouse and keyboard.

use super::*;

/// Clicks the middle of the control `selector` with the mouse, once it shows
/// and nothing covers it.
async fn tap(page: &Page, selector: &str) {
    let named = Value::String(selector.to_owned());
    let at = page
        .browser
        .wait_for(
            &format!("the control {named} under the mouse"),
            &format!(
                "const b = document.querySelector({named}); if (!b) return false; \
                 const r = b.getBoundingClientRect(); if (!r.width) return false; \
                 const x = r.x + r.width / 2, y = r.y + r.height / 2; \
                 return b.contains(document.elementFromPoint(x, y)) ? [x, y] : false;"
            ),
            STEP,
        )
        .await;
    let at = (
        at[0].as_f64().expect("an abscissa"),
        at[1].as_f64().expect("an ordinate"),
    );
    page.browser.perform(json!([drag(at, at, 0)])).await;
}

/// `MURMURE-969`, `MURMURE-971`, `MURMURE-972`: Ada creates a private channel
/// from the `+` of the private group, and writes in it. Bob is a member of the
/// space, and sees nothing of it. She invites him, and he reads what she wrote
/// before. The member list of each names the two of them (`MURMURE-976`).
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_private_channel_shows_to_the_member_invited_alone() {
    let relay = Arc::new(Relay::start().await);
    let (ada, bob) = (user(), user());
    let ada_page = murmure(Arc::clone(&relay), &ada).await;
    let bob_page = murmure(Arc::clone(&relay), &bob).await;
    space_with_channel(&ada_page, "Belt", "general", &bob, &bob_page).await;
    open(&bob_page, "general").await;

    tap(
        &ada_page,
        ".murmure-section[data-group=\"private\"] .murmure-section-add",
    )
    .await;
    tap(&ada_page, ".murmure-new-channel-field").await;
    let mut keys: Vec<String> = "budget".chars().map(String::from).collect();
    keys.push(ENTER.to_owned());
    press(
        &ada_page,
        &keys.iter().map(String::as_str).collect::<Vec<_>>(),
    )
    .await;
    open(&ada_page, "budget").await;
    tap(&ada_page, ".murmure-channel-ready .murmure-ready-invite").await;
    tap(&ada_page, ".murmure-invite-toggle").await;
    send(&ada_page, CHANNEL, "Before the invite").await;
    ada_page
        .browser
        .wait_for(
            "no card over a channel with a message",
            "return !document.querySelector('.murmure-channel-ready');",
            STEP,
        )
        .await;

    // A message in the channel they share says Bob's page took in all that came
    // before it.
    open(&ada_page, "general").await;
    send(&ada_page, CHANNEL, "In the open").await;
    read_latest(&bob_page, CHANNEL, "In the open").await;
    let told = bob_page
        .browser
        .script(
            "return document.querySelector('.ambre-sidebar').textContent;",
            json!([]),
        )
        .await;
    assert!(
        !told.as_str().expect("the sidebar").contains("budget"),
        "{told}"
    );

    open(&ada_page, "budget").await;
    tap(&ada_page, ".murmure-invite-toggle").await;
    tap(&ada_page, ".murmure-invite-picker .murmure-member-open").await;
    // Its name opens under a key the log vouches for (`SYNC-291`), and his page
    // walks that log at the first open. The entry has no name until then.
    let entry = entry_js("Private channel");
    let click = format!("const e = {entry}; if (!e) return false; e.click(); return true;");
    bob_page
        .browser
        .wait_for("the channel he was invited into", &click, STEP)
        .await;
    open(&bob_page, "budget").await;
    read_latest(&bob_page, CHANNEL, "Before the invite").await;
    send(&bob_page, CHANNEL, "Now I read it").await;
    read_latest(&ada_page, CHANNEL, "Now I read it").await;

    // Each of them reads who holds the key, from the log their page walked.
    for page in [&ada_page, &bob_page] {
        tap(page, ".murmure-members-toggle").await;
        page.browser
            .wait_for(
                "the two who hold the key",
                "return document.querySelector('.murmure-members-claim') \
                   ?.textContent.includes('Only these 2 people hold the key of budget.') \
                   && document.querySelectorAll('.murmure-members-signed li').length === 2;",
                STEP,
            )
            .await;
    }
}
